//! Lessons learned: the small, durable notes a person keeps so a mistake, a
//! project or a piece of advice is not repeated.
//!
//! A lesson is deliberately flat: one row carries the takeaway, the story, the
//! source (project, mistake, meeting, reading…), who wrote it and when it should
//! be reviewed. Review dates are surfaced on the calendar as read-only chips,
//! the same way book and contact dates are, so a lesson comes back at the right
//! moment instead of sitting forgotten in a list.

use crate::db::AppDb;
use crate::error::CommandError;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

pub const LESSON_CATEGORIES: &[&str] = &[
    "project",
    "mistake",
    "advice",
    "process",
    "technical",
    "financial",
    "other",
];
pub const LESSON_SOURCES: &[&str] = &[
    "project",
    "mistake",
    "advice",
    "meeting",
    "reading",
    "training",
    "other",
];
pub const LESSON_SEVERITIES: &[&str] = &["low", "medium", "high"];
pub const LESSON_VISIBILITIES: &[&str] = &["private", "team"];
pub const LESSON_STATUSES: &[&str] = &["open", "applied", "archived"];

/// Custom categories and sources live in their own table so a person can grow
/// the vocabulary without touching the built-in slugs.
pub const LESSON_TAXONOMY_KINDS: &[&str] = &["category", "source"];

pub const MAX_LESSONS: i64 = 20_000;
const TITLE_MAX_CHARS: usize = 200;
const SUMMARY_MAX_CHARS: usize = 500;
const BODY_MAX_CHARS: usize = 20_000;
const FIELD_MAX_CHARS: usize = 160;
const SOURCE_REF_MAX_CHARS: usize = 500;
const TAG_MAX_CHARS: usize = 40;
const MAX_TAGS: usize = 20;
const ACTION_MAX_CHARS: usize = 300;
const MAX_ACTIONS: usize = 50;
const TAXONOMY_NAME_MAX_CHARS: usize = 60;
const TAXONOMY_DEFAULT_COLOR: &str = "#94A3B8";

const LESSON_COLUMNS: &str = "id,title,summary,body,category,source_type,project_id,tags,severity,visibility,author,occurred_at,review_at,source_ref,is_pinned,created_at,updated_at,status,recurrence_count,last_occurred_at,actions,contact_id";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct LessonAction {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub body: String,
    pub category: String,
    pub source_type: String,
    pub project_id: Option<String>,
    pub tags: Vec<String>,
    pub severity: String,
    pub visibility: String,
    pub author: String,
    pub occurred_at: Option<String>,
    pub review_at: Option<String>,
    pub source_ref: String,
    pub is_pinned: bool,
    pub status: String,
    pub recurrence_count: i64,
    pub last_occurred_at: Option<String>,
    pub actions: Vec<LessonAction>,
    pub contact_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct LessonDraft {
    pub title: String,
    pub summary: String,
    pub body: String,
    pub category: String,
    pub source_type: String,
    pub project_id: Option<String>,
    pub tags: Vec<String>,
    pub severity: String,
    pub visibility: String,
    pub author: String,
    pub occurred_at: Option<String>,
    pub review_at: Option<String>,
    pub source_ref: String,
    pub is_pinned: bool,
    pub status: String,
    pub actions: Vec<LessonAction>,
    pub contact_id: Option<String>,
}

/// One user-defined category or source. Built-in slugs never appear here; they
/// are translated in the UI, while these rows carry their own name and colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct LessonTaxonomy {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub color: String,
    pub position: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct LessonTaxonomyDraft {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
}

fn read_taxonomy(row: &Row<'_>) -> rusqlite::Result<LessonTaxonomy> {
    Ok(LessonTaxonomy {
        id: row.get(0)?,
        kind: row.get(1)?,
        name: row.get(2)?,
        color: row.get(3)?,
        position: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn read_lesson(row: &Row<'_>) -> rusqlite::Result<Lesson> {
    let tags: String = row.get(7)?;
    let actions: String = row.get(20)?;
    Ok(Lesson {
        id: row.get(0)?,
        title: row.get(1)?,
        summary: row.get(2)?,
        body: row.get(3)?,
        category: row.get(4)?,
        source_type: row.get(5)?,
        project_id: row.get(6)?,
        tags: serde_json::from_str(&tags).unwrap_or_default(),
        severity: row.get(8)?,
        visibility: row.get(9)?,
        author: row.get(10)?,
        occurred_at: row.get(11)?,
        review_at: row.get(12)?,
        source_ref: row.get(13)?,
        is_pinned: row.get::<_, i64>(14)? != 0,
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
        status: row.get(17)?,
        recurrence_count: row.get(18)?,
        last_occurred_at: row.get(19)?,
        actions: serde_json::from_str(&actions).unwrap_or_default(),
        contact_id: row.get(21)?,
    })
}

fn now_utc() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn clean(value: &str, max: usize, field: &str) -> Result<String, CommandError> {
    let text = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > max {
        return Err(CommandError::validation(field, "Text is too long."));
    }
    Ok(text)
}

fn clean_multiline(value: &str, max: usize, field: &str) -> Result<String, CommandError> {
    let text = value.trim();
    if text.chars().count() > max {
        return Err(CommandError::validation(field, "Text is too long."));
    }
    Ok(text.to_owned())
}

fn clean_date(value: Option<&String>, field: &str) -> Result<Option<String>, CommandError> {
    let Some(raw) = value else { return Ok(None) };
    let text = raw.trim();
    if text.is_empty() {
        return Ok(None);
    }
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map_err(|_| CommandError::validation(field, "Invalid date."))?;
    Ok(Some(text.to_owned()))
}

fn clean_tags(values: &[String]) -> Result<Vec<String>, CommandError> {
    let mut out: Vec<String> = Vec::new();
    for value in values {
        let tag = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if tag.is_empty() {
            continue;
        }
        if tag.chars().count() > TAG_MAX_CHARS {
            return Err(CommandError::validation("tags", "Tag is too long."));
        }
        if !out.iter().any(|existing| existing.eq_ignore_ascii_case(&tag)) {
            out.push(tag);
        }
    }
    if out.len() > MAX_TAGS {
        return Err(CommandError::validation("tags", "Too many tags."));
    }
    Ok(out)
}

/// Actions are the concrete "do this next time" checklist. Blank rows are
/// dropped, ids are kept stable so a toggle never reorders the list.
fn clean_actions(values: &[LessonAction]) -> Result<Vec<LessonAction>, CommandError> {
    let mut out: Vec<LessonAction> = Vec::new();
    for action in values {
        let text = action.text.trim();
        if text.is_empty() {
            continue;
        }
        if text.chars().count() > ACTION_MAX_CHARS {
            return Err(CommandError::validation("actions", "An action is too long."));
        }
        let id = action.id.trim();
        let id = if id.is_empty() || id.chars().count() > 64 {
            Uuid::new_v4().to_string()
        } else {
            id.to_owned()
        };
        out.push(LessonAction {
            id,
            text: text.to_owned(),
            done: action.done,
        });
    }
    if out.len() > MAX_ACTIONS {
        return Err(CommandError::validation("actions", "Too many actions."));
    }
    Ok(out)
}

/// A category or source is either one of the built-in slugs or the id of a row
/// in `lesson_taxonomy`; both are short, opaque, ASCII-safe tokens.
fn is_taxonomy_value(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= 64
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
}

fn normalize(draft: &LessonDraft) -> Result<LessonDraft, CommandError> {
    let title = clean(&draft.title, TITLE_MAX_CHARS, "title")?;
    if title.is_empty() {
        return Err(CommandError::validation("title", "Title is required."));
    }
    let category = draft.category.trim();
    if !is_taxonomy_value(category) {
        return Err(CommandError::validation("category", "Unknown category."));
    }
    let source_type = draft.source_type.trim();
    if !is_taxonomy_value(source_type) {
        return Err(CommandError::validation("sourceType", "Unknown source."));
    }
    let severity = draft.severity.trim();
    if !LESSON_SEVERITIES.contains(&severity) {
        return Err(CommandError::validation("severity", "Unknown severity."));
    }
    let visibility = draft.visibility.trim();
    if !LESSON_VISIBILITIES.contains(&visibility) {
        return Err(CommandError::validation("visibility", "Unknown visibility."));
    }
    let status = draft.status.trim();
    if !LESSON_STATUSES.contains(&status) {
        return Err(CommandError::validation("status", "Unknown status."));
    }
    let project_id = draft
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_owned());
    if let Some(id) = project_id.as_deref() {
        if id.chars().count() > 64 {
            return Err(CommandError::validation("projectId", "Invalid project."));
        }
    }
    let contact_id = draft
        .contact_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_owned());
    if let Some(id) = contact_id.as_deref() {
        if id.chars().count() > 64 {
            return Err(CommandError::validation("contactId", "Invalid contact."));
        }
    }
    Ok(LessonDraft {
        title,
        summary: clean_multiline(&draft.summary, SUMMARY_MAX_CHARS, "summary")?,
        body: clean_multiline(&draft.body, BODY_MAX_CHARS, "body")?,
        category: category.to_owned(),
        source_type: source_type.to_owned(),
        project_id,
        tags: clean_tags(&draft.tags)?,
        severity: severity.to_owned(),
        visibility: visibility.to_owned(),
        author: clean(&draft.author, FIELD_MAX_CHARS, "author")?,
        occurred_at: clean_date(draft.occurred_at.as_ref(), "occurredAt")?,
        review_at: clean_date(draft.review_at.as_ref(), "reviewAt")?,
        source_ref: clean_multiline(&draft.source_ref, SOURCE_REF_MAX_CHARS, "sourceRef")?,
        is_pinned: draft.is_pinned,
        status: status.to_owned(),
        actions: clean_actions(&draft.actions)?,
        contact_id,
    })
}

fn insert(connection: &Connection, lesson: &Lesson) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO lessons (id,title,summary,body,category,source_type,project_id,tags,severity,visibility,author,occurred_at,review_at,source_ref,is_pinned,created_at,updated_at,status,recurrence_count,last_occurred_at,actions,contact_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)",
        params![
            lesson.id,
            lesson.title,
            lesson.summary,
            lesson.body,
            lesson.category,
            lesson.source_type,
            lesson.project_id,
            serde_json::to_string(&lesson.tags).unwrap_or_else(|_| "[]".to_owned()),
            lesson.severity,
            lesson.visibility,
            lesson.author,
            lesson.occurred_at,
            lesson.review_at,
            lesson.source_ref,
            i64::from(lesson.is_pinned),
            lesson.created_at,
            lesson.updated_at,
            lesson.status,
            lesson.recurrence_count,
            lesson.last_occurred_at,
            serde_json::to_string(&lesson.actions).unwrap_or_else(|_| "[]".to_owned()),
            lesson.contact_id,
        ],
    )?;
    Ok(())
}

fn write(connection: &Connection, lesson: &Lesson) -> rusqlite::Result<()> {
    connection.execute(
        "UPDATE lessons SET title=?2,summary=?3,body=?4,category=?5,source_type=?6,project_id=?7,tags=?8,severity=?9,visibility=?10,author=?11,occurred_at=?12,review_at=?13,source_ref=?14,is_pinned=?15,updated_at=?16,status=?17,actions=?18,contact_id=?19
         WHERE id=?1",
        params![
            lesson.id,
            lesson.title,
            lesson.summary,
            lesson.body,
            lesson.category,
            lesson.source_type,
            lesson.project_id,
            serde_json::to_string(&lesson.tags).unwrap_or_else(|_| "[]".to_owned()),
            lesson.severity,
            lesson.visibility,
            lesson.author,
            lesson.occurred_at,
            lesson.review_at,
            lesson.source_ref,
            i64::from(lesson.is_pinned),
            lesson.updated_at,
            lesson.status,
            serde_json::to_string(&lesson.actions).unwrap_or_else(|_| "[]".to_owned()),
            lesson.contact_id,
        ],
    )?;
    Ok(())
}

fn find(db: &AppDb, id: &str) -> Result<Lesson, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    connection
        .query_row(
            &format!("SELECT {LESSON_COLUMNS} FROM lessons WHERE id=?1"),
            params![id],
            read_lesson,
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => CommandError::not_found("Lesson not found."),
            other => CommandError::database(other),
        })
}

#[tauri::command]
pub fn list_lessons(db: State<'_, AppDb>) -> Result<Vec<Lesson>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let mut statement = connection
        .prepare(&format!(
            "SELECT {LESSON_COLUMNS} FROM lessons ORDER BY is_pinned DESC, updated_at DESC, id"
        ))
        .map_err(CommandError::database)?;
    let rows = statement.query_map([], read_lesson).map_err(CommandError::database)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)
}

#[tauri::command]
pub fn create_lesson(db: State<'_, AppDb>, draft: LessonDraft) -> Result<Lesson, CommandError> {
    let normalized = normalize(&draft)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    let count: i64 = connection
        .query_row("SELECT COUNT(*) FROM lessons", [], |row| row.get(0))
        .map_err(CommandError::database)?;
    if count >= MAX_LESSONS {
        return Err(CommandError::validation("title", "The lesson list is full."));
    }
    let now = now_utc();
    let lesson = Lesson {
        id: Uuid::new_v4().to_string(),
        title: normalized.title,
        summary: normalized.summary,
        body: normalized.body,
        category: normalized.category,
        source_type: normalized.source_type,
        project_id: normalized.project_id,
        tags: normalized.tags,
        severity: normalized.severity,
        visibility: normalized.visibility,
        author: normalized.author,
        occurred_at: normalized.occurred_at,
        review_at: normalized.review_at,
        source_ref: normalized.source_ref,
        is_pinned: normalized.is_pinned,
        status: normalized.status,
        recurrence_count: 0,
        last_occurred_at: None,
        actions: normalized.actions,
        contact_id: normalized.contact_id,
        created_at: now.clone(),
        updated_at: now,
    };
    insert(&connection, &lesson).map_err(CommandError::database)?;
    Ok(lesson)
}

#[tauri::command]
pub fn update_lesson(
    db: State<'_, AppDb>,
    id: String,
    draft: LessonDraft,
) -> Result<Lesson, CommandError> {
    let normalized = normalize(&draft)?;
    let existing = find(&db, &id)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    let lesson = Lesson {
        id: existing.id,
        title: normalized.title,
        summary: normalized.summary,
        body: normalized.body,
        category: normalized.category,
        source_type: normalized.source_type,
        project_id: normalized.project_id,
        tags: normalized.tags,
        severity: normalized.severity,
        visibility: normalized.visibility,
        author: normalized.author,
        occurred_at: normalized.occurred_at,
        review_at: normalized.review_at,
        source_ref: normalized.source_ref,
        is_pinned: normalized.is_pinned,
        status: normalized.status,
        recurrence_count: existing.recurrence_count,
        last_occurred_at: existing.last_occurred_at,
        actions: normalized.actions,
        contact_id: normalized.contact_id,
        created_at: existing.created_at,
        updated_at: now_utc(),
    };
    write(&connection, &lesson).map_err(CommandError::database)?;
    Ok(lesson)
}

#[tauri::command]
pub fn delete_lesson(db: State<'_, AppDb>, id: String) -> Result<(), CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let removed = connection
        .execute("DELETE FROM lessons WHERE id=?1", params![id])
        .map_err(CommandError::database)?;
    if removed == 0 {
        return Err(CommandError::not_found("Lesson not found."));
    }
    Ok(())
}

/// "It happened again": bump the counter and stamp the date, so a repeating
/// mistake becomes visible instead of being buried in the story text.
#[tauri::command]
pub fn log_lesson_recurrence(db: State<'_, AppDb>, id: String) -> Result<Lesson, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let changed = connection
        .execute(
            "UPDATE lessons SET recurrence_count=recurrence_count+1, last_occurred_at=?2, updated_at=?3 WHERE id=?1",
            params![id, today(), now_utc()],
        )
        .map_err(CommandError::database)?;
    if changed == 0 {
        return Err(CommandError::not_found("Lesson not found."));
    }
    connection
        .query_row(
            &format!("SELECT {LESSON_COLUMNS} FROM lessons WHERE id=?1"),
            params![id],
            read_lesson,
        )
        .map_err(CommandError::database)
}

const TAXONOMY_COLUMNS: &str = "id,kind,name,color,position,created_at,updated_at";

fn clean_taxonomy_color(value: Option<&String>) -> String {
    let Some(raw) = value else {
        return TAXONOMY_DEFAULT_COLOR.to_owned();
    };
    let text = raw.trim();
    let valid = text.len() == 7
        && text.starts_with('#')
        && text[1..].chars().all(|character| character.is_ascii_hexdigit());
    if valid {
        text.to_uppercase()
    } else {
        TAXONOMY_DEFAULT_COLOR.to_owned()
    }
}

fn normalize_taxonomy(
    draft: &LessonTaxonomyDraft,
) -> Result<(String, String, String), CommandError> {
    let kind = draft.kind.trim();
    if !LESSON_TAXONOMY_KINDS.contains(&kind) {
        return Err(CommandError::validation("kind", "Unknown taxonomy kind."));
    }
    let name = clean(&draft.name, TAXONOMY_NAME_MAX_CHARS, "name")?;
    if name.is_empty() {
        return Err(CommandError::validation("name", "Name is required."));
    }
    Ok((
        kind.to_owned(),
        name,
        clean_taxonomy_color(draft.color.as_ref()),
    ))
}

fn taxonomy_name_taken(
    connection: &Connection,
    kind: &str,
    name: &str,
    except: Option<&str>,
) -> rusqlite::Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM lesson_taxonomy
          WHERE kind=?1 AND name=?2 COLLATE NOCASE AND id<>?3",
        params![kind, name, except.unwrap_or("")],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

#[tauri::command]
pub fn list_lesson_taxonomy(db: State<'_, AppDb>) -> Result<Vec<LessonTaxonomy>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let mut statement = connection
        .prepare(&format!(
            "SELECT {TAXONOMY_COLUMNS} FROM lesson_taxonomy ORDER BY kind, position, name"
        ))
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map([], read_taxonomy)
        .map_err(CommandError::database)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)
}

#[tauri::command]
pub fn create_lesson_taxonomy(
    db: State<'_, AppDb>,
    draft: LessonTaxonomyDraft,
) -> Result<LessonTaxonomy, CommandError> {
    let (kind, name, color) = normalize_taxonomy(&draft)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    if taxonomy_name_taken(&connection, &kind, &name, None).map_err(CommandError::database)? {
        return Err(CommandError::validation("name", "This name already exists."));
    }
    let position: i64 = connection
        .query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM lesson_taxonomy WHERE kind=?1",
            params![kind],
            |row| row.get(0),
        )
        .map_err(CommandError::database)?;
    let now = now_utc();
    let row = LessonTaxonomy {
        id: Uuid::new_v4().to_string(),
        kind,
        name,
        color,
        position,
        created_at: now.clone(),
        updated_at: now,
    };
    connection
        .execute(
            "INSERT INTO lesson_taxonomy (id,kind,name,color,position,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                row.id,
                row.kind,
                row.name,
                row.color,
                row.position,
                row.created_at,
                row.updated_at
            ],
        )
        .map_err(CommandError::database)?;
    Ok(row)
}

#[tauri::command]
pub fn update_lesson_taxonomy(
    db: State<'_, AppDb>,
    id: String,
    draft: LessonTaxonomyDraft,
) -> Result<LessonTaxonomy, CommandError> {
    let (kind, name, color) = normalize_taxonomy(&draft)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    let existing = connection
        .query_row(
            &format!("SELECT {TAXONOMY_COLUMNS} FROM lesson_taxonomy WHERE id=?1"),
            params![id],
            read_taxonomy,
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => {
                CommandError::not_found("Taxonomy entry not found.")
            }
            other => CommandError::database(other),
        })?;
    if taxonomy_name_taken(&connection, &kind, &name, Some(&id))
        .map_err(CommandError::database)?
    {
        return Err(CommandError::validation("name", "This name already exists."));
    }
    let row = LessonTaxonomy {
        id: existing.id,
        kind,
        name,
        color,
        position: existing.position,
        created_at: existing.created_at,
        updated_at: now_utc(),
    };
    connection
        .execute(
            "UPDATE lesson_taxonomy SET kind=?2,name=?3,color=?4,updated_at=?5 WHERE id=?1",
            params![row.id, row.kind, row.name, row.color, row.updated_at],
        )
        .map_err(CommandError::database)?;
    Ok(row)
}

/// Removing a category leaves the lessons that used it untouched; they keep the
/// id and the UI falls back to a neutral "deleted" label.
#[tauri::command]
pub fn delete_lesson_taxonomy(db: State<'_, AppDb>, id: String) -> Result<(), CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let removed = connection
        .execute("DELETE FROM lesson_taxonomy WHERE id=?1", params![id])
        .map_err(CommandError::database)?;
    if removed == 0 {
        return Err(CommandError::not_found("Taxonomy entry not found."));
    }
    Ok(())
}

pub fn migrate(transaction: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS lessons (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            summary TEXT NOT NULL DEFAULT '',
            body TEXT NOT NULL DEFAULT '',
            category TEXT NOT NULL DEFAULT 'other',
            source_type TEXT NOT NULL DEFAULT 'other',
            project_id TEXT,
            tags TEXT NOT NULL DEFAULT '[]',
            severity TEXT NOT NULL DEFAULT 'medium',
            visibility TEXT NOT NULL DEFAULT 'private',
            author TEXT NOT NULL DEFAULT '',
            occurred_at TEXT,
            review_at TEXT,
            source_ref TEXT NOT NULL DEFAULT '',
            is_pinned INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'open',
            recurrence_count INTEGER NOT NULL DEFAULT 0,
            last_occurred_at TEXT,
            actions TEXT NOT NULL DEFAULT '[]',
            contact_id TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_lessons_category ON lessons(category);
         CREATE INDEX IF NOT EXISTS idx_lessons_review ON lessons(review_at);
         CREATE INDEX IF NOT EXISTS idx_lessons_updated ON lessons(updated_at);
         CREATE INDEX IF NOT EXISTS idx_lessons_status ON lessons(status);
         CREATE TABLE IF NOT EXISTS lesson_taxonomy (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            name TEXT NOT NULL,
            color TEXT NOT NULL DEFAULT '#94A3B8',
            position INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );
         CREATE UNIQUE INDEX IF NOT EXISTS idx_lesson_taxonomy_kind_name
            ON lesson_taxonomy(kind, name COLLATE NOCASE);",
    )
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The archive gained a lifecycle, a repeat counter, an action checklist and a
/// linked contact. Existing lessons stay "open" with an empty checklist.
pub fn upgrade(transaction: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    for (column, ddl) in [
        (
            "status",
            "ALTER TABLE lessons ADD COLUMN status TEXT NOT NULL DEFAULT 'open';",
        ),
        (
            "recurrence_count",
            "ALTER TABLE lessons ADD COLUMN recurrence_count INTEGER NOT NULL DEFAULT 0;",
        ),
        (
            "last_occurred_at",
            "ALTER TABLE lessons ADD COLUMN last_occurred_at TEXT;",
        ),
        (
            "actions",
            "ALTER TABLE lessons ADD COLUMN actions TEXT NOT NULL DEFAULT '[]';",
        ),
        (
            "contact_id",
            "ALTER TABLE lessons ADD COLUMN contact_id TEXT;",
        ),
    ] {
        if !column_exists(transaction, "lessons", column)? {
            transaction.execute_batch(ddl)?;
        }
    }
    transaction.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_lessons_status ON lessons(status);",
    )
}

/// Custom categories and sources: the vocabulary a person grows over time.
pub fn upgrade_taxonomy(transaction: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS lesson_taxonomy (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            name TEXT NOT NULL,
            color TEXT NOT NULL DEFAULT '#94A3B8',
            position INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );
         CREATE UNIQUE INDEX IF NOT EXISTS idx_lesson_taxonomy_kind_name
            ON lesson_taxonomy(kind, name COLLATE NOCASE);",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(title: &str) -> LessonDraft {
        LessonDraft {
            title: title.to_owned(),
            summary: "  A short  takeaway ".to_owned(),
            body: "The whole story.".to_owned(),
            category: "mistake".to_owned(),
            source_type: "project".to_owned(),
            project_id: Some("  ".to_owned()),
            tags: vec!["pricing".to_owned(), " Pricing ".to_owned()],
            severity: "high".to_owned(),
            visibility: "private".to_owned(),
            author: "  Reza ".to_owned(),
            occurred_at: Some("2026-11-01".to_owned()),
            review_at: Some("2027-01-01".to_owned()),
            source_ref: String::new(),
            is_pinned: true,
            status: "open".to_owned(),
            actions: vec![
                LessonAction {
                    id: " a1 ".to_owned(),
                    text: "  Ask for   a written quote ".to_owned(),
                    done: true,
                },
                LessonAction {
                    id: String::new(),
                    text: "   ".to_owned(),
                    done: false,
                },
            ],
            contact_id: Some("  ".to_owned()),
        }
    }

    #[test]
    fn normalizes_text_tags_and_dates() {
        let lesson = normalize(&draft("  A  costly  lesson ")).unwrap();
        assert_eq!(lesson.title, "A costly lesson");
        assert_eq!(lesson.summary, "A short takeaway");
        assert_eq!(lesson.tags, vec!["pricing".to_owned()]);
        assert_eq!(lesson.author, "Reza");
        assert_eq!(lesson.project_id, None);
        assert!(lesson.is_pinned);
        assert_eq!(lesson.status, "open");
        assert_eq!(lesson.actions.len(), 1);
        assert_eq!(lesson.actions[0].id, "a1");
        assert_eq!(lesson.actions[0].text, "Ask for a written quote");
        assert!(lesson.actions[0].done);
        assert_eq!(lesson.contact_id, None);
    }

    #[test]
    fn rejects_an_empty_title() {
        let error = normalize(&draft("   ")).unwrap_err();
        assert_eq!(error.field.as_deref(), Some("title"));
    }

    #[test]
    fn rejects_unknown_enums_and_bad_dates() {
        let mut bad_category = draft("Lesson");
        bad_category.category = "gossip category".to_owned();
        assert!(normalize(&bad_category).is_err());

        let mut bad_severity = draft("Lesson");
        bad_severity.severity = "urgent".to_owned();
        assert!(normalize(&bad_severity).is_err());

        let mut bad_date = draft("Lesson");
        bad_date.review_at = Some("2026-13-40".to_owned());
        assert!(normalize(&bad_date).is_err());

        let mut bad_status = draft("Lesson");
        bad_status.status = "forgotten".to_owned();
        assert!(normalize(&bad_status).is_err());
    }

    #[test]
    fn an_action_without_an_id_gets_one() {
        let mut lesson = draft("Lesson");
        lesson.actions = vec![LessonAction {
            id: String::new(),
            text: "Write the checklist".to_owned(),
            done: false,
        }];
        let normalized = normalize(&lesson).unwrap();
        assert_eq!(normalized.actions.len(), 1);
        assert!(!normalized.actions[0].id.is_empty());
    }

    #[test]
    fn accepts_custom_taxonomy_ids_but_not_free_text() {
        let mut custom = draft("Lesson");
        custom.category = "6f1c2f50-9a1b-4c3d-8e2f-0a1b2c3d4e5f".to_owned();
        custom.source_type = "my-source".to_owned();
        assert!(normalize(&custom).is_ok());

        let mut spaced = draft("Lesson");
        spaced.source_type = "a source".to_owned();
        assert!(normalize(&spaced).is_err());
    }

    #[test]
    fn taxonomy_drafts_are_normalized() {
        let normalized = normalize_taxonomy(&LessonTaxonomyDraft {
            kind: "category".to_owned(),
            name: "  Client   work ".to_owned(),
            color: Some("#4fc9da".to_owned()),
        })
        .unwrap();
        assert_eq!(normalized.0, "category");
        assert_eq!(normalized.1, "Client work");
        assert_eq!(normalized.2, "#4FC9DA");

        let fallback = normalize_taxonomy(&LessonTaxonomyDraft {
            kind: "source".to_owned(),
            name: "Reading list".to_owned(),
            color: Some("teal".to_owned()),
        })
        .unwrap();
        assert_eq!(fallback.2, TAXONOMY_DEFAULT_COLOR);

        assert!(normalize_taxonomy(&LessonTaxonomyDraft {
            kind: "mood".to_owned(),
            name: "Happy".to_owned(),
            color: None,
        })
        .is_err());
        assert!(normalize_taxonomy(&LessonTaxonomyDraft {
            kind: "category".to_owned(),
            name: "   ".to_owned(),
            color: None,
        })
        .is_err());
    }
}
