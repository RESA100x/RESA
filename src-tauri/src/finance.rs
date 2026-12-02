//! Money owed and money lent: a small, honest ledger.
//!
//! An entry is one obligation — "I borrowed 20,000,000 from Ali on the 12th,
//! due in three months" or "Sara owes me for the laptop". Payments are separate
//! rows, so the remaining balance is always the principal minus what has
//! actually been paid, and the history is kept instead of overwritten. Status
//! (open / partial / overdue / settled) is derived, never stored, so it cannot
//! drift from the payments.

use crate::db::AppDb;
use crate::error::CommandError;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

pub const FINANCE_DIRECTIONS: &[&str] = &["receivable", "payable"];
pub const FINANCE_ENTRY_TYPES: &[&str] = &["simple", "loan"];
pub const FINANCE_METHODS: &[&str] = &["cash", "card", "transfer", "cheque", "other"];

pub const MAX_ENTRIES: i64 = 20_000;
const PARTY_MAX_CHARS: usize = 160;
const TITLE_MAX_CHARS: usize = 200;
const NOTES_MAX_CHARS: usize = 5_000;
const PAYMENT_NOTE_MAX_CHARS: usize = 1_000;
const TAG_MAX_CHARS: usize = 40;
const MAX_TAGS: usize = 20;
const MAX_AMOUNT: i64 = 1_000_000_000_000_000;

const ENTRY_COLUMNS: &str = "id,direction,party_name,contact_id,title,amount,currency,issue_date,due_date,notes,tags,created_at,updated_at,entry_type,installment_count,installment_amount";
const PAYMENT_COLUMNS: &str = "id,entry_id,amount,paid_at,method,note,created_at,updated_at";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinancePayment {
    pub id: String,
    pub entry_id: String,
    pub amount: i64,
    pub paid_at: String,
    pub method: String,
    pub note: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceEntry {
    pub id: String,
    pub direction: String,
    pub entry_type: String,
    pub party_name: String,
    pub contact_id: Option<String>,
    pub title: String,
    pub amount: i64,
    pub currency: String,
    pub issue_date: String,
    pub due_date: Option<String>,
    pub installment_count: Option<i64>,
    pub installment_amount: Option<i64>,
    pub notes: String,
    pub tags: Vec<String>,
    pub paid_total: i64,
    pub payment_count: i64,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub payments: Vec<FinancePayment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct FinanceEntryDraft {
    pub direction: String,
    pub entry_type: String,
    pub party_name: String,
    pub contact_id: Option<String>,
    pub title: String,
    pub amount: i64,
    pub currency: String,
    pub issue_date: Option<String>,
    pub due_date: Option<String>,
    pub installment_count: Option<i64>,
    pub installment_amount: Option<i64>,
    pub notes: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct FinancePaymentDraft {
    pub amount: i64,
    pub paid_at: Option<String>,
    pub method: String,
    pub note: String,
}

fn read_entry(row: &Row<'_>) -> rusqlite::Result<FinanceEntry> {
    let tags: String = row.get(10)?;
    Ok(FinanceEntry {
        id: row.get(0)?,
        direction: row.get(1)?,
        entry_type: row.get(13)?,
        party_name: row.get(2)?,
        contact_id: row.get(3)?,
        title: row.get(4)?,
        amount: row.get(5)?,
        currency: row.get(6)?,
        issue_date: row.get(7)?,
        due_date: row.get(8)?,
        installment_count: row.get(14)?,
        installment_amount: row.get(15)?,
        notes: row.get(9)?,
        tags: serde_json::from_str(&tags).unwrap_or_default(),
        paid_total: 0,
        payment_count: 0,
        status: "open".to_owned(),
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        payments: Vec::new(),
    })
}

fn read_payment(row: &Row<'_>) -> rusqlite::Result<FinancePayment> {
    Ok(FinancePayment {
        id: row.get(0)?,
        entry_id: row.get(1)?,
        amount: row.get(2)?,
        paid_at: row.get(3)?,
        method: row.get(4)?,
        note: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn now_utc() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Calendar-month arithmetic used by the instalment schedule. The day is
/// clamped to the end of the target month (31 Jan + 1 month = 28/29 Feb).
fn add_months(iso: &str, months: i64) -> String {
    use chrono::Datelike;
    let Ok(date) = chrono::NaiveDate::parse_from_str(iso, "%Y-%m-%d") else {
        return iso.to_owned();
    };
    let total = i64::from(date.year()) * 12 + i64::from(date.month0()) + months;
    let year = total.div_euclid(12) as i32;
    let month = total.rem_euclid(12) as u32 + 1;
    let last_day = chrono::NaiveDate::from_ymd_opt(year, month, 1)
        .and_then(|first| first.checked_add_months(chrono::Months::new(1)))
        .and_then(|next| next.pred_opt())
        .map(|last| last.day())
        .unwrap_or(28);
    format!("{year:04}-{month:02}-{:02}", date.day().min(last_day))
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

fn clean_amount(amount: i64, field: &str) -> Result<i64, CommandError> {
    if amount <= 0 || amount > MAX_AMOUNT {
        return Err(CommandError::validation(field, "Amount must be positive."));
    }
    Ok(amount)
}

fn normalize(draft: &FinanceEntryDraft) -> Result<FinanceEntryDraft, CommandError> {
    let direction = draft.direction.trim();
    if !FINANCE_DIRECTIONS.contains(&direction) {
        return Err(CommandError::validation("direction", "Unknown direction."));
    }
    let entry_type = draft.entry_type.trim();
    if !FINANCE_ENTRY_TYPES.contains(&entry_type) {
        return Err(CommandError::validation("entryType", "Unknown entry type."));
    }
    let party_name = clean(&draft.party_name, PARTY_MAX_CHARS, "partyName")?;
    if party_name.is_empty() {
        return Err(CommandError::validation("partyName", "A name is required."));
    }
    let amount = clean_amount(draft.amount, "amount")?;
    let (installment_count, installment_amount) = if entry_type == "loan" {
        let count = draft.installment_count.unwrap_or(0);
        let per = draft.installment_amount.unwrap_or(0);
        if !(1..=600).contains(&count) {
            return Err(CommandError::validation(
                "installmentCount",
                "The instalment count must be between 1 and 600.",
            ));
        }
        if per <= 0 || per > MAX_AMOUNT {
            return Err(CommandError::validation(
                "installmentAmount",
                "An instalment must be positive.",
            ));
        }
        if per.saturating_mul(count) > amount {
            return Err(CommandError::validation(
                "installmentAmount",
                "The instalments add up to more than the total.",
            ));
        }
        (Some(count), Some(per))
    } else {
        (None, None)
    };
    let currency = {
        let value = draft.currency.trim().to_uppercase();
        if value.is_empty() {
            "IRT".to_owned()
        } else if value.len() > 8 || !value.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(CommandError::validation("currency", "Invalid currency."));
        } else {
            value
        }
    };
    let issue_date = clean_date(draft.issue_date.as_ref(), "issueDate")?
        .unwrap_or_else(today);
    let mut due_date = clean_date(draft.due_date.as_ref(), "dueDate")?;
    // A loan with no first-instalment date would have no schedule at all, so it
    // starts one month after the issue date instead of silently losing it.
    if entry_type == "loan" && due_date.is_none() {
        due_date = Some(add_months(&issue_date, 1));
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
    Ok(FinanceEntryDraft {
        direction: direction.to_owned(),
        entry_type: entry_type.to_owned(),
        party_name,
        contact_id,
        title: clean(&draft.title, TITLE_MAX_CHARS, "title")?,
        amount,
        currency,
        issue_date: Some(issue_date),
        due_date,
        installment_count,
        installment_amount,
        notes: clean_multiline(&draft.notes, NOTES_MAX_CHARS, "notes")?,
        tags: clean_tags(&draft.tags)?,
    })
}

fn normalize_payment(draft: &FinancePaymentDraft) -> Result<FinancePaymentDraft, CommandError> {
    let method = draft.method.trim();
    if !FINANCE_METHODS.contains(&method) {
        return Err(CommandError::validation("method", "Unknown method."));
    }
    Ok(FinancePaymentDraft {
        amount: clean_amount(draft.amount, "amount")?,
        paid_at: clean_date(draft.paid_at.as_ref(), "paidAt")?,
        method: method.to_owned(),
        note: clean_multiline(&draft.note, PAYMENT_NOTE_MAX_CHARS, "note")?,
    })
}

/// Status is derived from the payments, never stored: a settled entry cannot
/// disagree with its own history.
fn status_of(amount: i64, paid: i64, due_date: Option<&str>) -> &'static str {
    if paid >= amount {
        "settled"
    } else if due_date.is_some_and(|due| due < today().as_str()) {
        "overdue"
    } else if paid > 0 {
        "partial"
    } else {
        "open"
    }
}

/// The date the next unpaid instalment falls on, so a loan that is paid up to
/// date is not reported overdue just because it started long ago.
fn effective_due(entry: &FinanceEntry) -> Option<String> {
    if entry.entry_type == "loan" {
        let count = entry.installment_count.unwrap_or(0);
        let per = entry.installment_amount.unwrap_or(0);
        if count > 0 && per > 0 {
            let index = entry.paid_total / per + 1;
            if index > count {
                return None;
            }
            return entry
                .due_date
                .as_deref()
                .map(|first| add_months(first, index - 1));
        }
    }
    entry.due_date.clone()
}

fn finalize(entry: &mut FinanceEntry) {
    entry.payments.sort_by(|a, b| a.paid_at.cmp(&b.paid_at).then(a.id.cmp(&b.id)));
    entry.paid_total = entry.payments.iter().map(|payment| payment.amount).sum();
    entry.payment_count = entry.payments.len() as i64;
    let due = effective_due(entry);
    entry.status = status_of(entry.amount, entry.paid_total, due.as_deref()).to_owned();
}

fn load_payments(connection: &Connection, entry_id: &str) -> Result<Vec<FinancePayment>, CommandError> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT {PAYMENT_COLUMNS} FROM finance_payments WHERE entry_id=?1 ORDER BY paid_at, id"
        ))
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map(params![entry_id], read_payment)
        .map_err(CommandError::database)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)
}

fn load_one(connection: &Connection, id: &str) -> Result<FinanceEntry, CommandError> {
    let mut entry = connection
        .query_row(
            &format!("SELECT {ENTRY_COLUMNS} FROM finance_entries WHERE id=?1"),
            params![id],
            read_entry,
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => CommandError::not_found("Entry not found."),
            other => CommandError::database(other),
        })?;
    entry.payments = load_payments(connection, id)?;
    finalize(&mut entry);
    Ok(entry)
}

fn find(db: &AppDb, id: &str) -> Result<FinanceEntry, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    load_one(&connection, id)
}

fn insert(connection: &Connection, entry: &FinanceEntry) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO finance_entries (id,direction,party_name,contact_id,title,amount,currency,issue_date,due_date,notes,tags,created_at,updated_at,entry_type,installment_count,installment_amount)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
        params![
            entry.id,
            entry.direction,
            entry.party_name,
            entry.contact_id,
            entry.title,
            entry.amount,
            entry.currency,
            entry.issue_date,
            entry.due_date,
            entry.notes,
            serde_json::to_string(&entry.tags).unwrap_or_else(|_| "[]".to_owned()),
            entry.created_at,
            entry.updated_at,
            entry.entry_type,
            entry.installment_count,
            entry.installment_amount,
        ],
    )?;
    Ok(())
}

fn write(connection: &Connection, entry: &FinanceEntry) -> rusqlite::Result<()> {
    connection.execute(
        "UPDATE finance_entries SET direction=?2,party_name=?3,contact_id=?4,title=?5,amount=?6,currency=?7,issue_date=?8,due_date=?9,notes=?10,tags=?11,updated_at=?12,entry_type=?13,installment_count=?14,installment_amount=?15
         WHERE id=?1",
        params![
            entry.id,
            entry.direction,
            entry.party_name,
            entry.contact_id,
            entry.title,
            entry.amount,
            entry.currency,
            entry.issue_date,
            entry.due_date,
            entry.notes,
            serde_json::to_string(&entry.tags).unwrap_or_else(|_| "[]".to_owned()),
            entry.updated_at,
            entry.entry_type,
            entry.installment_count,
            entry.installment_amount,
        ],
    )?;
    Ok(())
}

#[tauri::command]
pub fn list_finance_entries(db: State<'_, AppDb>) -> Result<Vec<FinanceEntry>, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let mut statement = connection
        .prepare(&format!(
            "SELECT {ENTRY_COLUMNS} FROM finance_entries ORDER BY COALESCE(due_date, issue_date) ASC, updated_at DESC, id"
        ))
        .map_err(CommandError::database)?;
    let rows = statement.query_map([], read_entry).map_err(CommandError::database)?;
    let mut entries = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(CommandError::database)?;
    drop(statement);
    let mut payments = connection
        .prepare(&format!(
            "SELECT {PAYMENT_COLUMNS} FROM finance_payments ORDER BY paid_at, id"
        ))
        .map_err(CommandError::database)?;
    let rows = payments
        .query_map([], read_payment)
        .map_err(CommandError::database)?;
    for payment in rows {
        let payment = payment.map_err(CommandError::database)?;
        if let Some(entry) = entries.iter_mut().find(|entry| entry.id == payment.entry_id) {
            entry.payments.push(payment);
        }
    }
    for entry in &mut entries {
        finalize(entry);
    }
    Ok(entries)
}

#[tauri::command]
pub fn create_finance_entry(
    db: State<'_, AppDb>,
    draft: FinanceEntryDraft,
) -> Result<FinanceEntry, CommandError> {
    let normalized = normalize(&draft)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    let count: i64 = connection
        .query_row("SELECT COUNT(*) FROM finance_entries", [], |row| row.get(0))
        .map_err(CommandError::database)?;
    if count >= MAX_ENTRIES {
        return Err(CommandError::validation("title", "The ledger is full."));
    }
    let now = now_utc();
    let entry = FinanceEntry {
        id: Uuid::new_v4().to_string(),
        direction: normalized.direction,
        entry_type: normalized.entry_type,
        party_name: normalized.party_name,
        contact_id: normalized.contact_id,
        title: normalized.title,
        amount: normalized.amount,
        currency: normalized.currency,
        issue_date: normalized.issue_date.unwrap_or_else(today),
        due_date: normalized.due_date,
        installment_count: normalized.installment_count,
        installment_amount: normalized.installment_amount,
        notes: normalized.notes,
        tags: normalized.tags,
        paid_total: 0,
        payment_count: 0,
        status: "open".to_owned(),
        created_at: now.clone(),
        updated_at: now,
        payments: Vec::new(),
    };
    insert(&connection, &entry).map_err(CommandError::database)?;
    load_one(&connection, &entry.id)
}

#[tauri::command]
pub fn update_finance_entry(
    db: State<'_, AppDb>,
    id: String,
    draft: FinanceEntryDraft,
) -> Result<FinanceEntry, CommandError> {
    let normalized = normalize(&draft)?;
    let existing = find(&db, &id)?;
    if normalized.amount < existing.paid_total {
        return Err(CommandError::validation(
            "amount",
            "The amount cannot be lower than what has already been paid.",
        ));
    }
    let connection = db.0.lock().map_err(CommandError::database)?;
    let entry = FinanceEntry {
        id: existing.id,
        direction: normalized.direction,
        entry_type: normalized.entry_type,
        party_name: normalized.party_name,
        contact_id: normalized.contact_id,
        title: normalized.title,
        amount: normalized.amount,
        currency: normalized.currency,
        issue_date: normalized.issue_date.unwrap_or_else(today),
        due_date: normalized.due_date,
        installment_count: normalized.installment_count,
        installment_amount: normalized.installment_amount,
        notes: normalized.notes,
        tags: normalized.tags,
        paid_total: existing.paid_total,
        payment_count: existing.payment_count,
        status: existing.status,
        created_at: existing.created_at,
        updated_at: now_utc(),
        payments: existing.payments,
    };
    write(&connection, &entry).map_err(CommandError::database)?;
    load_one(&connection, &entry.id)
}

#[tauri::command]
pub fn delete_finance_entry(db: State<'_, AppDb>, id: String) -> Result<(), CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let transaction = connection.unchecked_transaction().map_err(CommandError::database)?;
    transaction
        .execute("DELETE FROM finance_payments WHERE entry_id=?1", params![id])
        .map_err(CommandError::database)?;
    let removed = transaction
        .execute("DELETE FROM finance_entries WHERE id=?1", params![id])
        .map_err(CommandError::database)?;
    if removed == 0 {
        return Err(CommandError::not_found("Entry not found."));
    }
    transaction.commit().map_err(CommandError::database)?;
    Ok(())
}

#[tauri::command]
pub fn add_finance_payment(
    db: State<'_, AppDb>,
    entry_id: String,
    draft: FinancePaymentDraft,
) -> Result<FinanceEntry, CommandError> {
    let normalized = normalize_payment(&draft)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    let entry = load_one(&connection, &entry_id)?;
    if entry.paid_total + normalized.amount > entry.amount {
        return Err(CommandError::validation(
            "amount",
            "The payment is higher than the remaining balance.",
        ));
    }
    let now = now_utc();
    let payment = FinancePayment {
        id: Uuid::new_v4().to_string(),
        entry_id: entry_id.clone(),
        amount: normalized.amount,
        paid_at: normalized.paid_at.unwrap_or_else(today),
        method: normalized.method,
        note: normalized.note,
        created_at: now.clone(),
        updated_at: now,
    };
    connection
        .execute(
            "INSERT INTO finance_payments (id,entry_id,amount,paid_at,method,note,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                payment.id,
                payment.entry_id,
                payment.amount,
                payment.paid_at,
                payment.method,
                payment.note,
                payment.created_at,
                payment.updated_at,
            ],
        )
        .map_err(CommandError::database)?;
    connection
        .execute(
            "UPDATE finance_entries SET updated_at=?2 WHERE id=?1",
            params![entry_id, now_utc()],
        )
        .map_err(CommandError::database)?;
    load_one(&connection, &entry_id)
}

#[tauri::command]
pub fn update_finance_payment(
    db: State<'_, AppDb>,
    payment_id: String,
    draft: FinancePaymentDraft,
) -> Result<FinanceEntry, CommandError> {
    let normalized = normalize_payment(&draft)?;
    let connection = db.0.lock().map_err(CommandError::database)?;
    let entry_id: String = connection
        .query_row(
            "SELECT entry_id FROM finance_payments WHERE id=?1",
            params![payment_id],
            |row| row.get(0),
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => CommandError::not_found("Payment not found."),
            other => CommandError::database(other),
        })?;
    let entry = load_one(&connection, &entry_id)?;
    let other_paid: i64 = entry
        .payments
        .iter()
        .filter(|payment| payment.id != payment_id)
        .map(|payment| payment.amount)
        .sum();
    if other_paid + normalized.amount > entry.amount {
        return Err(CommandError::validation(
            "amount",
            "The payment is higher than the remaining balance.",
        ));
    }
    connection
        .execute(
            "UPDATE finance_payments SET amount=?2,paid_at=?3,method=?4,note=?5,updated_at=?6 WHERE id=?1",
            params![
                payment_id,
                normalized.amount,
                normalized.paid_at.unwrap_or_else(today),
                normalized.method,
                normalized.note,
                now_utc(),
            ],
        )
        .map_err(CommandError::database)?;
    connection
        .execute(
            "UPDATE finance_entries SET updated_at=?2 WHERE id=?1",
            params![entry_id, now_utc()],
        )
        .map_err(CommandError::database)?;
    load_one(&connection, &entry_id)
}

#[tauri::command]
pub fn delete_finance_payment(
    db: State<'_, AppDb>,
    payment_id: String,
) -> Result<FinanceEntry, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    let entry_id: String = connection
        .query_row(
            "SELECT entry_id FROM finance_payments WHERE id=?1",
            params![payment_id],
            |row| row.get(0),
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => CommandError::not_found("Payment not found."),
            other => CommandError::database(other),
        })?;
    connection
        .execute("DELETE FROM finance_payments WHERE id=?1", params![payment_id])
        .map_err(CommandError::database)?;
    connection
        .execute(
            "UPDATE finance_entries SET updated_at=?2 WHERE id=?1",
            params![entry_id, now_utc()],
        )
        .map_err(CommandError::database)?;
    load_one(&connection, &entry_id)
}

pub fn migrate(transaction: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS finance_entries (
            id TEXT PRIMARY KEY,
            direction TEXT NOT NULL DEFAULT 'receivable',
            entry_type TEXT NOT NULL DEFAULT 'simple',
            party_name TEXT NOT NULL,
            contact_id TEXT,
            title TEXT NOT NULL DEFAULT '',
            amount INTEGER NOT NULL,
            currency TEXT NOT NULL DEFAULT 'IRT',
            issue_date TEXT NOT NULL,
            due_date TEXT,
            installment_count INTEGER,
            installment_amount INTEGER,
            notes TEXT NOT NULL DEFAULT '',
            tags TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_finance_entries_direction ON finance_entries(direction);
         CREATE INDEX IF NOT EXISTS idx_finance_entries_due ON finance_entries(due_date);
         CREATE INDEX IF NOT EXISTS idx_finance_entries_updated ON finance_entries(updated_at);
         CREATE TABLE IF NOT EXISTS finance_payments (
            id TEXT PRIMARY KEY,
            entry_id TEXT NOT NULL,
            amount INTEGER NOT NULL,
            paid_at TEXT NOT NULL,
            method TEXT NOT NULL DEFAULT 'transfer',
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_finance_payments_entry ON finance_payments(entry_id);",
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

/// Adds the loan columns to a ledger created by the first release. Fresh
/// databases already have them from `migrate`, so this only touches old ones.
pub fn upgrade(transaction: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    for (column, ddl) in [
        (
            "entry_type",
            "ALTER TABLE finance_entries ADD COLUMN entry_type TEXT NOT NULL DEFAULT 'simple';",
        ),
        (
            "installment_count",
            "ALTER TABLE finance_entries ADD COLUMN installment_count INTEGER;",
        ),
        (
            "installment_amount",
            "ALTER TABLE finance_entries ADD COLUMN installment_amount INTEGER;",
        ),
    ] {
        if !column_exists(transaction, "finance_entries", column)? {
            transaction.execute_batch(ddl)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> FinanceEntryDraft {
        FinanceEntryDraft {
            direction: "payable".to_owned(),
            entry_type: "simple".to_owned(),
            party_name: "  Ali  Rezaei ".to_owned(),
            contact_id: Some("  ".to_owned()),
            title: "Laptop loan".to_owned(),
            amount: 20_000_000,
            currency: " irt ".to_owned(),
            issue_date: Some("2026-11-01".to_owned()),
            due_date: Some("2027-02-01".to_owned()),
            installment_count: None,
            installment_amount: None,
            notes: String::new(),
            tags: vec!["loan".to_owned(), " Loan ".to_owned()],
        }
    }

    #[test]
    fn normalizes_party_currency_and_tags() {
        let entry = normalize(&draft()).unwrap();
        assert_eq!(entry.party_name, "Ali Rezaei");
        assert_eq!(entry.currency, "IRT");
        assert_eq!(entry.tags, vec!["loan".to_owned()]);
        assert_eq!(entry.contact_id, None);
        assert_eq!(entry.issue_date.as_deref(), Some("2026-11-01"));
    }

    #[test]
    fn rejects_a_missing_party_or_non_positive_amount() {
        let mut missing = draft();
        missing.party_name = "   ".to_owned();
        assert_eq!(normalize(&missing).unwrap_err().field.as_deref(), Some("partyName"));

        let mut zero = draft();
        zero.amount = 0;
        assert_eq!(normalize(&zero).unwrap_err().field.as_deref(), Some("amount"));
    }

    #[test]
    fn derives_status_from_payments_and_due_date() {
        assert_eq!(status_of(100, 0, Some("2999-01-01")), "open");
        assert_eq!(status_of(100, 40, Some("2999-01-01")), "partial");
        assert_eq!(status_of(100, 40, Some("2000-01-01")), "overdue");
        assert_eq!(status_of(100, 100, Some("2000-01-01")), "settled");
    }

    #[test]
    fn validates_payment_methods_and_dates() {
        let mut payment = FinancePaymentDraft {
            amount: 5_000_000,
            paid_at: Some("2026-11-20".to_owned()),
            method: "transfer".to_owned(),
            note: String::new(),
        };
        assert!(normalize_payment(&payment).is_ok());

        payment.method = "barter".to_owned();
        assert!(normalize_payment(&payment).is_err());

        payment.method = "cash".to_owned();
        payment.paid_at = Some("2026-13-01".to_owned());
        assert!(normalize_payment(&payment).is_err());
    }

    #[test]
    fn loans_keep_their_instalment_plan_and_reject_an_overrun() {
        let mut loan = draft();
        loan.entry_type = "loan".to_owned();
        loan.amount = 12_000_000;
        loan.installment_count = Some(12);
        loan.installment_amount = Some(1_000_000);
        let normalized = normalize(&loan).unwrap();
        assert_eq!(normalized.installment_count, Some(12));
        assert_eq!(normalized.installment_amount, Some(1_000_000));

        loan.installment_amount = Some(2_000_000);
        assert_eq!(
            normalize(&loan).unwrap_err().field.as_deref(),
            Some("installmentAmount")
        );

        let mut simple = draft();
        simple.installment_count = Some(4);
        simple.installment_amount = Some(1);
        let normalized = normalize(&simple).unwrap();
        assert_eq!(normalized.installment_count, None);
    }

    #[test]
    fn a_loan_without_a_date_starts_one_month_after_issue() {
        let mut loan = draft();
        loan.entry_type = "loan".to_owned();
        loan.amount = 10_000_000;
        loan.installment_count = Some(10);
        loan.installment_amount = Some(1_000_000);
        loan.due_date = None;
        assert_eq!(
            normalize(&loan).unwrap().due_date.as_deref(),
            Some("2026-12-01")
        );
    }

    #[test]
    fn a_paid_up_loan_is_not_overdue_because_it_started_long_ago() {
        let mut entry = FinanceEntry {
            id: "l".to_owned(),
            direction: "payable".to_owned(),
            entry_type: "loan".to_owned(),
            party_name: "Bank".to_owned(),
            contact_id: None,
            title: String::new(),
            amount: 12_000_000,
            currency: "IRT".to_owned(),
            issue_date: "2025-01-01".to_owned(),
            due_date: Some("2025-02-01".to_owned()),
            installment_count: Some(12),
            installment_amount: Some(1_000_000),
            notes: String::new(),
            tags: Vec::new(),
            paid_total: 0,
            payment_count: 0,
            status: "open".to_owned(),
            created_at: "t".to_owned(),
            updated_at: "t".to_owned(),
            payments: Vec::new(),
        };
        entry.payments = (0..11)
            .map(|index| FinancePayment {
                id: format!("p{index}"),
                entry_id: "l".to_owned(),
                amount: 1_000_000,
                paid_at: "2025-02-01".to_owned(),
                method: "transfer".to_owned(),
                note: String::new(),
                created_at: "t".to_owned(),
                updated_at: "t".to_owned(),
            })
            .collect();
        finalize(&mut entry);
        assert_eq!(entry.status, "overdue");
        assert_eq!(effective_due(&entry).as_deref(), Some("2025-02-01"));
        entry.payments.push(FinancePayment {
            id: "p12".to_owned(),
            entry_id: "l".to_owned(),
            amount: 1_000_000,
            paid_at: "2025-02-01".to_owned(),
            method: "transfer".to_owned(),
            note: String::new(),
            created_at: "t".to_owned(),
            updated_at: "t".to_owned(),
        });
        finalize(&mut entry);
        assert_eq!(entry.status, "settled");
        assert_eq!(effective_due(&entry), None);
    }
}
