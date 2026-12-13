//! The "today" snapshot behind the dashboard module.
//!
//! One read that answers the questions a manager opens the app with: what is on
//! today, what is late, how the last two weeks went, what the money looks like
//! and whether a timer is running. Everything is derived from the tables the
//! modules already own, so the dashboard can never disagree with them.

use crate::db::AppDb;
use crate::error::CommandError;
use chrono::{DateTime, Duration, Local, NaiveDate, SecondsFormat, Utc};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

const WEEK_DAYS: i64 = 7;
const TREND_DAYS: i64 = 14;
const MAX_TODAY_EVENTS: usize = 12;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardEvent {
    pub id: String,
    pub title: String,
    pub start_at: String,
    pub end_at: String,
    pub all_day: bool,
    pub color: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardTasks {
    pub open: i64,
    pub overdue: i64,
    pub due_today: i64,
    pub completed_today: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardDay {
    pub date: String,
    pub due: i64,
    pub completed: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardProjects {
    pub active: i64,
    pub late: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardFinance {
    pub receivable: i64,
    pub payable: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardTime {
    pub today_seconds: i64,
    pub week_seconds: i64,
    pub running_task: Option<String>,
    pub running_project: Option<String>,
    pub running_started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    /// Local calendar date, `YYYY-MM-DD`.
    pub today: String,
    pub generated_at: String,
    pub events: Vec<DashboardEvent>,
    pub tasks: DashboardTasks,
    /// The last seven days, oldest first, ending today.
    pub week: Vec<DashboardDay>,
    /// The last fourteen days of completions, oldest first.
    pub trend: Vec<DashboardDay>,
    pub projects: DashboardProjects,
    pub finance: DashboardFinance,
    pub time: DashboardTime,
}

fn iso(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn local_date(value: &str) -> Option<NaiveDate> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|instant| instant.with_timezone(&Local).date_naive())
}

fn count(
    connection: &Connection,
    sql: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<i64, CommandError> {
    connection
        .query_row(sql, args, |row| row.get(0))
        .map_err(CommandError::database)
}

pub fn build(
    connection: &Connection,
    now: DateTime<Local>,
) -> Result<DashboardSnapshot, CommandError> {
    let today = now.date_naive();
    let today_iso = iso(today);
    let week_start = today - Duration::days(WEEK_DAYS - 1);
    let trend_start = today - Duration::days(TREND_DAYS - 1);

    // --- today's calendar -------------------------------------------------
    let day_start = today.and_hms_opt(0, 0, 0).expect("midnight is valid");
    let range = crate::models::EventRange {
        start_at: day_start.format("%Y-%m-%dT%H:%M").to_string(),
        end_at_exclusive: (day_start + Duration::days(1))
            .format("%Y-%m-%dT%H:%M")
            .to_string(),
    };
    let events = crate::events::list_overlapping(connection, &range)?
        .into_iter()
        .take(MAX_TODAY_EVENTS)
        .map(|event| DashboardEvent {
            id: event.id,
            title: event.title,
            start_at: event.start_at,
            end_at: event.end_at,
            all_day: event.all_day,
            color: event.color,
        })
        .collect();

    // --- tasks ------------------------------------------------------------
    let open = count(
        connection,
        "SELECT COUNT(*) FROM tasks WHERE completed = 0 AND archived_at IS NULL",
        &[],
    )?;
    let overdue = count(
        connection,
        "SELECT COUNT(*) FROM tasks
         WHERE completed = 0 AND archived_at IS NULL AND due_date IS NOT NULL AND due_date < ?1",
        &[&today_iso],
    )?;
    let due_today = count(
        connection,
        "SELECT COUNT(*) FROM tasks
         WHERE completed = 0 AND archived_at IS NULL AND due_date = ?1",
        &[&today_iso],
    )?;

    // Completion and due dates are bucketed in the local zone, because
    // `completed_at` is stored in UTC and a completion at 23:30 local must count
    // for today, not tomorrow.
    let mut statement = connection
        .prepare("SELECT completed, completed_at, due_date FROM tasks WHERE archived_at IS NULL")
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, bool>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    drop(statement);

    let mut completed_by_day: HashMap<NaiveDate, i64> = HashMap::new();
    let mut due_by_day: HashMap<NaiveDate, i64> = HashMap::new();
    let mut completed_today = 0;
    for (completed, completed_at, due_date) in rows {
        if let Some(date) = completed_at.as_deref().and_then(local_date) {
            *completed_by_day.entry(date).or_insert(0) += 1;
            if date == today {
                completed_today += 1;
            }
        }
        if !completed {
            if let Some(date) = due_date.as_deref().and_then(parse_due_date) {
                *due_by_day.entry(date).or_insert(0) += 1;
            }
        }
    }

    let week = (0..WEEK_DAYS)
        .map(|offset| week_start + Duration::days(offset))
        .map(|date| DashboardDay {
            date: iso(date),
            due: *due_by_day.get(&date).unwrap_or(&0),
            completed: *completed_by_day.get(&date).unwrap_or(&0),
        })
        .collect();
    let trend = (0..TREND_DAYS)
        .map(|offset| trend_start + Duration::days(offset))
        .map(|date| DashboardDay {
            date: iso(date),
            due: 0,
            completed: *completed_by_day.get(&date).unwrap_or(&0),
        })
        .collect();

    // --- projects ---------------------------------------------------------
    let active = count(
        connection,
        "SELECT COUNT(*) FROM projects WHERE archived_at IS NULL AND status = 'active'",
        &[],
    )?;
    let late = count(
        connection,
        "SELECT COUNT(*) FROM projects
         WHERE archived_at IS NULL AND status = 'active'
           AND due_date IS NOT NULL AND due_date < ?1",
        &[&today_iso],
    )?;

    // --- money ------------------------------------------------------------
    let mut statement = connection
        .prepare(
            "SELECT e.direction,
                    SUM(e.amount - COALESCE((SELECT SUM(p.amount) FROM finance_payments p
                                              WHERE p.entry_id = e.id), 0))
             FROM finance_entries e
             GROUP BY e.direction",
        )
        .map_err(CommandError::database)?;
    let money = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    drop(statement);
    let mut finance = DashboardFinance {
        receivable: 0,
        payable: 0,
    };
    for (direction, remaining) in money {
        match direction.as_str() {
            "receivable" => finance.receivable = remaining,
            "payable" => finance.payable = remaining,
            _ => {}
        }
    }

    // --- recorded time ----------------------------------------------------
    let mut statement = connection
        .prepare("SELECT started_at, ended_at, task_id, project_id FROM time_entries")
        .map_err(CommandError::database)?;
    let entries = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(CommandError::database)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    drop(statement);

    let now_utc = Utc::now();
    let mut today_seconds = 0;
    let mut week_seconds = 0;
    let mut running: Option<(String, Option<String>, Option<String>)> = None;
    for (started_at, ended_at, task_id, project_id) in entries {
        let Some(start) = DateTime::parse_from_rfc3339(&started_at)
            .ok()
            .map(|value| value.with_timezone(&Utc))
        else {
            continue;
        };
        let end = ended_at
            .as_deref()
            .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
            .map(|value| value.with_timezone(&Utc))
            .unwrap_or(now_utc);
        let seconds = (end - start).num_seconds().max(0);
        let start_local = start.with_timezone(&Local).date_naive();
        if start_local == today {
            today_seconds += seconds;
        }
        if start_local >= week_start {
            week_seconds += seconds;
        }
        if ended_at.is_none() {
            running = Some((started_at, task_id, project_id));
        }
    }
    let (running_task, running_project, running_started_at) = match running {
        Some((started_at, task_id, project_id)) => {
            let title = task_id.as_deref().and_then(|id| {
                connection
                    .query_row("SELECT title FROM tasks WHERE id = ?1", [id], |row| {
                        row.get::<_, String>(0)
                    })
                    .ok()
            });
            let project = project_id.as_deref().and_then(|id| {
                connection
                    .query_row("SELECT name FROM projects WHERE id = ?1", [id], |row| {
                        row.get::<_, String>(0)
                    })
                    .ok()
            });
            (title, project, Some(started_at))
        }
        None => (None, None, None),
    };

    Ok(DashboardSnapshot {
        today: today_iso,
        generated_at: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        events,
        tasks: DashboardTasks {
            open,
            overdue,
            due_today,
            completed_today,
        },
        week,
        trend,
        projects: DashboardProjects { active, late },
        finance,
        time: DashboardTime {
            today_seconds,
            week_seconds,
            running_task,
            running_project,
            running_started_at,
        },
    })
}

fn parse_due_date(value: &str) -> Option<NaiveDate> {
    let head = value.get(..10)?;
    NaiveDate::parse_from_str(head, "%Y-%m-%d").ok()
}

#[tauri::command]
pub fn get_dashboard_snapshot(db: State<'_, AppDb>) -> Result<DashboardSnapshot, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    build(&connection, Local::now())
}

#[cfg(test)]
mod tests {
    use super::build;
    use crate::db::migrate;
    use chrono::{Local, TimeZone};
    use rusqlite::Connection;

    fn database() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        connection
    }

    #[test]
    fn counts_today_overdue_and_the_week() {
        let connection = database();
        let now = Local.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap();
        let today = now.format("%Y-%m-%d").to_string();
        connection
            .execute_batch(&format!(
                "INSERT INTO tasks(id,title,description,priority,due_date,completed,lane_id,board_position,created_at,updated_at,status,archived_at)
                 VALUES ('t1','امروز','','important_urgent','{today}',0,NULL,0,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','open',NULL),
                        ('t2','عقب‌افتاده','','important_urgent','2026-11-30',0,NULL,0,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','open',NULL),
                        ('t3','انجام‌شده','','important_urgent',NULL,1,NULL,0,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','done',NULL);"
            ))
            .unwrap();
        connection
            .execute(
                "UPDATE tasks SET completed_at = ?1 WHERE id = 't3'",
                [now.to_rfc3339()],
            )
            .unwrap();

        let snapshot = build(&connection, now).unwrap();
        assert_eq!(snapshot.tasks.open, 2);
        assert_eq!(snapshot.tasks.overdue, 1);
        assert_eq!(snapshot.tasks.due_today, 1);
        assert_eq!(snapshot.tasks.completed_today, 1);
        assert_eq!(snapshot.week.len(), 7);
        assert_eq!(snapshot.week.last().unwrap().date, today);
        assert_eq!(snapshot.week.last().unwrap().completed, 1);
        assert_eq!(snapshot.trend.len(), 14);
    }

    #[test]
    fn money_and_projects_are_reduced_from_the_ledger() {
        let connection = database();
        let now = Local.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap();
        connection
            .execute_batch(
                "INSERT INTO projects(id,name,description,color,status,created_at,updated_at,archived_at,due_date)
                 VALUES ('p1','دیرکرد','','#123456','active','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',NULL,'2026-11-01'),
                        ('p2','سر وقت','','#123456','active','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',NULL,'2027-01-01');
                 INSERT INTO finance_entries(id,direction,party_name,title,amount,currency,issue_date,notes,tags,created_at,updated_at,entry_type)
                 VALUES ('f1','receivable','الف','طلب',1000,'IRT','2026-12-01','','[]','2026-12-01T00:00:00Z','2026-12-01T00:00:00Z','loan'),
                        ('f2','payable','ب','بدهی',400,'IRT','2026-12-01','','[]','2026-12-01T00:00:00Z','2026-12-01T00:00:00Z','loan');
                 INSERT INTO finance_payments(id,entry_id,amount,paid_at,method,note,created_at,updated_at)
                 VALUES ('pay1','f1',250,'2026-12-02','cash','','2026-12-02T00:00:00Z','2026-12-02T00:00:00Z');",
            )
            .unwrap();
        let snapshot = build(&connection, now).unwrap();
        assert_eq!(snapshot.finance.receivable, 750);
        assert_eq!(snapshot.finance.payable, 400);
        assert_eq!(snapshot.projects.active, 2);
        assert_eq!(snapshot.projects.late, 1);
    }
}
