//! Files and images attached to a task, a project or a meeting.
//!
//! The bytes live in the shared `<app-data>/attachments/` store, next to the
//! files the rich-text editor embeds, so one store keeps one copy and the
//! backup already carries it. This module only records which entity owns which
//! file; the file itself is still described by the `attachments` row.
//!
//! Deleting a link never deletes a file another link or a rich-text body still
//! points at — the same rule the editor relies on.

use crate::attachments::{self, Attachment};
use crate::db::AppDb;
use crate::error::CommandError;
use chrono::{SecondsFormat, Utc};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use tauri::Manager;
use tauri::State;

/// Enough for a working file set without turning a task into a drive.
pub const MAX_ATTACHMENTS_PER_ENTITY: i64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Task,
    Project,
    Meeting,
    MeetingItem,
}

impl EntityKind {
    pub fn parse(value: &str) -> Result<Self, CommandError> {
        match value {
            "task" => Ok(Self::Task),
            "project" => Ok(Self::Project),
            "meeting" => Ok(Self::Meeting),
            "meeting_item" => Ok(Self::MeetingItem),
            _ => Err(CommandError::validation(
                "entityType",
                "نوع مورد پشتیبانی نمی‌شود.",
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Project => "project",
            Self::Meeting => "meeting",
            Self::MeetingItem => "meeting_item",
        }
    }

    /// The table holding the entity itself, used to prove it still exists.
    fn table(self) -> &'static str {
        match self {
            Self::Task => "tasks",
            Self::Project => "projects",
            Self::Meeting => "meetings",
            Self::MeetingItem => "meeting_items",
        }
    }
}

fn ensure_entity(connection: &Connection, kind: EntityKind, id: &str) -> Result<(), CommandError> {
    let exists: bool = connection
        .query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {} WHERE id = ?1)", kind.table()),
            [id],
            |row| row.get(0),
        )
        .map_err(CommandError::database)?;
    if !exists {
        return Err(CommandError::not_found("این مورد دیگر وجود ندارد."));
    }
    Ok(())
}

pub fn list(
    connection: &Connection,
    kind: EntityKind,
    entity_id: &str,
) -> Result<Vec<Attachment>, CommandError> {
    let mut statement = connection
        .prepare(
            "SELECT a.id, a.file_name, a.rel_path, a.byte_size, a.mime, a.created_at
             FROM entity_attachments e
             JOIN attachments a ON a.id = e.attachment_id
             WHERE e.entity_type = ?1 AND e.entity_id = ?2
             ORDER BY e.created_at ASC",
        )
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map(params![kind.as_str(), entity_id], |row| {
            Ok(Attachment {
                id: row.get(0)?,
                file_name: row.get(1)?,
                rel_path: row.get(2)?,
                byte_size: row.get(3)?,
                mime: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(CommandError::database)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)
}

pub fn attach(
    connection: &Connection,
    dir: &Path,
    kind: EntityKind,
    entity_id: &str,
    file_name: &str,
    bytes: &[u8],
) -> Result<Attachment, CommandError> {
    ensure_entity(connection, kind, entity_id)?;
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM entity_attachments WHERE entity_type = ?1 AND entity_id = ?2",
            params![kind.as_str(), entity_id],
            |row| row.get(0),
        )
        .map_err(CommandError::database)?;
    if count >= MAX_ATTACHMENTS_PER_ENTITY {
        return Err(CommandError::validation(
            "file",
            "تعداد پیوست‌های این مورد به سقف رسیده است.",
        ));
    }
    let record = attachments::save(connection, dir, file_name, bytes)?;
    let linked = connection.execute(
        "INSERT OR IGNORE INTO entity_attachments(entity_type, entity_id, attachment_id, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            kind.as_str(),
            entity_id,
            record.id,
            Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
        ],
    );
    if let Err(error) = linked {
        // The file was written for a link that never happened; leave nothing behind.
        let _ = std::fs::remove_file(dir.join(&record.id));
        let _ = connection.execute("DELETE FROM attachments WHERE id = ?1", [&record.id]);
        return Err(CommandError::database(error));
    }
    Ok(record)
}

pub fn remove(
    connection: &Connection,
    dir: &Path,
    kind: EntityKind,
    entity_id: &str,
    attachment_id: &str,
) -> Result<(), CommandError> {
    connection
        .execute(
            "DELETE FROM entity_attachments
             WHERE entity_type = ?1 AND entity_id = ?2 AND attachment_id = ?3",
            params![kind.as_str(), entity_id, attachment_id],
        )
        .map_err(CommandError::database)?;
    // Only reclaim the file when nothing else points at it: another entity's
    // link, or an `attachment:` reference inside a note, event or task body.
    let still_linked: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM entity_attachments WHERE attachment_id = ?1)",
            [attachment_id],
            |row| row.get(0),
        )
        .map_err(CommandError::database)?;
    if still_linked {
        return Ok(());
    }
    if attachments::referenced_ids(connection)?.contains(attachment_id) {
        return Ok(());
    }
    if attachments::is_valid_id(attachment_id) {
        let _ = std::fs::remove_file(dir.join(attachment_id));
    }
    connection
        .execute("DELETE FROM attachments WHERE id = ?1", [attachment_id])
        .map_err(CommandError::database)?;
    Ok(())
}

fn dir_for(app: &tauri::AppHandle) -> Result<PathBuf, CommandError> {
    let app_data_dir = app.path().app_data_dir().map_err(CommandError::system)?;
    Ok(attachments::attachments_dir(&app_data_dir))
}

#[tauri::command]
pub fn add_entity_attachment(
    app: tauri::AppHandle,
    db: State<'_, AppDb>,
    entity_type: String,
    entity_id: String,
    file_name: String,
    bytes: Vec<u8>,
) -> Result<Attachment, CommandError> {
    let kind = EntityKind::parse(&entity_type)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    attach(&connection, &dir_for(&app)?, kind, &entity_id, &file_name, &bytes)
}

#[tauri::command]
pub fn list_entity_attachments(
    db: State<'_, AppDb>,
    entity_type: String,
    entity_id: String,
) -> Result<Vec<Attachment>, CommandError> {
    let kind = EntityKind::parse(&entity_type)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    list(&connection, kind, &entity_id)
}

#[tauri::command]
pub fn remove_entity_attachment(
    app: tauri::AppHandle,
    db: State<'_, AppDb>,
    entity_type: String,
    entity_id: String,
    attachment_id: String,
) -> Result<(), CommandError> {
    let kind = EntityKind::parse(&entity_type)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    remove(&connection, &dir_for(&app)?, kind, &entity_id, &attachment_id)
}

#[cfg(test)]
mod tests {
    use super::{attach, list, remove, EntityKind, MAX_ATTACHMENTS_PER_ENTITY};
    use crate::db::migrate;
    use rusqlite::Connection;
    use std::path::PathBuf;

    fn database() -> (Connection, PathBuf) {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO projects(id,name,description,color,status,created_at,updated_at)
                 VALUES ('p1','Project','','#123456','active','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');",
            )
            .unwrap();
        let dir = std::env::temp_dir().join(format!("resa-attachments-{}", uuid::Uuid::new_v4()));
        (connection, dir)
    }

    #[test]
    fn attaches_lists_and_reclaims_a_file() {
        let (connection, dir) = database();
        let saved = attach(&connection, &dir, EntityKind::Project, "p1", "plan.txt", b"hello")
            .unwrap();
        assert_eq!(saved.file_name, "plan.txt");
        assert!(dir.join(&saved.id).exists());

        let listed = list(&connection, EntityKind::Project, "p1").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, saved.id);

        remove(&connection, &dir, EntityKind::Project, "p1", &saved.id).unwrap();
        assert!(list(&connection, EntityKind::Project, "p1").unwrap().is_empty());
        assert!(!dir.join(&saved.id).exists());
        let rows: i64 = connection
            .query_row("SELECT COUNT(*) FROM attachments", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn refuses_an_entity_that_does_not_exist() {
        let (connection, dir) = database();
        let error = attach(&connection, &dir, EntityKind::Task, "missing", "a.txt", b"x")
            .unwrap_err();
        assert_eq!(error.code, "not_found");
    }

    #[test]
    fn keeps_the_file_when_another_entity_still_links_it() {
        let (connection, dir) = database();
        connection
            .execute_batch(
                "INSERT INTO projects(id,name,description,color,status,created_at,updated_at)
                 VALUES ('p2','Other','','#123456','active','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');",
            )
            .unwrap();
        let saved = attach(&connection, &dir, EntityKind::Project, "p1", "a.txt", b"x").unwrap();
        connection
            .execute(
                "INSERT INTO entity_attachments(entity_type,entity_id,attachment_id,created_at)
                 VALUES ('project','p2',?1,'2026-01-01T00:00:00Z')",
                [&saved.id],
            )
            .unwrap();

        remove(&connection, &dir, EntityKind::Project, "p1", &saved.id).unwrap();
        assert!(dir.join(&saved.id).exists());
        assert_eq!(list(&connection, EntityKind::Project, "p2").unwrap().len(), 1);
    }

    #[test]
    fn the_per_entity_ceiling_is_enforced() {
        let (connection, dir) = database();
        for index in 0..MAX_ATTACHMENTS_PER_ENTITY {
            attach(
                &connection,
                &dir,
                EntityKind::Project,
                "p1",
                &format!("f{index}.txt"),
                b"x",
            )
            .unwrap();
        }
        let error = attach(&connection, &dir, EntityKind::Project, "p1", "extra.txt", b"x")
            .unwrap_err();
        assert_eq!(error.code, "validation_error");
    }
}
