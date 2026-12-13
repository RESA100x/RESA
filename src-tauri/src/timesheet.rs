//! Recorded work time.
//!
//! One row per stretch of work: `started_at`, `ended_at` (null while running),
//! the task it was done for and the project that task belonged to *at the time*
//! it started. Copying the project onto the row is deliberate — moving a task to
//! another project later must not rewrite last month's report.
//!
//! Only one timer runs at a time. Starting a second one closes the first, so a
//! forgotten timer can never swallow the next stretch of work.

use crate::db::AppDb;
use crate::error::CommandError;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

/// A timer left running overnight is almost always a forgotten one. Closing it
/// at the cap keeps a report honest instead of counting 14 hours of sleep.
pub const MAX_RUNNING_SECONDS: i64 = 12 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeEntry {
    pub id: String,
    pub task_id: Option<String>,
    pub project_id: Option<String>,
    /// RFC 3339, UTC.
    pub started_at: String,
    /// `None` while the timer is running.
    pub ended_at: Option<String>,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeEntryView {
    #[serde(flatten)]
    pub entry: TimeEntry,
    pub task_title: Option<String>,
    pub project_name: Option<String>,
    /// Whole seconds; for a running entry this is measured against `now`.
    pub seconds: i64,
    pub running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTime {
    pub project_id: Option<String>,
    pub project_name: String,
    pub seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTime {
    pub date: String,
    pub seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSummary {
    pub total_seconds: i64,
    pub entry_count: i64,
    pub by_project: Vec<ProjectTime>,
    pub by_day: Vec<DayTime>,
    pub running: Option<TimeEntryView>,
}

const COLUMNS: &str = "id,task_id,project_id,started_at,ended_at,note,created_at";

fn read_entry(row: &Row<'_>) -> rusqlite::Result<TimeEntry> {
    Ok(TimeEntry {
        id: row.get(0)?,
        task_id: row.get(1)?,
        project_id: row.get(2)?,
        started_at: row.get(3)?,
        ended_at: row.get(4)?,
        note: row.get(5)?,
        created_at: row.get(6)?,
    })
}

fn timestamp(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn parse(instant: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(instant)
        .ok()
        .map(|value| value.with_timezone(&Utc))
}

/// Seconds a row covers, measured against `now` while it is still running.
pub fn seconds_of(entry: &TimeEntry, now: DateTime<Utc>) -> i64 {
    let Some(start) = parse(&entry.started_at) else {
        return 0;
    };
    let end = entry
        .ended_at
        .as_deref()
        .and_then(parse)
        .unwrap_or(now);
    (end - start).num_seconds().max(0)
}

pub fn running(connection: &Connection) -> Result<Option<TimeEntry>, CommandError> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM time_entries WHERE ended_at IS NULL ORDER BY started_at DESC LIMIT 1"),
            [],
            read_entry,
        )
        .optional()
        .map_err(CommandError::database)
}

fn close(connection: &Connection, id: &str, ended_at: DateTime<Utc>) -> Result<(), CommandError> {
    connection
        .execute(
            "UPDATE time_entries SET ended_at = ?2 WHERE id = ?1 AND ended_at IS NULL",
            params![id, timestamp(ended_at)],
        )
        .map_err(CommandError::database)?;
    Ok(())
}

/// Closes a timer that has been running longer than the cap, at the cap. Called
/// before any read or write so a forgotten timer cannot distort a report.
fn clamp_stale(connection: &Connection, now: DateTime<Utc>) -> Result<(), CommandError> {
    let Some(entry) = running(connection)? else {
        return Ok(());
    };
    let Some(start) = parse(&entry.started_at) else {
        return Ok(());
    };
    if (now - start).num_seconds() > MAX_RUNNING_SECONDS {
        close(connection, &entry.id, start + Duration::seconds(MAX_RUNNING_SECONDS))?;
    }
    Ok(())
}

pub fn start(
    connection: &Connection,
    task_id: Option<&str>,
    note: &str,
    now: DateTime<Utc>,
) -> Result<TimeEntry, CommandError> {
    clamp_stale(connection, now)?;
    let project_id = match task_id {
        Some(task_id) => {
            let found: Option<Option<String>> = connection
                .query_row(
                    "SELECT project_id FROM tasks WHERE id = ?1 AND archived_at IS NULL",
                    [task_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(CommandError::database)?;
            match found {
                Some(project_id) => project_id,
                None => return Err(CommandError::not_found("این وظیفه دیگر وجود ندارد.")),
            }
        }
        None => None,
    };
    // One timer at a time: whatever was running is closed at the moment the new
    // one starts, so the two never overlap.
    if let Some(previous) = running(connection)? {
        close(connection, &previous.id, now)?;
    }
    let entry = TimeEntry {
        id: Uuid::new_v4().simple().to_string(),
        task_id: task_id.map(str::to_owned),
        project_id,
        started_at: timestamp(now),
        ended_at: None,
        note: note.trim().chars().take(500).collect(),
        created_at: timestamp(now),
    };
    connection
        .execute(
            &format!("INSERT INTO time_entries({COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7)"),
            params![
                entry.id,
                entry.task_id,
                entry.project_id,
                entry.started_at,
                entry.ended_at,
                entry.note,
                entry.created_at
            ],
        )
        .map_err(CommandError::database)?;
    Ok(entry)
}

pub fn stop(connection: &Connection, now: DateTime<Utc>) -> Result<Option<TimeEntry>, CommandError> {
    let Some(entry) = running(connection)? else {
        return Ok(None);
    };
    // A timer left running for longer than the cap is closed at the cap, and
    // the caller still gets the row back: stopping a forgotten timer should
    // record the capped stretch, not silently report "nothing was running".
    let end = match parse(&entry.started_at) {
        Some(start) if (now - start).num_seconds() > MAX_RUNNING_SECONDS => {
            start + Duration::seconds(MAX_RUNNING_SECONDS)
        }
        _ => now,
    };
    close(connection, &entry.id, end)?;
    Ok(Some(TimeEntry {
        ended_at: Some(timestamp(end)),
        ..entry
    }))
}

/// Entries that started inside `[from, to)`.
pub fn list(
    connection: &Connection,
    from: &str,
    to: &str,
    now: DateTime<Utc>,
) -> Result<Vec<TimeEntryView>, CommandError> {
    clamp_stale(connection, now)?;
    let mut statement = connection
        .prepare(&format!(
            "SELECT t.id,t.task_id,t.project_id,t.started_at,t.ended_at,t.note,t.created_at,
                    tasks.title, projects.name
             FROM time_entries t
             LEFT JOIN tasks ON tasks.id = t.task_id
             LEFT JOIN projects ON projects.id = t.project_id
             WHERE t.started_at >= ?1 AND t.started_at < ?2
             ORDER BY t.started_at DESC"
        ))
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map(params![from, to], |row| {
            let entry = TimeEntry {
                id: row.get(0)?,
                task_id: row.get(1)?,
                project_id: row.get(2)?,
                started_at: row.get(3)?,
                ended_at: row.get(4)?,
                note: row.get(5)?,
                created_at: row.get(6)?,
            };
            Ok(TimeEntryView {
                seconds: seconds_of(&entry, now),
                running: entry.ended_at.is_none(),
                entry,
                task_title: row.get(7)?,
                project_name: row.get(8)?,
            })
        })
        .map_err(CommandError::database)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)
}

/// Totals for the same window, grouped by project and by local day.
///
/// The day bucket is the date part of `started_at` as stored (UTC). Reports are
/// read in the user's own timezone by the caller, which passes a window that
/// already matches its local day boundaries.
pub fn summary(
    connection: &Connection,
    from: &str,
    to: &str,
    now: DateTime<Utc>,
) -> Result<TimeSummary, CommandError> {
    let entries = list(connection, from, to, now)?;
    let mut total = 0;
    let mut by_project: Vec<ProjectTime> = Vec::new();
    let mut by_day: Vec<DayTime> = Vec::new();
    for view in &entries {
        total += view.seconds;
        let name = view
            .project_name
            .clone()
            .unwrap_or_else(|| "بدون پروژه".to_owned());
        match by_project
            .iter_mut()
            .find(|row| row.project_id == view.entry.project_id)
        {
            Some(row) => row.seconds += view.seconds,
            None => by_project.push(ProjectTime {
                project_id: view.entry.project_id.clone(),
                project_name: name,
                seconds: view.seconds,
            }),
        }
        let date = view.entry.started_at.chars().take(10).collect::<String>();
        match by_day.iter_mut().find(|row| row.date == date) {
            Some(row) => row.seconds += view.seconds,
            None => by_day.push(DayTime {
                date,
                seconds: view.seconds,
            }),
        }
    }
    by_project.sort_by(|left, right| right.seconds.cmp(&left.seconds));
    by_day.sort_by(|left, right| left.date.cmp(&right.date));
    Ok(TimeSummary {
        total_seconds: total,
        entry_count: entries.len() as i64,
        by_project,
        by_day,
        running: entries.into_iter().find(|view| view.running),
    })
}

pub fn delete(connection: &Connection, id: &str) -> Result<(), CommandError> {
    connection
        .execute("DELETE FROM time_entries WHERE id = ?1", [id])
        .map_err(CommandError::database)?;
    Ok(())
}

#[tauri::command]
pub fn start_time_entry(
    db: State<'_, AppDb>,
    task_id: Option<String>,
    note: Option<String>,
) -> Result<TimeEntry, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    start(
        &connection,
        task_id.as_deref(),
        note.as_deref().unwrap_or(""),
        Utc::now(),
    )
}

#[tauri::command]
pub fn stop_time_entry(db: State<'_, AppDb>) -> Result<Option<TimeEntry>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    stop(&connection, Utc::now())
}

#[tauri::command]
pub fn get_running_time_entry(db: State<'_, AppDb>) -> Result<Option<TimeEntryView>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let now = Utc::now();
    clamp_stale(&connection, now)?;
    let Some(entry) = running(&connection)? else {
        return Ok(None);
    };
    let task_title = entry
        .task_id
        .as_deref()
        .map(|id| {
            connection
                .query_row("SELECT title FROM tasks WHERE id = ?1", [id], |row| {
                    row.get::<_, String>(0)
                })
                .optional()
        })
        .transpose()
        .map_err(CommandError::database)?
        .flatten();
    let project_name = entry
        .project_id
        .as_deref()
        .map(|id| {
            connection
                .query_row("SELECT name FROM projects WHERE id = ?1", [id], |row| {
                    row.get::<_, String>(0)
                })
                .optional()
        })
        .transpose()
        .map_err(CommandError::database)?
        .flatten();
    Ok(Some(TimeEntryView {
        seconds: seconds_of(&entry, now),
        running: true,
        entry,
        task_title,
        project_name,
    }))
}

#[tauri::command]
pub fn list_time_entries(
    db: State<'_, AppDb>,
    from: String,
    to: String,
) -> Result<Vec<TimeEntryView>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    list(&connection, &from, &to, Utc::now())
}

#[tauri::command]
pub fn get_time_summary(
    db: State<'_, AppDb>,
    from: String,
    to: String,
) -> Result<TimeSummary, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    summary(&connection, &from, &to, Utc::now())
}

#[tauri::command]
pub fn delete_time_entry(db: State<'_, AppDb>, id: String) -> Result<(), CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    delete(&connection, &id)
}

#[cfg(test)]
mod tests {
    use super::{delete, list, running, seconds_of, start, stop, summary, MAX_RUNNING_SECONDS};
    use crate::db::migrate;
    use chrono::{Duration, TimeZone, Utc};
    use rusqlite::Connection;

    fn database() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO projects(id,name,description,color,status,created_at,updated_at)
                 VALUES ('p1','طرح الف','','#123456','active','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');
                 INSERT INTO tasks(id,title,description,priority,due_date,completed,lane_id,board_position,created_at,updated_at,status,project_id,archived_at)
                 VALUES ('t1','کار','','important_urgent',NULL,0,NULL,0,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','open','p1',NULL);",
            )
            .unwrap();
        connection
    }

    fn at(hour: u32) -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 3, hour, 0, 0).unwrap()
    }

    #[test]
    fn a_timer_records_the_task_and_its_project() {
        let connection = database();
        let entry = start(&connection, Some("t1"), "", at(9)).unwrap();
        assert_eq!(entry.task_id.as_deref(), Some("t1"));
        assert_eq!(entry.project_id.as_deref(), Some("p1"));
        assert!(entry.ended_at.is_none());

        let stopped = stop(&connection, at(11)).unwrap().unwrap();
        assert_eq!(seconds_of(&stopped, at(12)), 2 * 60 * 60);
        assert!(running(&connection).unwrap().is_none());
    }

    #[test]
    fn starting_a_second_timer_closes_the_first() {
        let connection = database();
        start(&connection, Some("t1"), "", at(9)).unwrap();
        start(&connection, None, "", at(10)).unwrap();
        let rows = list(
            &connection,
            "2026-12-03T00:00:00Z",
            "2026-12-04T00:00:00Z",
            at(10),
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows.iter().filter(|row| row.running).count(), 1);
        let closed = rows.iter().find(|row| !row.running).unwrap();
        assert_eq!(closed.seconds, 60 * 60);
    }

    #[test]
    fn a_forgotten_timer_is_capped() {
        let connection = database();
        start(&connection, Some("t1"), "", at(0)).unwrap();
        let later = at(0) + Duration::days(2);
        let stopped = stop(&connection, later).unwrap().unwrap();
        assert_eq!(seconds_of(&stopped, later), MAX_RUNNING_SECONDS);
    }

    #[test]
    fn the_summary_groups_by_project_and_day() {
        let connection = database();
        start(&connection, Some("t1"), "", at(9)).unwrap();
        stop(&connection, at(10)).unwrap();
        start(&connection, None, "", at(11)).unwrap();
        stop(&connection, at(12)).unwrap();

        let report = summary(
            &connection,
            "2026-12-03T00:00:00Z",
            "2026-12-04T00:00:00Z",
            at(12),
        )
        .unwrap();
        assert_eq!(report.total_seconds, 2 * 60 * 60);
        assert_eq!(report.entry_count, 2);
        assert_eq!(report.by_project.len(), 2);
        assert_eq!(report.by_day.len(), 1);
        assert_eq!(report.by_day[0].date, "2026-12-03");
    }

    #[test]
    fn deleting_an_entry_removes_it_from_the_report() {
        let connection = database();
        let entry = start(&connection, Some("t1"), "", at(9)).unwrap();
        stop(&connection, at(10)).unwrap();
        delete(&connection, &entry.id).unwrap();
        assert!(list(
            &connection,
            "2026-12-03T00:00:00Z",
            "2026-12-04T00:00:00Z",
            at(10)
        )
        .unwrap()
        .is_empty());
    }
}
