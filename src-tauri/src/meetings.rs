//! 会议协调：会议本体 + 参会人（来自通讯录）+ 议程 / 跟进事项。
//!
//! 一场会议是一个整体：编辑时前端提交完整草稿，后端在一个事务里重写子表，
//! 因此「谁参加、谁迟到、哪条议程变成了任务」永远不会出现半更新状态。
//! 议程变成任务时只记下 `task_id`，任务本身仍由任务模块负责，两边不会互相覆盖。

use crate::db::AppDb;
use crate::error::CommandError;
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::State;
use uuid::Uuid;

pub const MEETING_STATUSES: &[&str] = &["planned", "held", "held_late", "cancelled"];
pub const ATTENDANCE_STATES: &[&str] = &["unknown", "present", "late", "absent", "excused"];
pub const ITEM_KINDS: &[&str] = &["agenda", "followup"];
/// A follow-up is an action that has to be chased until it is done, so it
/// carries its own lifecycle instead of the meeting's.
pub const ACTION_STATUSES: &[&str] = &["open", "in_progress", "done", "cancelled"];
/// What happened to a standing agenda item once the meeting was held.
pub const AGENDA_STATUSES: &[&str] =
    &["open", "discussed", "suspended", "deferred", "dropped", "decided"];
/// Weekly, every other week (the "first / second week of the cycle" meetings)
/// and once a month on the first day.
pub const SERIES_CADENCES: &[&str] = &["weekly", "biweekly", "monthly"];

pub const MEETING_TITLE_MAX_CHARS: usize = 200;
pub const MEETING_TEXT_MAX_CHARS: usize = 20_000;
pub const MEETING_LOCATION_MAX_CHARS: usize = 200;
pub const MEETING_ITEM_TITLE_MAX_CHARS: usize = 300;
pub const MEETING_UNIT_MAX_CHARS: usize = 120;
pub const MEETING_SECRETARY_MAX_CHARS: usize = 120;
pub const MEETING_PHONE_MAX_CHARS: usize = 40;
pub const MEETING_RESCHEDULE_MAX_CHARS: usize = 300;
pub const MAX_ATTENDEES: usize = 200;
pub const MAX_ITEMS: usize = 200;
pub const MAX_LATE_MINUTES: i64 = 1_440;
pub const DEFAULT_WEEKS_AHEAD: i64 = 8;

const MEETING_COLUMNS: &str =
    "id,title,agenda,minutes,location,starts_at,ends_at,status,project_id,created_at,updated_at,\
     series_id,occurrence_date,secretary_contact_id,secretary_name,secretary_role,secretary_phone,\
     reschedule_note";
const SERIES_COLUMNS: &str = "id,title,unit,agenda,location,weekday,start_time,end_time,cadence,\
     anchor_date,project_id,secretary_contact_id,secretary_name,secretary_role,secretary_phone,\
     attendees,active,created_at,updated_at,until_date,agenda_items";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingAttendee {
    pub contact_id: String,
    pub required: bool,
    /// unknown | present | late | absent | excused
    pub attendance: String,
    pub late_minutes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingItem {
    pub id: String,
    /// agenda | followup
    pub kind: String,
    pub title: String,
    pub owner_contact_id: Option<String>,
    pub due_date: Option<String>,
    /// Set once the item has been turned into a task.
    pub task_id: Option<String>,
    /// open | in_progress | done | cancelled — only meaningful for follow-ups.
    pub status: String,
    pub progress: i64,
    pub closed_at: Option<String>,
    pub position: i64,
    /// The earlier meeting this agenda item was deferred from, if any.
    #[serde(default)]
    pub carried_from_meeting_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: String,
    pub title: String,
    /// دستور کار — free text, shown to the attendees.
    pub agenda: String,
    /// صورت‌جلسه و یادداشت‌های بعد از جلسه.
    pub minutes: String,
    pub location: String,
    /// Local wall clock, 'YYYY-MM-DDTHH:MM'.
    pub starts_at: String,
    pub ends_at: String,
    pub status: String,
    pub project_id: Option<String>,
    /// The recurring series this occurrence belongs to, if any.
    pub series_id: Option<String>,
    /// 'YYYY-MM-DD' of the occurrence inside the series.
    pub occurrence_date: Option<String>,
    pub secretary_contact_id: Option<String>,
    pub secretary_name: String,
    pub secretary_role: String,
    pub secretary_phone: String,
    /// Why the meeting was moved (holiday, a manager's schedule change…).
    #[serde(default)]
    pub reschedule_note: String,
    pub attendees: Vec<MeetingAttendee>,
    pub items: Vec<MeetingItem>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingItemDraft {
    /// None creates a new row.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub owner_contact_id: Option<String>,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub progress: i64,
    #[serde(default)]
    pub closed_at: Option<String>,
    #[serde(default)]
    pub carried_from_meeting_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDraft {
    pub title: String,
    #[serde(default)]
    pub agenda: String,
    #[serde(default)]
    pub minutes: String,
    #[serde(default)]
    pub location: String,
    pub starts_at: String,
    pub ends_at: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub secretary_contact_id: Option<String>,
    #[serde(default)]
    pub secretary_name: String,
    #[serde(default)]
    pub secretary_role: String,
    #[serde(default)]
    pub secretary_phone: String,
    #[serde(default)]
    pub reschedule_note: String,
    #[serde(default)]
    pub attendees: Vec<MeetingAttendee>,
    #[serde(default)]
    pub items: Vec<MeetingItemDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSeriesAttendee {
    pub contact_id: String,
    #[serde(default = "default_true")]
    pub required: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSeries {
    pub id: String,
    pub title: String,
    /// The unit or topic the meeting belongs to (بازرگانی، تولید، …).
    pub unit: String,
    pub agenda: String,
    pub location: String,
    /// 0 = Sunday … 6 = Saturday.
    pub weekday: i64,
    /// 'HH:MM'
    pub start_time: String,
    pub end_time: String,
    /// weekly | biweekly | monthly
    pub cadence: String,
    /// 'YYYY-MM-DD' — the first occurrence; also fixes the phase of a
    /// biweekly series.
    pub anchor_date: String,
    pub project_id: Option<String>,
    pub secretary_contact_id: Option<String>,
    pub secretary_name: String,
    pub secretary_role: String,
    pub secretary_phone: String,
    pub attendees: Vec<MeetingSeriesAttendee>,
    pub active: bool,
    /// 'YYYY-MM-DD' — materialise occurrences up to this date. Null keeps the
    /// default horizon (eight weeks), so older series behave as before.
    pub until_date: Option<String>,
    /// Standing agenda items every new occurrence starts from.
    pub agenda_items: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSeriesDraft {
    pub title: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub agenda: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub weekday: i64,
    pub start_time: String,
    pub end_time: String,
    #[serde(default)]
    pub cadence: String,
    #[serde(default)]
    pub anchor_date: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub secretary_contact_id: Option<String>,
    #[serde(default)]
    pub secretary_name: String,
    #[serde(default)]
    pub secretary_role: String,
    #[serde(default)]
    pub secretary_phone: String,
    #[serde(default)]
    pub attendees: Vec<MeetingSeriesAttendee>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub until_date: Option<String>,
    #[serde(default)]
    pub agenda_items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingExport {
    pub path: String,
    pub bytes: u64,
}

/// An unresolved follow-up from an earlier meeting of the same series, offered
/// as a starting point for the next agenda.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgendaSuggestion {
    pub source_meeting_id: String,
    pub source_meeting_title: String,
    pub source_date: String,
    pub title: String,
    pub owner_contact_id: Option<String>,
    pub due_date: Option<String>,
    pub status: String,
    pub overdue: bool,
}

/// One row of the meetings report: what happened and what is still owed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingReportRow {
    pub meeting_id: String,
    pub title: String,
    pub starts_at: String,
    pub status: String,
    pub attendees: i64,
    pub present: i64,
    pub late: i64,
    pub absent: i64,
    pub actions: i64,
    pub actions_open: i64,
    pub actions_done: i64,
    pub actions_overdue: i64,
}

fn now_utc() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn clean(text: &str, field: &str, max: usize) -> Result<String, CommandError> {
    let value = text.trim().to_owned();
    if value.chars().count() > max {
        return Err(CommandError::validation(field, "متن بیش از حد بلند است."));
    }
    Ok(value)
}

fn validate_stamp(value: &str, field: &str) -> Result<String, CommandError> {
    let raw = value.trim();
    chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M")
        .map_err(|_| CommandError::validation(field, "زمان جلسه معتبر نیست."))?;
    Ok(raw.to_owned())
}

fn validate_date(value: &str, field: &str) -> Result<String, CommandError> {
    let raw = value.trim();
    chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| CommandError::validation(field, "تاریخ معتبر نیست."))?;
    Ok(raw.to_owned())
}

fn validate_status(status: &str) -> Result<String, CommandError> {
    let status = status.trim();
    let status = if status.is_empty() { "planned" } else { status };
    if !MEETING_STATUSES.contains(&status) {
        return Err(CommandError::validation("status", "وضعیت جلسه معتبر نیست."));
    }
    Ok(status.to_owned())
}

fn validate_attendee(attendee: &MeetingAttendee) -> Result<MeetingAttendee, CommandError> {
    let contact_id = attendee.contact_id.trim();
    if contact_id.is_empty() || contact_id.chars().count() > 64 {
        return Err(CommandError::validation("attendees", "مخاطب جلسه معتبر نیست."));
    }
    let attendance = attendee.attendance.trim();
    let attendance = if attendance.is_empty() { "unknown" } else { attendance };
    if !ATTENDANCE_STATES.contains(&attendance) {
        return Err(CommandError::validation("attendance", "وضعیت حضور معتبر نیست."));
    }
    if !(0..=MAX_LATE_MINUTES).contains(&attendee.late_minutes) {
        return Err(CommandError::validation("lateMinutes", "دقیقه‌های تأخیر معتبر نیست."));
    }
    Ok(MeetingAttendee {
        contact_id: contact_id.to_owned(),
        required: attendee.required,
        attendance: attendance.to_owned(),
        late_minutes: if attendance == "late" { attendee.late_minutes } else { 0 },
    })
}

fn validate_item(item: &MeetingItemDraft) -> Result<MeetingItemDraft, CommandError> {
    let kind = item.kind.trim();
    let kind = if kind.is_empty() { "agenda" } else { kind };
    if !ITEM_KINDS.contains(&kind) {
        return Err(CommandError::validation("kind", "نوع بند جلسه معتبر نیست."));
    }
    let title = item.title.trim();
    if title.is_empty() {
        return Err(CommandError::validation("title", "عنوان بند جلسه خالی است."));
    }
    if title.chars().count() > MEETING_ITEM_TITLE_MAX_CHARS {
        return Err(CommandError::validation("title", "عنوان بند جلسه بیش از حد بلند است."));
    }
    let due_date = match item.due_date.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(value) => Some(validate_date(value, "dueDate")?),
        None => None,
    };
    let status = item.status.trim();
    let status = if status.is_empty() { "open" } else { status };
    let allowed = if kind == "agenda" { AGENDA_STATUSES } else { ACTION_STATUSES };
    if !allowed.contains(&status) {
        return Err(CommandError::validation("status", "وضعیت مصوبه معتبر نیست."));
    }
    let progress = item.progress.clamp(0, 100);
    let closed_at = if status == "done" {
        Some(
            item.closed_at
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(now_utc),
        )
    } else {
        None
    };
    Ok(MeetingItemDraft {
        id: item.id.clone(),
        kind: kind.to_owned(),
        title: title.to_owned(),
        owner_contact_id: item
            .owner_contact_id
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned),
        due_date,
        task_id: item
            .task_id
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned),
        status: status.to_owned(),
        progress: if status == "done" { 100 } else { progress },
        closed_at,
        carried_from_meeting_id: item
            .carried_from_meeting_id
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned),
    })
}

fn read_meeting(row: &Row<'_>) -> rusqlite::Result<Meeting> {
    Ok(Meeting {
        id: row.get(0)?,
        title: row.get(1)?,
        agenda: row.get(2)?,
        minutes: row.get(3)?,
        location: row.get(4)?,
        starts_at: row.get(5)?,
        ends_at: row.get(6)?,
        status: row.get(7)?,
        project_id: row.get(8)?,
        series_id: row.get(11)?,
        occurrence_date: row.get(12)?,
        secretary_contact_id: row.get(13)?,
        secretary_name: row.get(14)?,
        secretary_role: row.get(15)?,
        secretary_phone: row.get(16)?,
        reschedule_note: row.get(17)?,
        attendees: Vec::new(),
        items: Vec::new(),
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn meeting_links(connection: &Connection, meeting: &mut Meeting) -> Result<(), CommandError> {
    meeting.attendees = connection
        .prepare(
            "SELECT contact_id,required,attendance,late_minutes FROM meeting_attendees
             WHERE meeting_id=?1 ORDER BY required DESC,contact_id",
        )
        .map_err(CommandError::database)?
        .query_map([&meeting.id], |row| {
            Ok(MeetingAttendee {
                contact_id: row.get(0)?,
                required: row.get::<_, i64>(1)? == 1,
                attendance: row.get(2)?,
                late_minutes: row.get(3)?,
            })
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    meeting.items = connection
        .prepare(
            "SELECT id,kind,title,owner_contact_id,due_date,task_id,status,progress,closed_at,position,
                    carried_from_meeting_id
             FROM meeting_items
             WHERE meeting_id=?1 ORDER BY kind,position,id",
        )
        .map_err(CommandError::database)?
        .query_map([&meeting.id], |row| {
            Ok(MeetingItem {
                id: row.get(0)?,
                kind: row.get(1)?,
                title: row.get(2)?,
                owner_contact_id: row.get(3)?,
                due_date: row.get(4)?,
                task_id: row.get(5)?,
                status: row.get(6)?,
                progress: row.get(7)?,
                closed_at: row.get(8)?,
                position: row.get(9)?,
                carried_from_meeting_id: row.get(10)?,
            })
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    Ok(())
}

fn meeting_by_id(connection: &Connection, id: &str) -> Result<Option<Meeting>, CommandError> {
    let mut meeting = connection
        .query_row(
            &format!("SELECT {MEETING_COLUMNS} FROM meetings WHERE id=?1"),
            [id],
            read_meeting,
        )
        .optional()
        .map_err(CommandError::database)?;
    if let Some(meeting) = meeting.as_mut() {
        meeting_links(connection, meeting)?;
    }
    Ok(meeting)
}

pub fn list(connection: &Connection) -> Result<Vec<Meeting>, CommandError> {
    let mut meetings = connection
        .prepare(&format!(
            "SELECT {MEETING_COLUMNS} FROM meetings ORDER BY starts_at DESC,id"
        ))
        .map_err(CommandError::database)?
        .query_map([], read_meeting)
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    for meeting in &mut meetings {
        meeting_links(connection, meeting)?;
    }
    Ok(meetings)
}

fn write_children(
    connection: &Connection,
    meeting_id: &str,
    draft: &MeetingDraft,
) -> Result<(), CommandError> {
    connection
        .execute("DELETE FROM meeting_attendees WHERE meeting_id=?1", [meeting_id])
        .map_err(CommandError::database)?;
    connection
        .execute("DELETE FROM meeting_items WHERE meeting_id=?1", [meeting_id])
        .map_err(CommandError::database)?;
    let mut seen = std::collections::HashSet::new();
    for attendee in &draft.attendees {
        if !seen.insert(attendee.contact_id.clone()) {
            continue;
        }
        connection
            .execute(
                "INSERT INTO meeting_attendees(meeting_id,contact_id,required,attendance,late_minutes)
                 VALUES (?1,?2,?3,?4,?5)",
                params![
                    meeting_id,
                    attendee.contact_id,
                    i64::from(attendee.required),
                    attendee.attendance,
                    attendee.late_minutes
                ],
            )
            .map_err(CommandError::database)?;
    }
    for (index, item) in draft.items.iter().enumerate() {
        let id = item
            .id
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().hyphenated().to_string());
        connection
            .execute(
                "INSERT INTO meeting_items(id,meeting_id,kind,title,owner_contact_id,due_date,task_id,
                                           status,progress,closed_at,position,created_at,
                                           carried_from_meeting_id)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                params![
                    id,
                    meeting_id,
                    item.kind,
                    item.title,
                    item.owner_contact_id,
                    item.due_date,
                    item.task_id,
                    item.status,
                    item.progress,
                    item.closed_at,
                    index as i64,
                    now_utc(),
                    item.carried_from_meeting_id
                ],
            )
            .map_err(CommandError::database)?;
    }
    Ok(())
}

pub fn save(
    connection: &mut Connection,
    id: Option<&str>,
    draft: MeetingDraft,
) -> Result<Meeting, CommandError> {
    let title = clean(&draft.title, "title", MEETING_TITLE_MAX_CHARS)?;
    if title.is_empty() {
        return Err(CommandError::validation("title", "عنوان جلسه را وارد کنید."));
    }
    let agenda = clean(&draft.agenda, "agenda", MEETING_TEXT_MAX_CHARS)?;
    let minutes = clean(&draft.minutes, "minutes", MEETING_TEXT_MAX_CHARS)?;
    let location = clean(&draft.location, "location", MEETING_LOCATION_MAX_CHARS)?;
    let secretary_name = clean(&draft.secretary_name, "secretaryName", MEETING_SECRETARY_MAX_CHARS)?;
    let secretary_role = clean(&draft.secretary_role, "secretaryRole", MEETING_SECRETARY_MAX_CHARS)?;
    let secretary_phone = clean(&draft.secretary_phone, "secretaryPhone", MEETING_PHONE_MAX_CHARS)?;
    let reschedule_note = clean(&draft.reschedule_note, "rescheduleNote", MEETING_RESCHEDULE_MAX_CHARS)?;
    let secretary_contact_id = draft
        .secretary_contact_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let starts_at = validate_stamp(&draft.starts_at, "startsAt")?;
    let ends_at = validate_stamp(&draft.ends_at, "endsAt")?;
    if ends_at < starts_at {
        return Err(CommandError::validation("endsAt", "پایان جلسه پیش از شروع آن است."));
    }
    let status = validate_status(&draft.status)?;
    if draft.attendees.len() > MAX_ATTENDEES {
        return Err(CommandError::validation("attendees", "تعداد اعضای جلسه بیش از حد است."));
    }
    if draft.items.len() > MAX_ITEMS {
        return Err(CommandError::validation("items", "تعداد بندهای جلسه بیش از حد است."));
    }
    let attendees = draft
        .attendees
        .iter()
        .map(validate_attendee)
        .collect::<Result<Vec<_>, _>>()?;
    let items = draft
        .items
        .iter()
        .map(validate_item)
        .collect::<Result<Vec<_>, _>>()?;
    let project_id = draft
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if let Some(project_id) = project_id.as_deref() {
        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1 AND archived_at IS NULL)",
                [project_id],
                |row| row.get(0),
            )
            .map_err(CommandError::database)?;
        if !exists {
            return Err(CommandError::validation("projectId", "پروژه پیدا نشد."));
        }
    }

    let transaction = connection.transaction().map_err(CommandError::database)?;
    let now = now_utc();
    let meeting_id = match id {
        Some(existing) => {
            let affected = transaction
                .execute(
                    "UPDATE meetings SET title=?2,agenda=?3,minutes=?4,location=?5,
                            starts_at=?6,ends_at=?7,status=?8,project_id=?9,updated_at=?10,
                            secretary_contact_id=?11,secretary_name=?12,secretary_role=?13,
                            secretary_phone=?14,reschedule_note=?15
                     WHERE id=?1",
                    params![
                        existing, title, agenda, minutes, location, starts_at, ends_at, status,
                        project_id, now, secretary_contact_id, secretary_name, secretary_role,
                        secretary_phone, reschedule_note
                    ],
                )
                .map_err(CommandError::database)?;
            if affected == 0 {
                return Err(CommandError::not_found("جلسه پیدا نشد."));
            }
            existing.to_owned()
        }
        None => {
            let created = Uuid::new_v4().hyphenated().to_string();
            transaction
                .execute(
                    "INSERT INTO meetings(id,title,agenda,minutes,location,starts_at,ends_at,status,
                                          project_id,created_at,updated_at,secretary_contact_id,
                                          secretary_name,secretary_role,secretary_phone,
                                          reschedule_note)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10,?11,?12,?13,?14,?15)",
                    params![
                        created, title, agenda, minutes, location, starts_at, ends_at, status,
                        project_id, now, secretary_contact_id, secretary_name, secretary_role,
                        secretary_phone, reschedule_note
                    ],
                )
                .map_err(CommandError::database)?;
            created
        }
    };
    let normalized = MeetingDraft {
        title,
        agenda,
        minutes,
        location,
        starts_at,
        ends_at,
        status,
        project_id,
        secretary_contact_id,
        secretary_name,
        secretary_role,
        secretary_phone,
        reschedule_note,
        attendees,
        items,
    };
    write_children(&transaction, &meeting_id, &normalized)?;
    sync_item_events(&transaction, &meeting_id)?;
    sync_event(
        &transaction,
        &meeting_id,
        &normalized.title,
        &normalized.starts_at,
        &normalized.ends_at,
        &normalized.status,
        &now,
        &now,
    )?;
    push_deferred_items(&transaction, &meeting_id)?;
    transaction.commit().map_err(CommandError::database)?;
    meeting_by_id(connection, &meeting_id)?
        .ok_or_else(|| CommandError::not_found("جلسه پیدا نشد."))
}

pub fn delete(connection: &mut Connection, id: &str) -> Result<(), CommandError> {
    remove_events(connection, id)?;
    let affected = connection
        .execute("DELETE FROM meetings WHERE id=?1", [id])
        .map_err(CommandError::database)?;
    if affected == 0 {
        return Err(CommandError::not_found("جلسه پیدا نشد."));
    }
    Ok(())
}

/// Removes several meetings at once (the list's multi-select). Missing ids are
/// skipped rather than failing the whole batch, so cleaning up a stale
/// selection still works.
pub fn delete_many(connection: &mut Connection, ids: &[String]) -> Result<usize, CommandError> {
    if ids.len() > 500 {
        return Err(CommandError::validation("ids", "تعداد جلسات انتخابی بیش از حد است."));
    }
    let transaction = connection.transaction().map_err(CommandError::database)?;
    let mut removed = 0;
    for id in ids {
        remove_events(&transaction, id)?;
        removed += transaction
            .execute("DELETE FROM meetings WHERE id=?1", [id])
            .map_err(CommandError::database)?;
    }
    transaction.commit().map_err(CommandError::database)?;
    Ok(removed)
}

// ---------------------------------------------------------------------------
// Recurring series — the weekly unit calendar from the office letter.
// A series is a rule, not a meeting: it never shows on the calendar itself.
// `generate` materialises concrete meetings (occurrences) from the rule, so an
// occurrence can be edited, held or cancelled without touching the rule.
// ---------------------------------------------------------------------------

fn read_series(row: &Row<'_>) -> rusqlite::Result<MeetingSeries> {
    let attendees_json: String = row.get(15)?;
    let attendees: Vec<MeetingSeriesAttendee> = serde_json::from_str(&attendees_json).unwrap_or_default();
    let agenda_json: String = row.get(20)?;
    let agenda_items: Vec<String> = serde_json::from_str(&agenda_json).unwrap_or_default();
    Ok(MeetingSeries {
        id: row.get(0)?,
        title: row.get(1)?,
        unit: row.get(2)?,
        agenda: row.get(3)?,
        location: row.get(4)?,
        weekday: row.get(5)?,
        start_time: row.get(6)?,
        end_time: row.get(7)?,
        cadence: row.get(8)?,
        anchor_date: row.get(9)?,
        project_id: row.get(10)?,
        secretary_contact_id: row.get(11)?,
        secretary_name: row.get(12)?,
        secretary_role: row.get(13)?,
        secretary_phone: row.get(14)?,
        attendees,
        active: row.get::<_, i64>(16)? == 1,
        until_date: row.get(19)?,
        agenda_items,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
    })
}

pub fn list_series(connection: &Connection) -> Result<Vec<MeetingSeries>, CommandError> {
    connection
        .prepare(&format!(
            "SELECT {SERIES_COLUMNS} FROM meeting_series ORDER BY weekday,start_time,title"
        ))
        .map_err(CommandError::database)?
        .query_map([], read_series)
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)
}

fn series_by_id(connection: &Connection, id: &str) -> Result<Option<MeetingSeries>, CommandError> {
    connection
        .query_row(
            &format!("SELECT {SERIES_COLUMNS} FROM meeting_series WHERE id=?1"),
            [id],
            read_series,
        )
        .optional()
        .map_err(CommandError::database)
}

fn validate_time(value: &str, field: &str) -> Result<String, CommandError> {
    let raw = value.trim();
    chrono::NaiveTime::parse_from_str(raw, "%H:%M")
        .map_err(|_| CommandError::validation(field, "ساعت معتبر نیست."))?;
    Ok(raw.to_owned())
}

fn validate_series(draft: &MeetingSeriesDraft) -> Result<MeetingSeriesDraft, CommandError> {
    let title = clean(&draft.title, "title", MEETING_TITLE_MAX_CHARS)?;
    if title.is_empty() {
        return Err(CommandError::validation("title", "عنوان جلسه را وارد کنید."));
    }
    if !(0..=6).contains(&draft.weekday) {
        return Err(CommandError::validation("weekday", "روز هفته معتبر نیست."));
    }
    let start_time = validate_time(&draft.start_time, "startTime")?;
    let end_time = validate_time(&draft.end_time, "endTime")?;
    if end_time <= start_time {
        return Err(CommandError::validation("endTime", "پایان جلسه باید بعد از شروع باشد."));
    }
    let cadence = draft.cadence.trim();
    let cadence = if cadence.is_empty() { "weekly" } else { cadence };
    if !SERIES_CADENCES.contains(&cadence) {
        return Err(CommandError::validation("cadence", "دورهٔ تکرار معتبر نیست."));
    }
    let anchor_date = if draft.anchor_date.trim().is_empty() {
        chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
    } else {
        validate_date(&draft.anchor_date, "anchorDate")?
    };
    let mut seen = std::collections::HashSet::new();
    let attendees = draft
        .attendees
        .iter()
        .filter(|attendee| !attendee.contact_id.trim().is_empty())
        .filter(|attendee| seen.insert(attendee.contact_id.trim().to_owned()))
        .map(|attendee| MeetingSeriesAttendee {
            contact_id: attendee.contact_id.trim().to_owned(),
            required: attendee.required,
        })
        .collect::<Vec<_>>();
    if attendees.len() > MAX_ATTENDEES {
        return Err(CommandError::validation("attendees", "تعداد اعضای جلسه بیش از حد است."));
    }
    let until_date = match draft.until_date.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => Some(validate_date(value, "untilDate")?),
        None => None,
    };
    let mut seen_items = std::collections::HashSet::new();
    let agenda_items = draft
        .agenda_items
        .iter()
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .filter(|item| seen_items.insert(item.clone()))
        .collect::<Vec<_>>();
    if agenda_items.len() > MAX_ITEMS {
        return Err(CommandError::validation("agendaItems", "تعداد بندهای دستور کار بیش از حد است."));
    }
    if agenda_items.iter().any(|item| item.chars().count() > MEETING_ITEM_TITLE_MAX_CHARS) {
        return Err(CommandError::validation("agendaItems", "عنوان بند دستور کار بیش از حد بلند است."));
    }
    Ok(MeetingSeriesDraft {
        title,
        unit: clean(&draft.unit, "unit", MEETING_UNIT_MAX_CHARS)?,
        agenda: clean(&draft.agenda, "agenda", MEETING_TEXT_MAX_CHARS)?,
        location: clean(&draft.location, "location", MEETING_LOCATION_MAX_CHARS)?,
        weekday: draft.weekday,
        start_time,
        end_time,
        cadence: cadence.to_owned(),
        anchor_date,
        project_id: draft
            .project_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        secretary_contact_id: draft
            .secretary_contact_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        secretary_name: clean(&draft.secretary_name, "secretaryName", MEETING_SECRETARY_MAX_CHARS)?,
        secretary_role: clean(&draft.secretary_role, "secretaryRole", MEETING_SECRETARY_MAX_CHARS)?,
        secretary_phone: clean(&draft.secretary_phone, "secretaryPhone", MEETING_PHONE_MAX_CHARS)?,
        attendees,
        active: draft.active,
        until_date,
        agenda_items,
    })
}

pub fn save_series(
    connection: &mut Connection,
    id: Option<&str>,
    draft: MeetingSeriesDraft,
) -> Result<MeetingSeries, CommandError> {
    let draft = validate_series(&draft)?;
    let attendees_json = serde_json::to_string(&draft.attendees).map_err(CommandError::system)?;
    let agenda_items_json = serde_json::to_string(&draft.agenda_items).map_err(CommandError::system)?;
    let now = now_utc();
    let series_id = match id {
        Some(existing) => {
            let affected = connection
                .execute(
                    "UPDATE meeting_series SET title=?2,unit=?3,agenda=?4,location=?5,weekday=?6,
                            start_time=?7,end_time=?8,cadence=?9,anchor_date=?10,project_id=?11,
                            secretary_contact_id=?12,secretary_name=?13,secretary_role=?14,
                            secretary_phone=?15,attendees=?16,active=?17,updated_at=?18,
                            until_date=?19,agenda_items=?20
                     WHERE id=?1",
                    params![
                        existing,
                        draft.title,
                        draft.unit,
                        draft.agenda,
                        draft.location,
                        draft.weekday,
                        draft.start_time,
                        draft.end_time,
                        draft.cadence,
                        draft.anchor_date,
                        draft.project_id,
                        draft.secretary_contact_id,
                        draft.secretary_name,
                        draft.secretary_role,
                        draft.secretary_phone,
                        attendees_json,
                        i64::from(draft.active),
                        now,
                        draft.until_date,
                        agenda_items_json
                    ],
                )
                .map_err(CommandError::database)?;
            if affected == 0 {
                return Err(CommandError::not_found("سری جلسه پیدا نشد."));
            }
            existing.to_owned()
        }
        None => {
            let created = Uuid::new_v4().hyphenated().to_string();
            connection
                .execute(
                    "INSERT INTO meeting_series(id,title,unit,agenda,location,weekday,start_time,
                                                end_time,cadence,anchor_date,project_id,
                                                secretary_contact_id,secretary_name,secretary_role,
                                                secretary_phone,attendees,active,created_at,updated_at,
                                                until_date,agenda_items)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?18,
                             ?19,?20)",
                    params![
                        created,
                        draft.title,
                        draft.unit,
                        draft.agenda,
                        draft.location,
                        draft.weekday,
                        draft.start_time,
                        draft.end_time,
                        draft.cadence,
                        draft.anchor_date,
                        draft.project_id,
                        draft.secretary_contact_id,
                        draft.secretary_name,
                        draft.secretary_role,
                        draft.secretary_phone,
                        attendees_json,
                        i64::from(draft.active),
                        now,
                        draft.until_date,
                        agenda_items_json
                    ],
                )
                .map_err(CommandError::database)?;
            created
        }
    };
    series_by_id(connection, &series_id)?
        .ok_or_else(|| CommandError::not_found("سری جلسه پیدا نشد."))
}

/// Saves the rule and brings the generated meetings in line with it. Only
/// future, untouched occurrences are rewritten; a meeting that was held,
/// cancelled or edited keeps its own time and content.
pub fn save_series_and_sync(
    connection: &mut Connection,
    id: Option<&str>,
    draft: MeetingSeriesDraft,
) -> Result<MeetingSeries, CommandError> {
    let previous = match id {
        Some(existing) => series_by_id(connection, existing)?,
        None => None,
    };
    let series = save_series(connection, id, draft)?;
    sync_series(connection, previous.as_ref(), &series)?;
    Ok(series)
}

/// Repairs occurrences written by older builds, which copied the series title,
/// time and secretary onto existing dates but not its attendee list. Safe to
/// run on every launch: it only touches future, untouched planned meetings and
/// never creates new ones.
pub fn repair_series_attendees(connection: &Connection) -> Result<(), CommandError> {
    let today = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
    for series in list_series(connection)? {
        if series.active {
            reconcile_series_attendees(connection, &series, &today)?;
        }
    }
    Ok(())
}

/// Brings the attendee list of untouched future occurrences in line with the
/// series. Generation skips dates that already exist, so without this a
/// meeting created before a member was added to the series never learns about
/// that member — the calendar keeps showing the old list.
fn reconcile_series_attendees(
    connection: &Connection,
    series: &MeetingSeries,
    today: &str,
) -> Result<(), CommandError> {
    let ids: Vec<String> = connection
        .prepare(
            "SELECT id FROM meetings WHERE series_id=?1 AND status='planned'
               AND substr(starts_at,1,10)>=?2 AND updated_at=created_at",
        )
        .map_err(CommandError::database)?
        .query_map(params![series.id, today], |row| row.get(0))
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    for meeting_id in ids {
        for attendee in &series.attendees {
            connection
                .execute(
                    "INSERT OR IGNORE INTO meeting_attendees(meeting_id,contact_id,required,attendance,late_minutes)
                     VALUES (?1,?2,?3,'unknown',0)",
                    params![meeting_id, attendee.contact_id, i64::from(attendee.required)],
                )
                .map_err(CommandError::database)?;
            connection
                .execute(
                    "UPDATE meeting_attendees SET required=?3
                     WHERE meeting_id=?1 AND contact_id=?2 AND attendance='unknown'",
                    params![meeting_id, attendee.contact_id, i64::from(attendee.required)],
                )
                .map_err(CommandError::database)?;
        }
        // Anyone the series dropped goes away too, unless their attendance was
        // already recorded for this occurrence.
        let current: Vec<String> = connection
            .prepare("SELECT contact_id FROM meeting_attendees WHERE meeting_id=?1 AND attendance='unknown'")
            .map_err(CommandError::database)?
            .query_map([&meeting_id], |row| row.get(0))
            .map_err(CommandError::database)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(CommandError::database)?;
        for contact_id in current {
            if series.attendees.iter().any(|attendee| attendee.contact_id == contact_id) {
                continue;
            }
            connection
                .execute(
                    "DELETE FROM meeting_attendees WHERE meeting_id=?1 AND contact_id=?2",
                    params![meeting_id, contact_id],
                )
                .map_err(CommandError::database)?;
        }
    }
    Ok(())
}

fn sync_series(
    connection: &mut Connection,
    previous: Option<&MeetingSeries>,
    series: &MeetingSeries,
) -> Result<i64, CommandError> {
    let today = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
    let grid_changed = previous.is_some_and(|old| {
        old.weekday != series.weekday
            || old.cadence != series.cadence
            || old.anchor_date != series.anchor_date
    });
    if grid_changed {
        // The dates themselves moved: drop untouched future rows and let the
        // generator rebuild them on the new grid.
        connection
            .execute(
                "DELETE FROM events WHERE meeting_id IN (
                     SELECT id FROM meetings WHERE series_id=?1 AND status='planned'
                       AND substr(starts_at,1,10)>=?2 AND updated_at=created_at)",
                params![series.id, today],
            )
            .map_err(CommandError::database)?;
        connection
            .execute(
                "DELETE FROM meetings WHERE series_id=?1 AND status='planned'
                   AND substr(starts_at,1,10)>=?2 AND updated_at=created_at",
                params![series.id, today],
            )
            .map_err(CommandError::database)?;
    } else if series.active {
        // Same dates, new title/place/time/people: rewrite in place so ids,
        // links and attachments survive.
        connection
            .execute(
                "UPDATE meetings SET title=?2,location=?3,project_id=?4,secretary_contact_id=?5,
                        secretary_name=?6,secretary_role=?7,secretary_phone=?8,
                        starts_at=substr(starts_at,1,10)||'T'||?9,
                        ends_at=substr(starts_at,1,10)||'T'||?10
                 WHERE series_id=?1 AND status='planned' AND substr(starts_at,1,10)>=?11
                   AND updated_at=created_at",
                params![
                    series.id,
                    series.title,
                    series.location,
                    series.project_id,
                    series.secretary_contact_id,
                    series.secretary_name,
                    series.secretary_role,
                    series.secretary_phone,
                    series.start_time,
                    series.end_time,
                    today
                ],
            )
            .map_err(CommandError::database)?;
        connection
            .execute(
                "UPDATE events SET
                     title=(SELECT m.title FROM meetings m WHERE m.id=events.meeting_id),
                     start_at=(SELECT m.starts_at FROM meetings m WHERE m.id=events.meeting_id),
                     end_at=(SELECT m.ends_at FROM meetings m WHERE m.id=events.meeting_id),
                     updated_at=?2
                 WHERE meeting_id IN (
                     SELECT id FROM meetings WHERE series_id=?1 AND substr(starts_at,1,10)>=?3)
                   AND id LIKE 'meeting:%'",
                params![series.id, now_utc(), today],
            )
            .map_err(CommandError::database)?;
    }
    generate(connection, Some(&series.id), DEFAULT_WEEKS_AHEAD)
}

pub fn delete_series(connection: &mut Connection, id: &str) -> Result<(), CommandError> {
    let today = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
    // Only untouched future occurrences go away; a meeting that was already
    // held, cancelled or edited stays in the archive.
    connection
        .execute(
            "DELETE FROM events WHERE meeting_id IN (
                SELECT id FROM meetings
                WHERE series_id=?1 AND status='planned' AND substr(starts_at,1,10)>=?2)",
            params![id, today],
        )
        .map_err(CommandError::database)?;
    connection
        .execute(
            "DELETE FROM meetings WHERE series_id=?1 AND status='planned' AND substr(starts_at,1,10)>=?2",
            params![id, today],
        )
        .map_err(CommandError::database)?;
    let affected = connection
        .execute("DELETE FROM meeting_series WHERE id=?1", [id])
        .map_err(CommandError::database)?;
    if affected == 0 {
        return Err(CommandError::not_found("سری جلسه پیدا نشد."));
    }
    Ok(())
}

/// Turns a follow-up (مصوبه) into an agenda item for the next planned meeting
/// of the same series, keeping its owner and marking where it came from.
pub fn promote_to_next_agenda(connection: &Connection, item_id: &str) -> Result<String, CommandError> {
    let row: Option<(String, String, String, Option<String>)> = connection
        .query_row(
            "SELECT meeting_id,kind,title,owner_contact_id FROM meeting_items WHERE id=?1",
            [item_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(CommandError::database)?;
    let Some((meeting_id, kind, title, owner)) = row else {
        return Err(CommandError::not_found("مصوبه پیدا نشد."));
    };
    if kind != "followup" {
        return Err(CommandError::validation(
            "kind",
            "فقط مصوبه را می‌توان به دستور کار جلسهٔ بعد فرستاد.",
        ));
    }
    let (series_id, starts_at): (Option<String>, String) = connection
        .query_row(
            "SELECT series_id,starts_at FROM meetings WHERE id=?1",
            [&meeting_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(CommandError::database)?;
    let Some(series_id) = series_id else {
        return Err(CommandError::validation(
            "series",
            "این جلسه به سری هفتگی وصل نیست.",
        ));
    };
    let next: Option<String> = connection
        .query_row(
            "SELECT id FROM meetings WHERE series_id=?1 AND starts_at>?2 AND status='planned'
             ORDER BY starts_at LIMIT 1",
            params![series_id, starts_at],
            |row| row.get(0),
        )
        .optional()
        .map_err(CommandError::database)?;
    let Some(next_id) = next else {
        return Err(CommandError::not_found("جلسهٔ بعدی برای این سری وجود ندارد."));
    };
    let exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM meeting_items WHERE meeting_id=?1 AND kind='agenda' AND title=?2)",
            params![next_id, title],
            |row| row.get(0),
        )
        .map_err(CommandError::database)?;
    if !exists {
        let position: i64 = connection
            .query_row(
                "SELECT COALESCE(MAX(position),-1)+1 FROM meeting_items WHERE meeting_id=?1",
                [&next_id],
                |row| row.get(0),
            )
            .map_err(CommandError::database)?;
        connection
            .execute(
                "INSERT INTO meeting_items(id,meeting_id,kind,title,owner_contact_id,due_date,
                                          task_id,status,progress,closed_at,position,created_at,
                                          carried_from_meeting_id)
                 VALUES (?1,?2,'agenda',?3,?4,NULL,NULL,'open',0,NULL,?5,?6,?7)",
                params![
                    Uuid::new_v4().hyphenated().to_string(),
                    next_id,
                    title,
                    owner,
                    position,
                    now_utc(),
                    meeting_id
                ],
            )
            .map_err(CommandError::database)?;
    }
    Ok(next_id)
}

/// The dates a series falls on between `from` and `until`, inclusive.
fn series_dates(series: &MeetingSeries, from: NaiveDate, until: NaiveDate) -> Vec<NaiveDate> {
    let mut dates = Vec::new();
    let Ok(anchor) = NaiveDate::parse_from_str(&series.anchor_date, "%Y-%m-%d") else {
        return dates;
    };
    if series.cadence == "monthly" {
        let mut year = from.year();
        let mut month = from.month();
        loop {
            let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
                break;
            };
            if first > until {
                break;
            }
            if first >= from {
                dates.push(first);
            }
            month += 1;
            if month > 12 {
                month = 1;
                year += 1;
            }
        }
        return dates;
    }
    let step = if series.cadence == "biweekly" { 14 } else { 7 };
    let mut date = anchor;
    if date < from {
        let diff = (from - anchor).num_days();
        let jumps = (diff + step - 1) / step;
        date = anchor + Duration::days(jumps * step);
    }
    while date <= until {
        dates.push(date);
        date += Duration::days(step);
    }
    dates
}

/// Agenda items the previous meeting of this series pushed to the next one:
/// title, owner and the meeting they came from.
fn deferred_titles(
    connection: &Connection,
    series_id: &str,
    before: &str,
) -> Result<Vec<(String, Option<String>, String)>, CommandError> {
    let mut statement = connection
        .prepare(
            "SELECT title,owner_contact_id,meeting_id FROM meeting_items
             WHERE kind='agenda' AND status='deferred' AND meeting_id = (
                 SELECT id FROM meetings WHERE series_id=?1 AND starts_at<?2
                 ORDER BY starts_at DESC LIMIT 1
             )",
        )
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map(params![series_id, before], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    Ok(rows)
}

/// "موکول به جلسهٔ بعد" has to actually move the item: when a meeting is saved
/// with deferred agenda rows, they are copied into the next planned occurrence.
fn push_deferred_items(connection: &Connection, meeting_id: &str) -> Result<(), CommandError> {
    let (series_id, starts_at): (Option<String>, String) = connection
        .query_row(
            "SELECT series_id,starts_at FROM meetings WHERE id=?1",
            [meeting_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(CommandError::database)?;
    let Some(series_id) = series_id else {
        return Ok(());
    };
    let next: Option<String> = connection
        .query_row(
            "SELECT id FROM meetings WHERE series_id=?1 AND starts_at>?2 AND status='planned'
             ORDER BY starts_at LIMIT 1",
            params![series_id, starts_at],
            |row| row.get(0),
        )
        .optional()
        .map_err(CommandError::database)?;
    let Some(next_id) = next else {
        return Ok(());
    };
    let deferred: Vec<(String, Option<String>)> = connection
        .prepare(
            "SELECT title,owner_contact_id FROM meeting_items
             WHERE meeting_id=?1 AND kind='agenda' AND status='deferred'",
        )
        .map_err(CommandError::database)?
        .query_map([meeting_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    for (title, owner) in deferred {
        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM meeting_items WHERE meeting_id=?1 AND kind='agenda' AND title=?2)",
                params![next_id, title],
                |row| row.get(0),
            )
            .map_err(CommandError::database)?;
        if exists {
            continue;
        }
        let position: i64 = connection
            .query_row(
                "SELECT COALESCE(MAX(position),-1)+1 FROM meeting_items WHERE meeting_id=?1",
                [&next_id],
                |row| row.get(0),
            )
            .map_err(CommandError::database)?;
        connection
            .execute(
                "INSERT INTO meeting_items(id,meeting_id,kind,title,owner_contact_id,due_date,
                                          task_id,status,progress,closed_at,position,created_at,
                                          carried_from_meeting_id)
                 VALUES (?1,?2,'agenda',?3,?4,NULL,NULL,'open',0,NULL,?5,?6,?7)",
                params![
                    Uuid::new_v4().hyphenated().to_string(),
                    next_id,
                    title,
                    owner,
                    position,
                    now_utc(),
                    meeting_id
                ],
            )
            .map_err(CommandError::database)?;
    }
    Ok(())
}

fn generate_series(
    connection: &Connection,
    series: &MeetingSeries,
    weeks_ahead: i64,
) -> Result<i64, CommandError> {
    if !series.active {
        return Ok(0);
    }
    let today = chrono::Local::now().date_naive();
    // The series decides how far ahead it reaches; without an explicit end the
    // old eight-week horizon stays in place.
    let until = match series
        .until_date
        .as_deref()
        .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
    {
        Some(date) => date,
        None => today + Duration::days(weeks_ahead.max(1) * 7),
    };
    if until < today {
        return Ok(0);
    }
    // Occurrences that already exist are skipped below, so refresh their
    // attendee lists first; otherwise members added to the series after the
    // first generation never reach the calendar.
    reconcile_series_attendees(connection, series, &today.format("%Y-%m-%d").to_string())?;
    let mut created = 0;
    let now = now_utc();
    for date in series_dates(series, today, until) {
        let occurrence = date.format("%Y-%m-%d").to_string();
        let starts_at = format!("{occurrence}T{}", series.start_time);
        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM meetings WHERE series_id=?1 AND occurrence_date=?2)",
                params![series.id, occurrence],
                |row| row.get(0),
            )
            .map_err(CommandError::database)?;
        if exists {
            continue;
        }
        let meeting_id = Uuid::new_v4().hyphenated().to_string();
        let ends_at = format!("{occurrence}T{}", series.end_time);
        connection
            .execute(
                "INSERT INTO meetings(id,title,agenda,minutes,location,starts_at,ends_at,status,
                                      project_id,created_at,updated_at,series_id,occurrence_date,
                                      secretary_contact_id,secretary_name,secretary_role,
                                      secretary_phone)
                 VALUES (?1,?2,?3,'',?4,?5,?6,'planned',?7,?8,?8,?9,?10,?11,?12,?13,?14)",
                params![
                    meeting_id,
                    series.title,
                    series.agenda,
                    series.location,
                    starts_at,
                    ends_at,
                    series.project_id,
                    now,
                    series.id,
                    occurrence,
                    series.secretary_contact_id,
                    series.secretary_name,
                    series.secretary_role,
                    series.secretary_phone
                ],
            )
            .map_err(CommandError::database)?;
        for attendee in &series.attendees {
            connection
                .execute(
                    "INSERT OR IGNORE INTO meeting_attendees(meeting_id,contact_id,required,attendance,late_minutes)
                     VALUES (?1,?2,?3,'unknown',0)",
                    params![meeting_id, attendee.contact_id, i64::from(attendee.required)],
                )
                .map_err(CommandError::database)?;
        }
        // Agenda belongs to each meeting: the only items carried in
        // automatically are the ones the previous meeting deferred.
        let mut agenda: Vec<(String, Option<String>, String)> = Vec::new();
        for entry in deferred_titles(connection, &series.id, &starts_at)? {
            if !agenda.iter().any(|existing| existing.0 == entry.0) {
                agenda.push(entry);
            }
        }
        for (position, (title, owner, source_id)) in agenda.iter().enumerate() {
            connection
                .execute(
                    "INSERT INTO meeting_items(id,meeting_id,kind,title,owner_contact_id,due_date,
                                              task_id,status,progress,closed_at,position,created_at,
                                              carried_from_meeting_id)
                     VALUES (?1,?2,'agenda',?3,?4,NULL,NULL,'open',0,NULL,?5,?6,?7)",
                    params![
                        Uuid::new_v4().hyphenated().to_string(),
                        meeting_id,
                        title,
                        owner,
                        position as i64,
                        now,
                        source_id
                    ],
                )
                .map_err(CommandError::database)?;
        }
        sync_event(
            connection,
            &meeting_id,
            &series.title,
            &starts_at,
            &ends_at,
            "planned",
            &now,
            &now,
        )?;
        created += 1;
    }
    Ok(created)
}

pub fn generate(connection: &mut Connection, series_id: Option<&str>, weeks_ahead: i64) -> Result<i64, CommandError> {
    let series = match series_id {
        Some(id) => vec![series_by_id(connection, id)?
            .ok_or_else(|| CommandError::not_found("سری جلسه پیدا نشد."))?],
        None => list_series(connection)?,
    };
    let transaction = connection.transaction().map_err(CommandError::database)?;
    let mut created = 0;
    for entry in &series {
        created += generate_series(&transaction, entry, weeks_ahead)?;
    }
    transaction.commit().map_err(CommandError::database)?;
    Ok(created)
}

/// The office letter's weekly calendar, inserted once. Idempotent by title so
/// pressing the button twice never duplicates a series.
pub fn seed_plan(connection: &mut Connection) -> Result<Vec<MeetingSeries>, CommandError> {
    let seeds: &[(&str, &str, i64, &str, &str, &str, &str, &str, &str, &str)] = &[
        ("پروژه رواق امیرالمؤمنین", "پروژه‌ها", 0, "06:30", "07:30", "weekly", "مدیرعامل، مدیر فنی و اجرایی، رئیس تولید، رئیس دفتر فنی، مسئول هر پروژه مرتبط، کارشناس کنترل پروژه", "", "", ""),
        ("پروژه قم و سایر پروژه‌ها", "پروژه‌ها", 0, "07:30", "08:30", "weekly", "مدیرعامل، مدیر فنی و اجرایی، رئیس تولید، رئیس دفتر فنی، مسئول هر پروژه مرتبط، کارشناس کنترل پروژه", "", "", ""),
        ("پروژه کاظمین", "پروژه‌ها", 0, "08:30", "09:30", "weekly", "مدیرعامل، مدیر فنی و اجرایی، رئیس تولید، رئیس دفتر فنی، مسئول هر پروژه مرتبط، کارشناس کنترل پروژه", "", "", ""),
        ("بازرگانی", "بازرگانی", 2, "06:30", "07:30", "weekly", "مدیرعامل، مدیر بازرگانی، کارشناس بازرگانی", "", "", ""),
        ("امور مالی", "مالی", 2, "07:30", "08:30", "weekly", "مدیرعامل، مدیر توسعه منابع و مدیریت، رئیس حسابداری، مدیر حسابرسی داخلی، مدیر طرح و برنامه", "", "", ""),
        ("انبار", "انبار", 2, "08:30", "09:30", "weekly", "مدیرعامل، مدیر توسعه منابع و مدیریت، رئیس حسابداری، مدیر حسابرسی داخلی، مدیر طرح و برنامه، مسئول انبار", "", "", ""),
        ("تولید", "تولید", 3, "06:30", "07:30", "weekly", "مدیرعامل، رئیس تولید، مسئولان خطوط تولید کاشی و چوب", "", "", ""),
        ("توسعه", "توسعه", 3, "07:30", "08:30", "weekly", "مدیرعامل، مدیر طرح و برنامه، رئیس امور اجرایی کارخانه، رئیس تولید", "محمدرضا دایی صراف", "مدیر طرح و برنامه", "09301333200"),
        ("روابط عمومی (هفته اول چرخه)", "روابط عمومی", 3, "08:30", "09:30", "biweekly", "مدیرعامل، مدیر طرح و برنامه، مدیر بازرگانی، کارشناس روابط عمومی", "خانم آخوند شریف", "کارشناس روابط عمومی", "09157218099"),
        ("تعالی سازمانی (هفته دوم چرخه)", "تعالی سازمانی", 3, "08:30", "09:30", "biweekly", "مدیرعامل، مدیر طرح و برنامه و تعالی سازمانی؛ سایر مدعوین بر اساس گزارش‌ها", "محمدرضا دایی صراف", "مدیر طرح و برنامه", "09301333200"),
        ("شورای مدیران", "شورای مدیران", 6, "08:00", "10:00", "monthly", "مدیرعامل، مدیر فنی و اجرایی، مدیر طرح و برنامه و تعالی سازمانی، مدیر بازرگانی، مدیر توسعه منابع و مدیریت", "محمدرضا دایی صراف", "مدیر طرح و برنامه", "09301333200"),
    ];
    let today = chrono::Local::now().date_naive();
    let mut created = Vec::new();
    for (index, seed) in seeds.iter().enumerate() {
        let (title, unit, weekday, start_time, end_time, cadence, members, secretary, role, phone) = *seed;
        let exists: bool = connection
            .query_row("SELECT EXISTS(SELECT 1 FROM meeting_series WHERE title=?1)", [title], |row| row.get(0))
            .map_err(CommandError::database)?;
        if exists {
            continue;
        }
        let anchor = next_weekday(today, weekday as u32);
        // The two biweekly meetings alternate: the second one starts a week
        // later so "first / second week of the cycle" line up.
        let anchor = if cadence == "biweekly" && index % 2 == 1 {
            anchor + Duration::days(7)
        } else {
            anchor
        };
        let draft = MeetingSeriesDraft {
            title: title.to_owned(),
            unit: unit.to_owned(),
            agenda: if members.is_empty() {
                String::new()
            } else {
                format!("اعضا و مدعوین: {members}")
            },
            location: String::new(),
            weekday,
            start_time: start_time.to_owned(),
            end_time: end_time.to_owned(),
            cadence: cadence.to_owned(),
            anchor_date: anchor.format("%Y-%m-%d").to_string(),
            project_id: None,
            secretary_contact_id: None,
            secretary_name: secretary.to_owned(),
            secretary_role: role.to_owned(),
            secretary_phone: phone.to_owned(),
            attendees: Vec::new(),
            active: true,
            until_date: None,
            agenda_items: Vec::new(),
        };
        created.push(save_series(connection, None, draft)?);
    }
    list_series(connection)
}

/// The next date (today included) that falls on `weekday` (0 = Sunday).
fn next_weekday(today: NaiveDate, weekday: u32) -> NaiveDate {
    let current = today.weekday().num_days_from_sunday();
    let delta = (weekday + 7 - current) % 7;
    today + Duration::days(i64::from(delta))
}

fn attendance_label(state: &str) -> &'static str {
    match state {
        "present" => "حاضر",
        "late" => "با تأخیر",
        "absent" => "غایب",
        "excused" => "با اطلاع",
        _ => "نامشخص",
    }
}

fn action_label(state: &str) -> &'static str {
    match state {
        "in_progress" => "در جریان",
        "done" => "انجام شد",
        "cancelled" => "لغو شد",
        _ => "باز",
    }
}

fn meeting_color(status: &str) -> &'static str {
    match status {
        "held" => "#B8D935",
        "held_late" => "#E0A23C",
        "cancelled" => "#9AA4B2",
        _ => "#4F55DA",
    }
}

/// Mirror a meeting into the calendar so one row drives the chip, the reminder
/// and the status island. The event keeps its own id (`meeting:<id>`) and a
/// `meeting_id` back-link, so the calendar never edits it directly.
fn sync_event(
    connection: &Connection,
    id: &str,
    title: &str,
    starts_at: &str,
    ends_at: &str,
    status: &str,
    created_at: &str,
    updated_at: &str,
) -> Result<(), CommandError> {
    connection
        .execute(
            "INSERT INTO events(id,title,start_at,end_at,start_tz,end_tz,start_utc,end_utc,
                                all_day,category,color,linked_task_id,note,reminders,
                                created_at,updated_at,rrule,recurrence_final_at,rdate,exdate,
                                meeting_id)
             VALUES (?1,?2,?3,?4,NULL,NULL,NULL,NULL,0,'',?5,NULL,'','[60]',?6,?7,
                     NULL,NULL,NULL,NULL,?8)
             ON CONFLICT(id) DO UPDATE SET
                title=excluded.title,
                start_at=excluded.start_at,
                end_at=excluded.end_at,
                color=excluded.color,
                updated_at=excluded.updated_at,
                meeting_id=excluded.meeting_id",
            params![
                format!("meeting:{id}"),
                title,
                starts_at,
                ends_at,
                meeting_color(status),
                created_at,
                updated_at,
                id
            ],
        )
        .map_err(CommandError::database)?;
    Ok(())
}

fn remove_events(connection: &Connection, meeting_id: &str) -> Result<(), CommandError> {
    connection
        .execute("DELETE FROM events WHERE meeting_id=?1", [meeting_id])
        .map_err(CommandError::database)?;
    Ok(())
}

/// A follow-up with a due date is a commitment someone owns, so it belongs on
/// the calendar as a read-only all-day chip. The chip keeps `meeting_id` so a
/// click opens the meeting it came out of, and the owner's name is in the
/// title so the day view says whose work it is.
fn sync_item_events(connection: &Connection, meeting_id: &str) -> Result<(), CommandError> {
    connection
        .execute(
            "DELETE FROM events WHERE meeting_id=?1 AND id LIKE 'meeting-item:%'",
            [meeting_id],
        )
        .map_err(CommandError::database)?;
    let rows: Vec<(String, String, Option<String>, Option<String>, String)> = connection
        .prepare(
            "SELECT id,title,owner_contact_id,due_date,status FROM meeting_items
             WHERE meeting_id=?1 AND kind='followup'",
        )
        .map_err(CommandError::database)?
        .query_map([meeting_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    let now = now_utc();
    for (id, title, owner_id, due_date, status) in rows {
        let Some(due) = due_date else { continue };
        if status == "done" || status == "cancelled" {
            continue;
        }
        let owner_name: Option<String> = match owner_id.as_deref() {
            Some(contact_id) => connection
                .query_row("SELECT name FROM contacts WHERE id=?1", [contact_id], |row| row.get(0))
                .optional()
                .map_err(CommandError::database)?,
            None => None,
        };
        let label = match owner_name.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => format!("{title} — {name}"),
            None => title,
        };
        let note = match owner_name.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => format!("مصوبه برای {name}"),
            None => String::new(),
        };
        connection
            .execute(
                "INSERT INTO events(id,title,start_at,end_at,start_tz,end_tz,start_utc,end_utc,
                                    all_day,category,color,linked_task_id,note,reminders,
                                    created_at,updated_at,rrule,recurrence_final_at,rdate,exdate,
                                    meeting_id)
                 VALUES (?1,?2,?3,?4,NULL,NULL,NULL,NULL,1,'',?5,NULL,?6,'[]',?7,?7,
                         NULL,NULL,NULL,NULL,?8)
                 ON CONFLICT(id) DO UPDATE SET
                    title=excluded.title,
                    start_at=excluded.start_at,
                    end_at=excluded.end_at,
                    note=excluded.note,
                    updated_at=excluded.updated_at,
                    meeting_id=excluded.meeting_id",
                params![
                    format!("meeting-item:{id}"),
                    label,
                    format!("{due}T00:00"),
                    format!("{due}T23:59"),
                    "#E08A3C",
                    note,
                    now,
                    meeting_id
                ],
            )
            .map_err(CommandError::database)?;
    }
    Ok(())
}

/// A plain Markdown file: the minutes are meant to be read, mailed or pasted
/// into a report, not re-imported.
pub fn export(connection: &Connection, id: &str, path: &Path) -> Result<MeetingExport, CommandError> {
    let meeting = meeting_by_id(connection, id)?
        .ok_or_else(|| CommandError::not_found("جلسه پیدا نشد."))?;
    let mut text = String::new();
    text.push_str(&format!("# {}\n\n", meeting.title));
    text.push_str(&format!("- زمان: {} تا {}\n", meeting.starts_at.replace('T', " "), meeting.ends_at.replace('T', " ")));
    if !meeting.location.is_empty() {
        text.push_str(&format!("- مکان: {}\n", meeting.location));
    }
    if !meeting.secretary_name.is_empty() || !meeting.secretary_role.is_empty() {
        let role = if meeting.secretary_role.is_empty() {
            String::new()
        } else {
            format!(" ({})", meeting.secretary_role)
        };
        let phone = if meeting.secretary_phone.is_empty() {
            String::new()
        } else {
            format!(" — {}", meeting.secretary_phone)
        };
        text.push_str(&format!("- دبیر جلسه: {}{}{}\n", meeting.secretary_name, role, phone));
    }
    text.push_str(&format!("- وضعیت: {}\n\n", meeting.status));
    if !meeting.agenda.is_empty() {
        text.push_str("## دستور کار\n\n");
        text.push_str(&meeting.agenda);
        text.push_str("\n\n");
    }
    if !meeting.attendees.is_empty() {
        text.push_str("## اعضا و حضور\n\n");
        for attendee in &meeting.attendees {
            let late = if attendee.attendance == "late" && attendee.late_minutes > 0 {
                format!(" ({} دقیقه)", attendee.late_minutes)
            } else {
                String::new()
            };
            text.push_str(&format!(
                "- {} — {}{}\n",
                attendee.contact_id,
                attendance_label(&attendee.attendance),
                late
            ));
        }
        text.push('\n');
    }
    let agenda_items: Vec<_> = meeting.items.iter().filter(|item| item.kind == "agenda").collect();
    if !agenda_items.is_empty() {
        text.push_str("## بندهای دستور کار\n\n");
        for item in agenda_items {
            let task = if item.task_id.is_some() { " [تسک]" } else { "" };
            text.push_str(&format!("- {}{}\n", item.title, task));
        }
        text.push('\n');
    }
    let followups: Vec<_> = meeting.items.iter().filter(|item| item.kind == "followup").collect();
    if !followups.is_empty() {
        text.push_str("## پیگیری‌ها\n\n");
        for item in followups {
            let due = item.due_date.as_deref().map(|date| format!(" — تا {date}")).unwrap_or_default();
            text.push_str(&format!(
                "- {}{} — {} ({}٪)\n",
                item.title,
                due,
                action_label(&item.status),
                item.progress
            ));
        }
        text.push('\n');
    }
    if !meeting.minutes.is_empty() {
        text.push_str("## صورت‌جلسه\n\n");
        text.push_str(&meeting.minutes);
        text.push('\n');
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(CommandError::system)?;
        }
    }
    std::fs::write(path, text.as_bytes()).map_err(CommandError::system)?;
    let bytes = std::fs::metadata(path).map_err(CommandError::system)?.len();
    Ok(MeetingExport {
        path: path.to_string_lossy().to_string(),
        bytes,
    })
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn write_csv(path: &Path, text: &str) -> Result<MeetingExport, CommandError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(CommandError::system)?;
        }
    }
    std::fs::write(path, text.as_bytes()).map_err(CommandError::system)?;
    let bytes = std::fs::metadata(path).map_err(CommandError::system)?.len();
    Ok(MeetingExport {
        path: path.to_string_lossy().to_string(),
        bytes,
    })
}

/// Every follow-up across every meeting, as a spreadsheet the office can sort
/// and filter: who owes what, by when, and how far along it is.
pub fn export_actions(connection: &Connection, path: &Path) -> Result<MeetingExport, CommandError> {
    let mut statement = connection
        .prepare(
            "SELECT m.title, m.starts_at, mi.title, COALESCE(c.name,''), COALESCE(mi.due_date,''),
                    mi.status, mi.progress, COALESCE(mi.closed_at,'')
             FROM meeting_items mi
             JOIN meetings m ON m.id = mi.meeting_id
             LEFT JOIN contacts c ON c.id = mi.owner_contact_id
             WHERE mi.kind='followup'
             ORDER BY m.starts_at DESC, mi.position",
        )
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    let mut text = String::from("جلسه,تاریخ جلسه,مصوبه,مسئول,مهلت,وضعیت,پیشرفت,تاریخ بستن\n");
    for (meeting, starts_at, item, owner, due, status, progress, closed_at) in rows {
        text.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            csv_escape(&meeting),
            csv_escape(&starts_at.replace('T', " ")),
            csv_escape(&item),
            csv_escape(&owner),
            csv_escape(&due),
            csv_escape(action_label(&status)),
            progress,
            csv_escape(&closed_at)
        ));
    }
    write_csv(path, &text)
}

/// The weekly meeting calendar itself — one row per series.
pub fn export_schedule(connection: &Connection, path: &Path) -> Result<MeetingExport, CommandError> {
    let series = list_series(connection)?;
    let mut text = String::from("عنوان,واحد,روز,شروع,پایان,تکرار,دبیر,سمت,تلفن,اعضا\n");
    for entry in series {
        text.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&entry.title),
            csv_escape(&entry.unit),
            csv_escape(weekday_label(entry.weekday)),
            csv_escape(&entry.start_time),
            csv_escape(&entry.end_time),
            csv_escape(cadence_label(&entry.cadence)),
            csv_escape(&entry.secretary_name),
            csv_escape(&entry.secretary_role),
            csv_escape(&entry.secretary_phone),
            csv_escape(&entry.agenda)
        ));
    }
    write_csv(path, &text)
}

fn weekday_label(weekday: i64) -> &'static str {
    match weekday {
        0 => "یکشنبه",
        1 => "دوشنبه",
        2 => "سه‌شنبه",
        3 => "چهارشنبه",
        4 => "پنجشنبه",
        5 => "جمعه",
        _ => "شنبه",
    }
}

fn cadence_label(cadence: &str) -> &'static str {
    match cadence {
        "biweekly" => "دو هفته یک‌بار",
        "monthly" => "ماهانه",
        _ => "هفتگی",
    }
}

/// Open follow-ups from earlier meetings of the same series (or, for a
/// standalone meeting, the same title), ready to be dropped into the agenda.
pub fn agenda_suggestions(
    connection: &Connection,
    series_id: Option<&str>,
    meeting_id: Option<&str>,
) -> Result<Vec<AgendaSuggestion>, CommandError> {
    let target = match meeting_id {
        Some(id) => meeting_by_id(connection, id)?,
        None => None,
    };
    let series = series_id
        .map(str::to_owned)
        .or_else(|| target.as_ref().and_then(|meeting| meeting.series_id.clone()));
    let title = target.as_ref().map(|meeting| meeting.title.clone());
    let before = target
        .as_ref()
        .map(|meeting| meeting.starts_at.clone())
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%dT%H:%M").to_string());
    let today = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();

    let mut previous: Vec<Meeting> = Vec::new();
    if let Some(series) = series.as_deref() {
        let mut statement = connection
            .prepare(&format!(
                "SELECT {MEETING_COLUMNS} FROM meetings
                 WHERE series_id=?1 AND starts_at<?2 AND status<>'cancelled'
                 ORDER BY starts_at DESC"
            ))
            .map_err(CommandError::database)?;
        previous = statement
            .query_map(params![series, before], read_meeting)
            .map_err(CommandError::database)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(CommandError::database)?;
    } else if let Some(title) = title.as_deref() {
        let mut statement = connection
            .prepare(&format!(
                "SELECT {MEETING_COLUMNS} FROM meetings
                 WHERE title=?1 AND starts_at<?2 AND status<>'cancelled'
                 ORDER BY starts_at DESC"
            ))
            .map_err(CommandError::database)?;
        previous = statement
            .query_map(params![title, before], read_meeting)
            .map_err(CommandError::database)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(CommandError::database)?;
    }

    let mut seen = std::collections::HashSet::new();
    let mut suggestions = Vec::new();
    for meeting in &mut previous {
        meeting_links(connection, meeting)?;
        for item in meeting
            .items
            .iter()
            .filter(|item| item.kind == "followup" && (item.status == "open" || item.status == "in_progress"))
        {
            if !seen.insert(item.title.clone()) {
                continue;
            }
            suggestions.push(AgendaSuggestion {
                source_meeting_id: meeting.id.clone(),
                source_meeting_title: meeting.title.clone(),
                source_date: meeting.starts_at.clone(),
                title: item.title.clone(),
                owner_contact_id: item.owner_contact_id.clone(),
                due_date: item.due_date.clone(),
                status: item.status.clone(),
                overdue: item.due_date.as_deref().is_some_and(|due| due < today.as_str()),
            });
        }
    }
    suggestions.sort_by(|left, right| {
        right
            .overdue
            .cmp(&left.overdue)
            .then_with(|| left.due_date.cmp(&right.due_date))
    });
    Ok(suggestions)
}

pub fn report(connection: &Connection) -> Result<Vec<MeetingReportRow>, CommandError> {
    let today = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
    let mut meetings = list(connection)?;
    meetings.sort_by(|left, right| right.starts_at.cmp(&left.starts_at));
    Ok(meetings
        .into_iter()
        .map(|meeting| {
            let mut present = 0;
            let mut late = 0;
            let mut absent = 0;
            for attendee in &meeting.attendees {
                match attendee.attendance.as_str() {
                    "present" => present += 1,
                    "late" => late += 1,
                    "absent" | "excused" => absent += 1,
                    _ => {}
                }
            }
            let mut actions = 0;
            let mut actions_open = 0;
            let mut actions_done = 0;
            let mut actions_overdue = 0;
            for item in meeting.items.iter().filter(|item| item.kind == "followup") {
                actions += 1;
                match item.status.as_str() {
                    "done" => actions_done += 1,
                    "open" | "in_progress" => {
                        actions_open += 1;
                        if item.due_date.as_deref().is_some_and(|due| due < today.as_str()) {
                            actions_overdue += 1;
                        }
                    }
                    _ => {}
                }
            }
            MeetingReportRow {
                meeting_id: meeting.id,
                title: meeting.title,
                starts_at: meeting.starts_at,
                status: meeting.status,
                attendees: meeting.attendees.len() as i64,
                present,
                late,
                absent,
                actions,
                actions_open,
                actions_done,
                actions_overdue,
            }
        })
        .collect())
}

pub fn export_report(connection: &Connection, path: &Path) -> Result<MeetingExport, CommandError> {
    let rows = report(connection)?;
    let mut text = String::from("تاریخ,جلسه,وضعیت,مدعو,حاضر,با تأخیر,غایب,مصوبات,باز,انجام‌شده,عقب‌افتاده\n");
    for row in rows {
        text.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&row.starts_at.replace('T', " ")),
            csv_escape(&row.title),
            csv_escape(&row.status),
            row.attendees,
            row.present,
            row.late,
            row.absent,
            row.actions,
            row.actions_open,
            row.actions_done,
            row.actions_overdue
        ));
    }
    write_csv(path, &text)
}

pub fn migrate(transaction: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS meetings (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            agenda TEXT NOT NULL DEFAULT '',
            minutes TEXT NOT NULL DEFAULT '',
            location TEXT NOT NULL DEFAULT '',
            starts_at TEXT NOT NULL,
            ends_at TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'planned',
            project_id TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_meetings_starts ON meetings(starts_at);
         CREATE TABLE IF NOT EXISTS meeting_attendees (
            meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            contact_id TEXT NOT NULL,
            required INTEGER NOT NULL DEFAULT 1,
            attendance TEXT NOT NULL DEFAULT 'unknown',
            late_minutes INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (meeting_id, contact_id)
         );
         CREATE TABLE IF NOT EXISTS meeting_items (
            id TEXT PRIMARY KEY,
            meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            kind TEXT NOT NULL DEFAULT 'agenda',
            title TEXT NOT NULL,
            owner_contact_id TEXT,
            due_date TEXT,
            task_id TEXT,
            position INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            carried_from_meeting_id TEXT
         );
         CREATE INDEX IF NOT EXISTS idx_meeting_items_meeting ON meeting_items(meeting_id, position);
         CREATE INDEX IF NOT EXISTS idx_meeting_items_task ON meeting_items(task_id);",
    )
}

#[tauri::command]
pub fn list_meetings(db: State<'_, AppDb>) -> Result<Vec<Meeting>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    list(&connection)
}

#[tauri::command]
pub fn save_meeting(
    db: State<'_, AppDb>,
    id: Option<String>,
    draft: MeetingDraft,
) -> Result<Meeting, CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    save(&mut connection, id.as_deref(), draft)
}

#[tauri::command]
pub fn delete_meeting(db: State<'_, AppDb>, id: String) -> Result<(), CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    delete(&mut connection, &id)
}

#[tauri::command]
pub fn delete_meetings(db: State<'_, AppDb>, ids: Vec<String>) -> Result<usize, CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    delete_many(&mut connection, &ids)
}

#[tauri::command]
pub fn export_meeting(
    db: State<'_, AppDb>,
    id: String,
    path: String,
) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export(&connection, &id, Path::new(&path))
}

#[tauri::command]
pub fn list_meeting_series(db: State<'_, AppDb>) -> Result<Vec<MeetingSeries>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    list_series(&connection)
}

#[tauri::command]
pub fn save_meeting_series(
    db: State<'_, AppDb>,
    id: Option<String>,
    draft: MeetingSeriesDraft,
) -> Result<MeetingSeries, CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    save_series_and_sync(&mut connection, id.as_deref(), draft)
}

#[tauri::command]
pub fn delete_meeting_series(db: State<'_, AppDb>, id: String) -> Result<(), CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    delete_series(&mut connection, &id)
}

#[tauri::command]
pub fn generate_meeting_occurrences(
    db: State<'_, AppDb>,
    series_id: Option<String>,
    weeks_ahead: Option<i64>,
) -> Result<i64, CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    generate(
        &mut connection,
        series_id.as_deref(),
        weeks_ahead.unwrap_or(DEFAULT_WEEKS_AHEAD),
    )
}

#[tauri::command]
pub fn seed_meeting_plan(db: State<'_, AppDb>) -> Result<Vec<MeetingSeries>, CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    seed_plan(&mut connection)
}

#[tauri::command]
pub fn promote_meeting_item_to_next_agenda(
    db: State<'_, AppDb>,
    item_id: String,
) -> Result<String, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    promote_to_next_agenda(&connection, &item_id)
}

#[tauri::command]
pub fn export_meeting_actions(db: State<'_, AppDb>, path: String) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export_actions(&connection, Path::new(&path))
}

#[tauri::command]
pub fn export_meeting_schedule(db: State<'_, AppDb>, path: String) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export_schedule(&connection, Path::new(&path))
}

#[tauri::command]
pub fn meeting_agenda_suggestions(
    db: State<'_, AppDb>,
    series_id: Option<String>,
    meeting_id: Option<String>,
) -> Result<Vec<AgendaSuggestion>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    agenda_suggestions(&connection, series_id.as_deref(), meeting_id.as_deref())
}

#[tauri::command]
pub fn meeting_report(db: State<'_, AppDb>) -> Result<Vec<MeetingReportRow>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    report(&connection)
}

#[tauri::command]
pub fn export_meeting_report(db: State<'_, AppDb>, path: String) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export_report(&connection, Path::new(&path))
}

mod tests {
    use super::*;

    fn memory_db() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        crate::db::migrate(&mut connection).unwrap();
        connection
    }

    fn draft() -> MeetingDraft {
        MeetingDraft {
            title: "جلسه هفتگی".into(),
            agenda: "بررسی پیشرفت".into(),
            minutes: String::new(),
            location: "اتاق جلسات".into(),
            starts_at: "2026-11-20T10:00".into(),
            ends_at: "2026-11-20T11:00".into(),
            status: "planned".into(),
            project_id: None,
            secretary_contact_id: None,
            secretary_name: String::new(),
            secretary_role: String::new(),
            secretary_phone: String::new(),
            reschedule_note: String::new(),
            attendees: vec![
                MeetingAttendee {
                    contact_id: "c1".into(),
                    required: true,
                    attendance: "late".into(),
                    late_minutes: 12,
                },
                MeetingAttendee {
                    contact_id: "c2".into(),
                    required: false,
                    attendance: "unknown".into(),
                    late_minutes: 0,
                },
            ],
            items: vec![
                MeetingItemDraft {
                    id: None,
                    kind: "agenda".into(),
                    title: "بودجه".into(),
                    owner_contact_id: Some("c1".into()),
                    due_date: None,
                    task_id: None,
                    status: "open".into(),
                    progress: 0,
                    closed_at: None,
                    carried_from_meeting_id: None,
                },
                MeetingItemDraft {
                    id: None,
                    kind: "followup".into(),
                    title: "ارسال صورت‌جلسه".into(),
                    owner_contact_id: None,
                    due_date: Some("2026-11-22".into()),
                    task_id: None,
                    status: "in_progress".into(),
                    progress: 40,
                    closed_at: None,
                    carried_from_meeting_id: None,
                },
            ],
        }
    }

    #[test]
    fn saves_attendees_and_items_together() {
        let mut connection = memory_db();
        let saved = save(&mut connection, None, draft()).unwrap();
        assert_eq!(saved.attendees.len(), 2);
        assert_eq!(saved.items.len(), 2);
        assert_eq!(saved.attendees.iter().find(|a| a.contact_id == "c1").unwrap().late_minutes, 12);
        assert_eq!(saved.items.iter().filter(|i| i.kind == "followup").count(), 1);
        assert_eq!(list(&connection).unwrap().len(), 1);
    }

    #[test]
    fn updating_replaces_children_and_keeps_the_id() {
        let mut connection = memory_db();
        let saved = save(&mut connection, None, draft()).unwrap();
        let mut next = draft();
        next.title = "جلسه فوق‌العاده".into();
        next.attendees.truncate(1);
        next.attendees[0].attendance = "present".into();
        next.attendees[0].late_minutes = 0;
        let updated = save(&mut connection, Some(&saved.id), next).unwrap();
        assert_eq!(updated.id, saved.id);
        assert_eq!(updated.title, "جلسه فوق‌العاده");
        assert_eq!(updated.attendees.len(), 1);
        assert_eq!(updated.attendees[0].attendance, "present");
    }

    #[test]
    fn rejects_an_end_before_the_start() {
        let mut connection = memory_db();
        let mut bad = draft();
        bad.ends_at = "2026-11-20T09:00".into();
        assert!(save(&mut connection, None, bad).is_err());
    }

    #[test]
    fn deleting_a_meeting_removes_its_children() {
        let mut connection = memory_db();
        let saved = save(&mut connection, None, draft()).unwrap();
        delete(&mut connection, &saved.id).unwrap();
        let attendees: i64 = connection
            .query_row("SELECT COUNT(*) FROM meeting_attendees", [], |row| row.get(0))
            .unwrap();
        assert_eq!(attendees, 0);
    }

    #[test]
    fn exports_a_markdown_minute_file() {
        let mut connection = memory_db();
        let saved = save(&mut connection, None, draft()).unwrap();
        let dir = std::env::temp_dir().join(format!("resa-meeting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("meeting.md");
        let summary = export(&connection, &saved.id, &path).unwrap();
        assert!(summary.bytes > 0);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("جلسه هفتگی"));
        assert!(text.contains("دستور کار"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn series_draft() -> MeetingSeriesDraft {
        MeetingSeriesDraft {
            title: "جلسهٔ هفتگی تست".into(),
            unit: "تولید".into(),
            agenda: "بررسی پیشرفت".into(),
            location: "اتاق جلسات".into(),
            weekday: 0,
            start_time: "06:30".into(),
            end_time: "07:30".into(),
            cadence: "weekly".into(),
            anchor_date: chrono::Local::now().date_naive().format("%Y-%m-%d").to_string(),
            project_id: None,
            secretary_contact_id: None,
            secretary_name: "دبیر تست".into(),
            secretary_role: "کارشناس".into(),
            secretary_phone: "09120000000".into(),
            attendees: vec![MeetingSeriesAttendee {
                contact_id: "c1".into(),
                required: true,
            }],
            until_date: None,
            agenda_items: vec![],
            active: true,
        }
    }

    fn draft_of(meeting: &Meeting) -> MeetingDraft {
        MeetingDraft {
            title: meeting.title.clone(),
            agenda: meeting.agenda.clone(),
            minutes: meeting.minutes.clone(),
            location: meeting.location.clone(),
            starts_at: meeting.starts_at.clone(),
            ends_at: meeting.ends_at.clone(),
            status: meeting.status.clone(),
            project_id: meeting.project_id.clone(),
            secretary_contact_id: meeting.secretary_contact_id.clone(),
            secretary_name: meeting.secretary_name.clone(),
            secretary_role: meeting.secretary_role.clone(),
            secretary_phone: meeting.secretary_phone.clone(),
            reschedule_note: meeting.reschedule_note.clone(),
            attendees: meeting.attendees.clone(),
            items: meeting
                .items
                .iter()
                .map(|item| MeetingItemDraft {
                    id: Some(item.id.clone()),
                    kind: item.kind.clone(),
                    title: item.title.clone(),
                    owner_contact_id: item.owner_contact_id.clone(),
                    due_date: item.due_date.clone(),
                    task_id: item.task_id.clone(),
                    status: item.status.clone(),
                    progress: item.progress,
                    closed_at: item.closed_at.clone(),
                    carried_from_meeting_id: item.carried_from_meeting_id.clone(),
                })
                .collect(),
        }
    }

    #[test]
    fn generating_occurrences_is_idempotent() {
        let mut connection = memory_db();
        let series = save_series(&mut connection, None, series_draft()).unwrap();
        let first = generate(&mut connection, Some(&series.id), 4).unwrap();
        assert!(first > 0);
        assert_eq!(generate(&mut connection, Some(&series.id), 4).unwrap(), 0);
        let meetings = list(&connection).unwrap();
        assert_eq!(meetings.len() as i64, first);
        assert!(meetings.iter().all(|meeting| meeting.series_id.as_deref() == Some(series.id.as_str())));
        assert_eq!(meetings[0].secretary_name, "دبیر تست");
        assert_eq!(meetings[0].attendees.len(), 1);
    }

    #[test]
    fn followups_keep_their_action_status() {
        let mut connection = memory_db();
        let mut draft = draft();
        draft.items[1].status = "done".into();
        let saved = save(&mut connection, None, draft).unwrap();
        let followup = saved.items.iter().find(|item| item.kind == "followup").unwrap();
        assert_eq!(followup.status, "done");
        assert_eq!(followup.progress, 100);
        assert!(followup.closed_at.is_some());
    }

    #[test]
    fn seeds_the_weekly_unit_plan_once() {
        let mut connection = memory_db();
        let first = seed_plan(&mut connection).unwrap();
        assert!(first.len() >= 11);
        // Seeding only defines the series; each card adds its own calendar.
        assert!(list(&connection).unwrap().is_empty());
        assert!(list_series(&connection).unwrap().len() >= 11);
        let second = seed_plan(&mut connection).unwrap();
        assert_eq!(second.len(), first.len());
    }

    #[test]
    fn exports_actions_and_schedule_csv() {
        let mut connection = memory_db();
        let saved = save(&mut connection, None, draft()).unwrap();
        let dir = std::env::temp_dir().join(format!("resa-meeting-csv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let actions = export_actions(&connection, &dir.join("actions.csv")).unwrap();
        assert!(actions.bytes > 0);
        let text = std::fs::read_to_string(dir.join("actions.csv")).unwrap();
        assert!(text.contains("ارسال صورت‌جلسه"));
        save_series(&mut connection, None, series_draft()).unwrap();
        export_schedule(&connection, &dir.join("schedule.csv")).unwrap();
        let schedule = std::fs::read_to_string(dir.join("schedule.csv")).unwrap();
        assert!(schedule.contains("جلسهٔ هفتگی تست"));
        let _ = saved;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_a_meeting_mirrors_it_into_the_calendar() {
        let mut connection = memory_db();
        let saved = save(&mut connection, None, draft()).unwrap();
        let (title, meeting_id, reminders): (String, String, String) = connection
            .query_row(
                "SELECT title,meeting_id,reminders FROM events
                 WHERE meeting_id=?1 AND id NOT LIKE 'meeting-item:%'",
                [&saved.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(title, "جلسه هفتگی");
        assert_eq!(meeting_id, saved.id);
        assert!(reminders.contains("60"));
        delete(&mut connection, &saved.id).unwrap();
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM events WHERE meeting_id=?1", [&saved.id], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn suggests_open_actions_from_previous_meetings() {
        let mut connection = memory_db();
        let series = save_series(&mut connection, None, series_draft()).unwrap();
        generate(&mut connection, Some(&series.id), 4).unwrap();
        let mut meetings = list(&connection).unwrap();
        meetings.sort_by(|left, right| left.starts_at.cmp(&right.starts_at));
        let first = meetings.first().unwrap().clone();
        let second = meetings.get(1).unwrap().clone();
        let mut next = draft_of(&first);
        next.items.push(MeetingItemDraft {
            id: None,
            kind: "followup".into(),
            title: "پیگیری بودجه".into(),
            owner_contact_id: Some("c1".into()),
            due_date: Some("2020-01-01".into()),
            task_id: None,
            status: "open".into(),
            progress: 20,
            closed_at: None,
            carried_from_meeting_id: None,
        });
        save(&mut connection, Some(&first.id), next).unwrap();
        let suggestions = agenda_suggestions(&connection, None, Some(&second.id)).unwrap();
        assert!(suggestions.iter().any(|row| row.title == "پیگیری بودجه" && row.overdue));
    }

    #[test]
    fn report_counts_attendance_and_actions() {
        let mut connection = memory_db();
        save(&mut connection, None, draft()).unwrap();
        let rows = report(&connection).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].attendees, 2);
        assert_eq!(rows[0].late, 1);
        assert_eq!(rows[0].actions, 1);
        assert_eq!(rows[0].actions_open, 1);
        assert_eq!(rows[0].actions_overdue, 1);
    }

    #[test]
    fn moving_a_meeting_keeps_the_reason_and_moves_the_event() {
        let mut connection = memory_db();
        let saved = save(&mut connection, None, draft()).unwrap();
        let mut moved = draft_of(&saved);
        moved.starts_at = "2026-11-21T12:00".into();
        moved.ends_at = "2026-11-21T13:00".into();
        moved.reschedule_note = "تعطیلی".into();
        let updated = save(&mut connection, Some(&saved.id), moved).unwrap();
        assert_eq!(updated.starts_at, "2026-11-21T12:00");
        assert_eq!(updated.reschedule_note, "تعطیلی");
        let (start_at, meeting_id): (String, String) = connection
            .query_row(
                "SELECT start_at,meeting_id FROM events WHERE meeting_id=?1",
                [&saved.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(meeting_id, saved.id);
        assert_eq!(start_at, "2026-11-21T12:00");
    }

    #[test]
    fn deletes_several_meetings_with_their_events() {
        let mut connection = memory_db();
        let first = save(&mut connection, None, draft()).unwrap();
        let mut second_draft = draft();
        second_draft.title = "جلسه دوم".into();
        second_draft.starts_at = "2026-11-22T10:00".into();
        second_draft.ends_at = "2026-11-22T11:00".into();
        let second = save(&mut connection, None, second_draft).unwrap();
        let removed = delete_many(&mut connection, &[first.id.clone(), second.id.clone()]).unwrap();
        assert_eq!(removed, 2);
        assert!(list(&connection).unwrap().is_empty());
        let events: i64 = connection
            .query_row("SELECT COUNT(*) FROM events WHERE meeting_id IS NOT NULL", [], |row| row.get(0))
            .unwrap();
        assert_eq!(events, 0);
    }

    fn date_in(days: i64) -> String {
        (chrono::Local::now().date_naive() + Duration::days(days))
            .format("%Y-%m-%d")
            .to_string()
    }

    fn series_meetings(connection: &Connection, series_id: &str) -> Vec<Meeting> {
        let mut rows: Vec<Meeting> = list(connection)
            .unwrap()
            .into_iter()
            .filter(|meeting| meeting.series_id.as_deref() == Some(series_id))
            .collect();
        rows.sort_by(|left, right| left.starts_at.cmp(&right.starts_at));
        rows
    }

    #[test]
    fn series_until_date_caps_the_generated_horizon() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(21));
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        let meetings = series_meetings(&connection, &series.id);
        assert_eq!(meetings.len(), 4);
        assert_eq!(
            meetings.last().unwrap().starts_at[..10].to_string(),
            date_in(21)
        );
    }

    #[test]
    fn extending_the_until_date_adds_the_missing_occurrences() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(7));
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        assert_eq!(series_meetings(&connection, &series.id).len(), 2);

        let mut extended = series_draft();
        extended.until_date = Some(date_in(21));
        save_series_and_sync(&mut connection, Some(&series.id), extended).unwrap();
        let meetings = series_meetings(&connection, &series.id);
        assert_eq!(meetings.len(), 4);
        assert_eq!(
            meetings.last().unwrap().starts_at[..10].to_string(),
            date_in(21)
        );
    }

    #[test]
    fn standing_agenda_is_not_copied_into_occurrences() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(7));
        draft.agenda_items = vec!["بررسی بودجه".into(), "گزارش فروش".into()];
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        for meeting in series_meetings(&connection, &series.id) {
            assert!(meeting.items.iter().all(|item| item.kind != "agenda"));
        }
    }

    #[test]
    fn deferred_agenda_moves_to_the_next_occurrence_with_owner() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(14));
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        let meetings = series_meetings(&connection, &series.id);
        assert_eq!(meetings.len(), 3);
        let first = meetings[0].clone();
        let second = meetings[1].clone();

        let mut next = draft_of(&first);
        next.items.push(MeetingItemDraft {
            id: None,
            kind: "agenda".into(),
            title: "بررسی بودجه".into(),
            owner_contact_id: Some("c9".into()),
            due_date: None,
            task_id: None,
            status: "deferred".into(),
            progress: 0,
            closed_at: None,
            carried_from_meeting_id: None,
        });
        save(&mut connection, Some(&first.id), next).unwrap();

        let updated = series_meetings(&connection, &series.id);
        let second = updated.iter().find(|meeting| meeting.id == second.id).unwrap();
        let carried: Vec<&MeetingItem> = second
            .items
            .iter()
            .filter(|item| item.kind == "agenda")
            .collect();
        assert_eq!(carried.len(), 1);
        assert_eq!(carried[0].title, "بررسی بودجه");
        assert_eq!(carried[0].owner_contact_id.as_deref(), Some("c9"));
        assert_eq!(carried[0].carried_from_meeting_id.as_deref(), Some(first.id.as_str()));
    }

    #[test]
    fn saves_held_late_status_with_delay_reason() {
        let mut connection = memory_db();
        let mut late = draft();
        late.status = "held_late".into();
        late.reschedule_note = "جلسه با نیم‌ساعت تأخیر برگزار شد".into();
        let saved = save(&mut connection, None, late).unwrap();
        assert_eq!(saved.status, "held_late");
        assert_eq!(saved.reschedule_note, "جلسه با نیم‌ساعت تأخیر برگزار شد");
    }

    #[test]
    fn followup_with_due_date_creates_a_calendar_event() {
        let mut connection = memory_db();
        let mut meeting = draft();
        meeting.items = vec![MeetingItemDraft {
            id: None,
            kind: "followup".into(),
            title: "ارسال گزارش".into(),
            owner_contact_id: Some("c1".into()),
            due_date: Some("2026-11-25".into()),
            task_id: None,
            status: "open".into(),
            progress: 0,
            closed_at: None,
            carried_from_meeting_id: None,
        }];
        let saved = save(&mut connection, None, meeting).unwrap();
        let item_id = saved.items[0].id.clone();
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM events WHERE id=?1",
                [format!("meeting-item:{item_id}")],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);

        let mut done = draft_of(&saved);
        done.items[0].status = "done".into();
        save(&mut connection, Some(&saved.id), done).unwrap();
        let after: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM events WHERE id=?1",
                [format!("meeting-item:{item_id}")],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(after, 0);
    }

    #[test]
    fn promotes_a_decision_to_the_next_meeting_agenda() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(14));
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        let meetings = series_meetings(&connection, &series.id);
        let first = meetings[0].clone();
        let second = meetings[1].clone();

        let mut next = draft_of(&first);
        next.items.push(MeetingItemDraft {
            id: None,
            kind: "followup".into(),
            title: "تدوین دستورالعمل".into(),
            owner_contact_id: Some("c7".into()),
            due_date: None,
            task_id: None,
            status: "open".into(),
            progress: 0,
            closed_at: None,
            carried_from_meeting_id: None,
        });
        let saved = save(&mut connection, Some(&first.id), next).unwrap();
        let item_id = saved
            .items
            .iter()
            .find(|item| item.kind == "followup")
            .unwrap()
            .id
            .clone();

        let target = promote_to_next_agenda(&connection, &item_id).unwrap();
        assert_eq!(target, second.id);
        let updated = series_meetings(&connection, &series.id);
        let second = updated.iter().find(|meeting| meeting.id == second.id).unwrap();
        let promoted = second
            .items
            .iter()
            .find(|item| item.kind == "agenda" && item.title == "تدوین دستورالعمل")
            .unwrap();
        assert_eq!(promoted.owner_contact_id.as_deref(), Some("c7"));
        assert_eq!(promoted.carried_from_meeting_id.as_deref(), Some(first.id.as_str()));
        // Promoting twice must not duplicate the agenda entry.
        promote_to_next_agenda(&connection, &item_id).unwrap();
        let updated = series_meetings(&connection, &series.id);
        let second = updated.iter().find(|meeting| meeting.id == second.id).unwrap();
        assert_eq!(
            second
                .items
                .iter()
                .filter(|item| item.kind == "agenda" && item.title == "تدوین دستورالعمل")
                .count(),
            1
        );
    }

    #[test]
    fn editing_a_series_leaves_held_meetings_alone() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(14));
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        let meetings = series_meetings(&connection, &series.id);
        let first = meetings[0].clone();
        let second = meetings[1].clone();

        let mut held = draft_of(&first);
        held.status = "held".into();
        held.minutes = "صورت‌جلسهٔ ثبت‌شده".into();
        save(&mut connection, Some(&first.id), held).unwrap();

        let mut renamed = series_draft();
        renamed.until_date = Some(date_in(14));
        renamed.title = "جلسهٔ هفتگی با عنوان جدید".into();
        renamed.start_time = "09:00".into();
        renamed.end_time = "10:00".into();
        save_series_and_sync(&mut connection, Some(&series.id), renamed).unwrap();

        let updated = series_meetings(&connection, &series.id);
        let kept = updated.iter().find(|meeting| meeting.id == first.id).unwrap();
        assert_eq!(kept.title, "جلسهٔ هفتگی تست");
        assert_eq!(kept.starts_at, first.starts_at);
        assert_eq!(kept.minutes, "صورت‌جلسهٔ ثبت‌شده");
        let synced = updated.iter().find(|meeting| meeting.id == second.id).unwrap();
        assert_eq!(synced.title, "جلسهٔ هفتگی با عنوان جدید");
        assert!(synced.starts_at.ends_with("T09:00"));
    }

    #[test]
    fn adding_a_member_to_the_series_reaches_existing_occurrences() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(14));
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        assert!(series_meetings(&connection, &series.id)
            .iter()
            .all(|meeting| meeting.attendees.len() == 1));

        let mut updated = series_draft();
        updated.until_date = Some(date_in(14));
        updated.attendees.push(MeetingSeriesAttendee {
            contact_id: "c2".into(),
            required: false,
        });
        save_series_and_sync(&mut connection, Some(&series.id), updated).unwrap();

        for meeting in series_meetings(&connection, &series.id) {
            assert_eq!(meeting.attendees.len(), 2, "{}", meeting.starts_at);
            assert!(meeting
                .attendees
                .iter()
                .any(|attendee| attendee.contact_id == "c2" && !attendee.required));
        }
    }

    #[test]
    fn dropping_a_member_keeps_recorded_attendance() {
        let mut connection = memory_db();
        let mut draft = series_draft();
        draft.until_date = Some(date_in(14));
        draft.attendees.push(MeetingSeriesAttendee {
            contact_id: "c2".into(),
            required: true,
        });
        let series = save_series(&mut connection, None, draft).unwrap();
        generate(&mut connection, Some(&series.id), 8).unwrap();
        let meetings = series_meetings(&connection, &series.id);
        let first = meetings[0].clone();

        // The first occurrence was already worked on: attendance recorded.
        let mut held = draft_of(&first);
        held.status = "held".into();
        held.attendees
            .iter_mut()
            .find(|attendee| attendee.contact_id == "c2")
            .unwrap()
            .attendance = "present".into();
        save(&mut connection, Some(&first.id), held).unwrap();

        let mut updated = series_draft();
        updated.until_date = Some(date_in(14));
        save_series_and_sync(&mut connection, Some(&series.id), updated).unwrap();

        let after = series_meetings(&connection, &series.id);
        let kept = after.iter().find(|meeting| meeting.id == first.id).unwrap();
        assert!(kept
            .attendees
            .iter()
            .any(|attendee| attendee.contact_id == "c2" && attendee.attendance == "present"));
        let future = after.iter().find(|meeting| meeting.id != first.id).unwrap();
        assert!(future.attendees.iter().all(|attendee| attendee.contact_id != "c2"));
    }

    #[test]
    fn startup_repair_backfills_attendees_on_stale_occurrences() {
        let mut connection = memory_db();
        let series = save_series(&mut connection, None, series_draft()).unwrap();
        generate(&mut connection, Some(&series.id), 4).unwrap();
        // An older build left the generated dates without the series members.
        connection.execute("DELETE FROM meeting_attendees", []).unwrap();
        repair_series_attendees(&connection).unwrap();
        let meetings = series_meetings(&connection, &series.id);
        assert!(!meetings.is_empty());
        assert!(meetings.iter().all(|meeting| meeting.attendees.len() == 1));
    }
}
