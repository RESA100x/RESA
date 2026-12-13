//! Two-way links between the workspace's own records.
//!
//! A link is stored as two rows, one per direction. That costs a row and buys
//! the property the feature exists for: "what is connected to this item" is a
//! single indexed lookup from either end, and the two sides can never disagree
//! about whether a link exists.
//!
//! Titles are resolved at read time from the owning table, so renaming a task
//! or a project is reflected everywhere without touching the link rows. A link
//! whose other side no longer exists is dropped as it is read.

use crate::db::AppDb;
use crate::error::CommandError;
use chrono::{SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityLink {
    /// The other side of the link.
    pub entity_type: String,
    pub entity_id: String,
    pub title: String,
    /// A short, type-specific hint: a due date, a status, a phone number.
    pub subtitle: String,
}

fn table_for(kind: &str) -> Option<&'static str> {
    match kind {
        "task" => Some("tasks"),
        "project" => Some("projects"),
        "meeting" => Some("meetings"),
        "contact" => Some("contacts"),
        _ => None,
    }
}

fn validate_kind(kind: &str) -> Result<&'static str, CommandError> {
    table_for(kind).ok_or_else(|| CommandError::validation("entityType", "نوع مورد پشتیبانی نمی‌شود."))
}

/// Resolves one record to its display title and hint. `None` means the row is
/// gone, which is how a link to a deleted item is discovered.
fn resolve(
    connection: &Connection,
    kind: &str,
    id: &str,
) -> Result<Option<(String, String)>, CommandError> {
    let query = match kind {
        "task" => "SELECT title, COALESCE(due_date, '') FROM tasks WHERE id = ?1",
        "project" => "SELECT name, status FROM projects WHERE id = ?1",
        "meeting" => "SELECT title, COALESCE(substr(starts_at, 1, 16), '') FROM meetings WHERE id = ?1",
        "contact" => {
            "SELECT name, COALESCE(NULLIF(organization, ''), phone) FROM contacts WHERE id = ?1"
        }
        _ => return Ok(None),
    };
    connection
        .query_row(query, [id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()
        .map_err(CommandError::database)
}

/// Every link leaving `(kind, id)`, newest first. Links whose other side has
/// disappeared are removed on the way out.
pub fn list(
    connection: &Connection,
    kind: &str,
    entity_id: &str,
) -> Result<Vec<EntityLink>, CommandError> {
    validate_kind(kind)?;
    let mut statement = connection
        .prepare(
            "SELECT target_type, target_id FROM entity_links
             WHERE source_type = ?1 AND source_id = ?2
             ORDER BY created_at DESC",
        )
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map(params![kind, entity_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;

    let mut links = Vec::with_capacity(rows.len());
    for (target_type, target_id) in rows {
        match resolve(connection, &target_type, &target_id)? {
            Some((title, subtitle)) => links.push(EntityLink {
                entity_type: target_type,
                entity_id: target_id,
                title,
                subtitle,
            }),
            None => {
                // Drop both directions: the reverse row is just as stale, and
                // leaving it behind would resurrect a link to a dead record.
                connection
                    .execute(
                        "DELETE FROM entity_links
                         WHERE (source_type = ?1 AND source_id = ?2 AND target_type = ?3 AND target_id = ?4)
                            OR (source_type = ?3 AND source_id = ?4 AND target_type = ?1 AND target_id = ?2)",
                        params![kind, entity_id, target_type, target_id],
                    )
                    .map_err(CommandError::database)?;
            }
        }
    }
    Ok(links)
}

pub fn add(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
    target_type: &str,
    target_id: &str,
) -> Result<(), CommandError> {
    validate_kind(source_type)?;
    validate_kind(target_type)?;
    if source_type == target_type && source_id == target_id {
        return Err(CommandError::validation("targetId", "یک مورد نمی‌تواند به خودش پیوند بخورد."));
    }
    if resolve(connection, source_type, source_id)?.is_none() {
        return Err(CommandError::not_found("این مورد دیگر وجود ندارد."));
    }
    if resolve(connection, target_type, target_id)?.is_none() {
        return Err(CommandError::not_found("مورد انتخاب‌شده دیگر وجود ندارد."));
    }
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    let transaction = connection.unchecked_transaction().map_err(CommandError::database)?;
    for (from_type, from_id, to_type, to_id) in [
        (source_type, source_id, target_type, target_id),
        (target_type, target_id, source_type, source_id),
    ] {
        transaction
            .execute(
                "INSERT OR IGNORE INTO entity_links(id, source_type, source_id, target_type, target_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    Uuid::new_v4().simple().to_string(),
                    from_type,
                    from_id,
                    to_type,
                    to_id,
                    now
                ],
            )
            .map_err(CommandError::database)?;
    }
    transaction.commit().map_err(CommandError::database)
}

pub fn remove(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
    target_type: &str,
    target_id: &str,
) -> Result<(), CommandError> {
    validate_kind(source_type)?;
    validate_kind(target_type)?;
    let transaction = connection.unchecked_transaction().map_err(CommandError::database)?;
    for (from_type, from_id, to_type, to_id) in [
        (source_type, source_id, target_type, target_id),
        (target_type, target_id, source_type, source_id),
    ] {
        transaction
            .execute(
                "DELETE FROM entity_links
                 WHERE source_type = ?1 AND source_id = ?2 AND target_type = ?3 AND target_id = ?4",
                params![from_type, from_id, to_type, to_id],
            )
            .map_err(CommandError::database)?;
    }
    transaction.commit().map_err(CommandError::database)
}

/// Search across the four linkable types, for the "add a link" picker.
///
/// The item being edited is excluded so it cannot be linked to itself, and
/// archived tasks/projects are left out: they are history, not work to connect.
pub fn search(
    connection: &Connection,
    query: &str,
    exclude_type: Option<&str>,
    exclude_id: Option<&str>,
    limit: i64,
) -> Result<Vec<EntityLink>, CommandError> {
    let needle = format!("%{}%", query.trim().replace('%', "\\%").replace('_', "\\_"));
    let limit = limit.clamp(1, 50);
    let mut found = Vec::new();
    for (kind, sql) in [
        (
            "task",
            "SELECT id, title, COALESCE(due_date, '') FROM tasks
             WHERE archived_at IS NULL AND title LIKE ?1 ESCAPE '\\'
             ORDER BY updated_at DESC LIMIT ?2",
        ),
        (
            "project",
            "SELECT id, name, status FROM projects
             WHERE archived_at IS NULL AND name LIKE ?1 ESCAPE '\\'
             ORDER BY updated_at DESC LIMIT ?2",
        ),
        (
            "meeting",
            "SELECT id, title, COALESCE(substr(starts_at, 1, 16), '') FROM meetings
             WHERE title LIKE ?1 ESCAPE '\\'
             ORDER BY starts_at DESC LIMIT ?2",
        ),
        (
            "contact",
            "SELECT id, name, COALESCE(NULLIF(organization, ''), phone) FROM contacts
             WHERE name LIKE ?1 ESCAPE '\\'
             ORDER BY name COLLATE NOCASE LIMIT ?2",
        ),
    ] {
        let mut statement = connection.prepare(sql).map_err(CommandError::database)?;
        let rows = statement
            .query_map(params![needle, limit], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(CommandError::database)?;
        for row in rows {
            let (id, title, subtitle) = row.map_err(CommandError::database)?;
            if exclude_type == Some(kind) && exclude_id == Some(id.as_str()) {
                continue;
            }
            found.push(EntityLink {
                entity_type: kind.to_owned(),
                entity_id: id,
                title,
                subtitle,
            });
        }
    }
    // Exact-prefix matches first, then alphabetical, so typing "پروژه" puts the
    // project at the top of a mixed list.
    let lowered = query.trim().to_lowercase();
    found.sort_by(|left, right| {
        let left_prefix = left.title.to_lowercase().starts_with(&lowered);
        let right_prefix = right.title.to_lowercase().starts_with(&lowered);
        right_prefix
            .cmp(&left_prefix)
            .then_with(|| left.title.cmp(&right.title))
    });
    found.truncate(limit as usize);
    Ok(found)
}

#[tauri::command]
pub fn list_entity_links(
    db: State<'_, AppDb>,
    entity_type: String,
    entity_id: String,
) -> Result<Vec<EntityLink>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    list(&connection, &entity_type, &entity_id)
}

#[tauri::command]
pub fn add_entity_link(
    db: State<'_, AppDb>,
    source_type: String,
    source_id: String,
    target_type: String,
    target_id: String,
) -> Result<(), CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    add(&connection, &source_type, &source_id, &target_type, &target_id)
}

#[tauri::command]
pub fn remove_entity_link(
    db: State<'_, AppDb>,
    source_type: String,
    source_id: String,
    target_type: String,
    target_id: String,
) -> Result<(), CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    remove(&connection, &source_type, &source_id, &target_type, &target_id)
}

#[tauri::command]
pub fn search_entity_links(
    db: State<'_, AppDb>,
    query: String,
    exclude_type: Option<String>,
    exclude_id: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<EntityLink>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    search(
        &connection,
        &query,
        exclude_type.as_deref(),
        exclude_id.as_deref(),
        limit.unwrap_or(20),
    )
}

#[cfg(test)]
mod tests {
    use super::{add, list, remove, search};
    use crate::db::migrate;
    use rusqlite::Connection;

    fn database() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO projects(id,name,description,color,status,created_at,updated_at)
                 VALUES ('p1','طرح الف','','#123456','active','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');
                 INSERT INTO tasks(id,title,description,priority,due_date,completed,lane_id,board_position,created_at,updated_at,status,archived_at)
                 VALUES ('t1','تماس با مشتری','','important_urgent','2026-12-10',0,NULL,0,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','todo',NULL);
                 INSERT INTO contacts(id,name,phone,email,organization,note,created_at,updated_at)
                 VALUES ('c1','حسن','0912','a@b.c','شرکت','','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');",
            )
            .unwrap();
        connection
    }

    #[test]
    fn a_link_is_visible_from_both_sides() {
        let connection = database();
        add(&connection, "task", "t1", "project", "p1").unwrap();

        let from_task = list(&connection, "task", "t1").unwrap();
        assert_eq!(from_task.len(), 1);
        assert_eq!(from_task[0].entity_type, "project");
        assert_eq!(from_task[0].title, "طرح الف");

        let from_project = list(&connection, "project", "p1").unwrap();
        assert_eq!(from_project.len(), 1);
        assert_eq!(from_project[0].entity_type, "task");
        assert_eq!(from_project[0].title, "تماس با مشتری");
    }

    #[test]
    fn adding_twice_keeps_one_link() {
        let connection = database();
        add(&connection, "task", "t1", "contact", "c1").unwrap();
        add(&connection, "task", "t1", "contact", "c1").unwrap();
        assert_eq!(list(&connection, "task", "t1").unwrap().len(), 1);
        let rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM entity_links", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 2);
    }

    #[test]
    fn removing_one_side_removes_both() {
        let connection = database();
        add(&connection, "task", "t1", "project", "p1").unwrap();
        remove(&connection, "project", "p1", "task", "t1").unwrap();
        assert!(list(&connection, "task", "t1").unwrap().is_empty());
        assert!(list(&connection, "project", "p1").unwrap().is_empty());
    }

    #[test]
    fn a_link_to_a_deleted_record_disappears_when_read() {
        let connection = database();
        add(&connection, "task", "t1", "contact", "c1").unwrap();
        connection.execute("DELETE FROM contacts WHERE id='c1'", []).unwrap();
        assert!(list(&connection, "task", "t1").unwrap().is_empty());
        let rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM entity_links", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn search_finds_by_title_and_excludes_the_item_itself() {
        let connection = database();
        let hits = search(&connection, "طرح", Some("task"), Some("t1"), 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entity_type, "project");

        let self_hits = search(&connection, "تماس", Some("task"), Some("t1"), 10).unwrap();
        assert!(self_hits.is_empty());
    }

    #[test]
    fn a_record_cannot_link_to_itself() {
        let connection = database();
        let error = add(&connection, "task", "t1", "task", "t1").unwrap_err();
        assert_eq!(error.code, "validation_error");
    }
}
