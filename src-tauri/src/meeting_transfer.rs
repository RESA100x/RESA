//! Meeting minutes template (Excel) export and import.
//!
//! The office hands a workbook to each secretary, they fill in the minutes
//! and decisions, and the same file is imported back. Matching uses the
//! hidden meeting/item ids written into the template, so a round trip never
//! depends on the secretary spelling the title or the date the same way.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use calamine::{open_workbook_auto, Data, Reader};
use chrono::{Datelike, NaiveDate};
use rusqlite::Connection;
use rust_xlsxwriter::{DataValidation, Format, FormatAlign, Workbook};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::db::AppDb;
use crate::error::CommandError;
use crate::meetings::{
    self, Meeting, MeetingAttendee, MeetingDraft, MeetingExport, MeetingItem, MeetingItemDraft,
    MAX_LATE_MINUTES,
};

const MEETING_SHEET: &str = "جلسات";
const ITEM_SHEET: &str = "مصوبات";
const GUIDE_SHEET: &str = "راهنما";

const MEETING_HEADERS: &[&str] = &[
    "شناسه",
    "موضوع جلسه",
    "تاریخ",
    "ساعت",
    "دبیر",
    "وضعیت جلسه",
    "دلیل تأخیر",
    "صورت‌جلسه",
    "حاضران",
    "غایبان",
    "معذوران",
    "تأخیر",
    "مکان",
];

const ITEM_HEADERS: &[&str] = &[
    "شناسه جلسه",
    "شناسه بند",
    "موضوع جلسه",
    "تاریخ",
    "نوع",
    "عنوان",
    "وضعیت",
    "مسئول اقدام",
    "مهلت",
    "درصد پیشرفت",
];

const MEETING_STATUS_LABELS: &[&str] =
    &["برنامه‌ریزی‌شده", "برگزارشده", "با تأخیر برگزار شد", "لغوشده"];

const ITEM_KIND_LABELS: &[&str] = &["دستور کار", "مصوبه"];

const ITEM_STATUS_LABELS: &[&str] = &[
    "مطرح نشده",
    "مطرح شد",
    "معلق",
    "موکول به جلسهٔ بعد",
    "حذف شد",
    "مصوبه شد",
    "باز",
    "در جریان",
    "انجام شد",
    "لغو شد",
];

const GUIDE_LINES: &[&str] = &[
    "راهنمای تکمیل قالب صورت‌جلسه",
    "",
    "۱. برگهٔ «جلسات» برای هر جلسه یک ردیف دارد. فقط ستون‌های «وضعیت جلسه»، «دلیل تأخیر»، «صورت‌جلسه» و ستون‌های حضور و غیاب را تکمیل کنید.",
    "۲. ستون‌های «شناسه» و «شناسه بند» را پاک یا تغییر ندهید؛ برنامه با همین شناسه‌ها جلسه و بند را پیدا می‌کند.",
    "۳. ستون «صورت‌جلسه» می‌تواند چندخطی باشد. اگر خالی بماند، صورت‌جلسهٔ قبلی دست‌نخورده می‌ماند.",
    "۴. وضعیت جلسه: برگزارشده / با تأخیر برگزار شد / لغوشده / برنامه‌ریزی‌شده",
    "۵. برگهٔ «مصوبات»: هر ردیف یک بند دستور کار یا مصوبه است. برای ثبت مصوبهٔ جدید، در ردیف خالی عنوان، وضعیت، مسئول و مهلت را بنویسید.",
    "۶. نوع: دستور کار یا مصوبه. وضعیت دستور کار: مطرح نشده / مطرح شد / معلق / موکول به جلسهٔ بعد / حذف شد / مصوبه شد. وضعیت مصوبه: باز / در جریان / انجام شد / لغو شد.",
    "۷. مسئول اقدام را با نام دقیق مخاطب در دفتر تلفن بنویسید. برای خالی‌کردن مسئول یا مهلت، «-» بگذارید.",
    "۸. تاریخ‌ها را شمسی (مثل 1405/09/25) یا میلادی (مثل 2026-12-16) وارد کنید.",
    "۹. نام‌ها در ستون‌های حاضران، غایبان و معذوران را با «،» جدا کنید. برای تأخیر بنویسید: نام: دقیقه (مثل علی رضایی: 10).",
    "۱۰. اگر ستون‌های حضور و غیاب را خالی بگذارید، وضعیت حضور ثبت‌شده تغییر نمی‌کند.",
    "۱۱. پس از تکمیل، فایل را با همین قالب Excel (.xlsx) ذخیره کنید و برگردانید.",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingImportSummary {
    pub read_meetings: i64,
    pub read_items: i64,
    pub updated_meetings: i64,
    pub created_meetings: i64,
    pub created_items: i64,
    pub updated_items: i64,
    pub skipped: i64,
    pub warnings: Vec<String>,
}

impl MeetingImportSummary {
    fn empty() -> Self {
        Self {
            read_meetings: 0,
            read_items: 0,
            updated_meetings: 0,
            created_meetings: 0,
            created_items: 0,
            updated_items: 0,
            skipped: 0,
            warnings: Vec::new(),
        }
    }
}

fn push_warning(warnings: &mut Vec<String>, message: String) {
    if warnings.len() < 40 {
        warnings.push(message);
    }
}

fn xlsx_error(error: impl std::fmt::Display) -> CommandError {
    CommandError::system(format!("ساخت فایل اکسل ممکن نشد: {error}"))
}

// --- Jalali dates -----------------------------------------------------------

fn gregorian_to_jalali(gy: i64, gm: i64, gd: i64) -> (i64, i64, i64) {
    let g_d_m = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let mut jy = if gy <= 1600 { 0 } else { 979 };
    let gy = if gy <= 1600 { gy - 621 } else { gy - 1600 };
    let gy2 = if gm > 2 { gy + 1 } else { gy };
    let mut days = 365 * gy + (gy2 + 3) / 4 - (gy2 + 99) / 100 + (gy2 + 399) / 400 - 80
        + gd
        + g_d_m[(gm - 1) as usize];
    jy += 33 * (days / 12053);
    days %= 12053;
    jy += 4 * (days / 1461);
    days %= 1461;
    if days > 365 {
        jy += (days - 1) / 365;
        days = (days - 1) % 365;
    }
    let jm = if days < 186 {
        1 + days / 31
    } else {
        7 + (days - 186) / 30
    };
    let jd = 1 + if days < 186 {
        days % 31
    } else {
        (days - 186) % 30
    };
    (jy, jm, jd)
}

fn jalali_to_gregorian(jy: i64, jm: i64, jd: i64) -> (i64, i64, i64) {
    let jy = jy + 1595;
    let mut days = -355668
        + 365 * jy
        + (jy / 33) * 8
        + ((jy % 33) + 3) / 4
        + jd
        + if jm < 7 {
            (jm - 1) * 31
        } else {
            (jm - 7) * 30 + 186
        };
    let mut gy = 400 * (days / 146097);
    days %= 146097;
    if days > 36524 {
        days -= 1;
        gy += 100 * (days / 36524);
        days %= 36524;
        if days >= 365 {
            days += 1;
        }
    }
    gy += 4 * (days / 1461);
    days %= 1461;
    if days > 365 {
        gy += (days - 1) / 365;
        days = (days - 1) % 365;
    }
    let mut gd = days + 1;
    let leap = (gy % 4 == 0 && gy % 100 != 0) || gy % 400 == 0;
    let sal_a = [
        0,
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut gm = 0;
    while gm < 13 {
        let limit = sal_a[gm as usize];
        if gd <= limit {
            break;
        }
        gd -= limit;
        gm += 1;
    }
    (gy, gm, gd)
}

fn jalali_date_string(stamp: &str) -> String {
    let date = stamp.chars().take(10).collect::<String>();
    match NaiveDate::parse_from_str(&date, "%Y-%m-%d") {
        Ok(parsed) => {
            let (jy, jm, jd) = gregorian_to_jalali(
                parsed.year() as i64,
                parsed.month() as i64,
                parsed.day() as i64,
            );
            format!("{jy:04}/{jm:02}/{jd:02}")
        }
        Err(_) => date,
    }
}

fn normalize_digits(value: &str) -> String {
    value
        .chars()
        .map(|character| match character {
            '\u{06F0}'..='\u{06F9}' => {
                char::from_u32(character as u32 - 0x06F0 + '0' as u32).unwrap_or(character)
            }
            '\u{0660}'..='\u{0669}' => {
                char::from_u32(character as u32 - 0x0660 + '0' as u32).unwrap_or(character)
            }
            other => other,
        })
        .collect()
}

/// Accepts Jalali (`1405/09/25`), Gregorian (`2026-12-16`) and Excel's own
/// date cells (already converted to ISO by the reader). Returns `YYYY-MM-DD`.
fn parse_date(value: &str) -> Option<String> {
    let head = value
        .trim()
        .split(|character: char| character == 'T' || character == ' ')
        .next()
        .unwrap_or("");
    let raw = normalize_digits(head);
    if raw.is_empty() {
        return None;
    }
    let parts: Vec<&str> = raw
        .split(|character: char| matches!(character, '/' | '-' | '.' | '\\'))
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    let year: i32 = parts[0].parse().ok()?;
    let month: u32 = parts[1].parse().ok()?;
    let day: u32 = parts[2].parse().ok()?;
    let date = if year >= 1700 {
        NaiveDate::from_ymd_opt(year, month, day)?
    } else if (1200..1600).contains(&year) {
        let (gy, gm, gd) = jalali_to_gregorian(year as i64, month as i64, day as i64);
        NaiveDate::from_ymd_opt(gy as i32, gm as u32, gd as u32)?
    } else {
        return None;
    };
    Some(date.format("%Y-%m-%d").to_string())
}

// --- Labels and parsing -----------------------------------------------------

fn normalize_key(value: &str) -> String {
    value
        .trim()
        .trim_start_matches('\u{feff}')
        .chars()
        .filter(|character| {
            !matches!(
                character,
                '\u{200c}' | '\u{200f}' | '\u{200e}' | ' ' | '\t' | '\n' | '\r' | '_' | '-'
            )
        })
        .map(|character| match character {
            'ي' => 'ی',
            'ك' => 'ک',
            'ة' | 'ۀ' => 'ه',
            'أ' | 'إ' | 'آ' => 'ا',
            'ؤ' => 'و',
            'ئ' => 'ی',
            other => other,
        })
        .collect::<String>()
        .to_lowercase()
}

fn meeting_status_label(status: &str) -> &'static str {
    match status {
        "held" => "برگزارشده",
        "held_late" => "با تأخیر برگزار شد",
        "cancelled" => "لغوشده",
        _ => "برنامه‌ریزی‌شده",
    }
}

fn agenda_status_label(status: &str) -> &'static str {
    match status {
        "discussed" => "مطرح شد",
        "suspended" => "معلق",
        "deferred" => "موکول به جلسهٔ بعد",
        "dropped" => "حذف شد",
        "decided" => "مصوبه شد",
        _ => "مطرح نشده",
    }
}

fn action_status_label(status: &str) -> &'static str {
    match status {
        "in_progress" => "در جریان",
        "done" => "انجام شد",
        "cancelled" => "لغو شد",
        _ => "باز",
    }
}

fn item_kind_label(kind: &str) -> &'static str {
    if kind == "agenda" {
        "دستور کار"
    } else {
        "مصوبه"
    }
}

fn parse_meeting_status(value: &str) -> Option<&'static str> {
    let key = normalize_key(value);
    match key.as_str() {
        "برگزارشده" | "برگزارشد" | "held" => Some("held"),
        "باتاخیربرگزارشد" | "باتاخیر" | "heldlate" => Some("held_late"),
        "لغوشده" | "لغو" | "cancelled" | "canceled" => Some("cancelled"),
        "برنامهریزیشده" | "برنامهریزی" | "planned" => Some("planned"),
        _ => None,
    }
}

fn parse_kind(value: &str) -> Option<&'static str> {
    let key = normalize_key(value);
    match key.as_str() {
        "دستورکار" | "دستور" | "agenda" => Some("agenda"),
        "مصوبه" | "پیگیری" | "followup" | "action" => Some("followup"),
        _ => None,
    }
}

fn parse_agenda_status(value: &str) -> Option<&'static str> {
    let key = normalize_key(value);
    match key.as_str() {
        "مطرحنشده" | "open" | "باز" => Some("open"),
        "مطرحشد" | "discussed" => Some("discussed"),
        "معلق" | "suspended" => Some("suspended"),
        "موکولبهجلسهبعد" | "موکول" | "deferred" => Some("deferred"),
        "حذفشد" | "حذف" | "dropped" => Some("dropped"),
        "مصوبهشد" | "مصوبه" | "decided" => Some("decided"),
        _ => None,
    }
}

fn parse_action_status(value: &str) -> Option<&'static str> {
    let key = normalize_key(value);
    match key.as_str() {
        "باز" | "open" => Some("open"),
        "درجریان" | "درحالانجام" | "inprogress" => Some("in_progress"),
        "انجامشد" | "انجامشده" | "done" => Some("done"),
        "لغوشد" | "لغوشده" | "لغو" | "cancelled" | "canceled" => Some("cancelled"),
        _ => None,
    }
}

fn parse_item_status(kind: &str, value: &str) -> Option<&'static str> {
    if kind == "agenda" {
        parse_agenda_status(value)
    } else {
        parse_action_status(value)
    }
}

fn default_kind_for(status: &str) -> &'static str {
    if matches!(
        parse_agenda_status(status),
        Some("discussed" | "suspended" | "deferred" | "dropped" | "decided")
    ) {
        "agenda"
    } else {
        "followup"
    }
}

fn parse_progress(value: &str) -> Option<i64> {
    let raw = normalize_digits(value.trim())
        .replace('%', "")
        .replace('٪', "");
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    raw.parse::<f64>()
        .ok()
        .map(|number| number.round() as i64)
        .map(|number| number.clamp(0, 100))
}

fn split_names(value: &str) -> Vec<String> {
    value
        .split(|character: char| {
            matches!(
                character,
                '،' | ',' | ';' | '؛' | '\n' | '\r' | '|' | '／' | '/'
            )
        })
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn split_late(value: &str) -> Vec<(String, i64)> {
    split_names(value)
        .into_iter()
        .map(|entry| {
            let mut parts =
                entry.splitn(2, |character: char| character == ':' || character == '：');
            let name = parts.next().unwrap_or("").trim().to_owned();
            let minutes = parts
                .next()
                .map(|raw| normalize_digits(raw.trim()).parse::<i64>().unwrap_or(0))
                .unwrap_or(0)
                .clamp(0, MAX_LATE_MINUTES);
            (name, minutes)
        })
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

// --- Reading workbooks ------------------------------------------------------

fn decode_text(bytes: &[u8]) -> String {
    let (text, _, _) = encoding_rs::UTF_8.decode(bytes);
    if text.contains('\u{fffd}') {
        let (fallback, _, _) = encoding_rs::WINDOWS_1256.decode(bytes);
        return fallback.into_owned();
    }
    text.into_owned()
}

fn detect_delimiter(text: &str) -> char {
    let first_line = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    let mut counts = [0usize; 4];
    let delimiters = [',', ';', '؛', '\t'];
    let mut quoted = false;
    for character in first_line.chars() {
        if character == '"' {
            quoted = !quoted;
        } else if !quoted {
            for (index, delimiter) in delimiters.iter().enumerate() {
                if character == *delimiter {
                    counts[index] += 1;
                }
            }
        }
    }
    let best = counts
        .iter()
        .enumerate()
        .max_by_key(|(_, count)| **count)
        .map(|(index, _)| index)
        .unwrap_or(0);
    delimiters[best]
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let delimiter = detect_delimiter(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if quoted {
            if character == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(character);
            }
        } else {
            match character {
                '"' if cell.is_empty() => quoted = true,
                value if value == delimiter => row.push(std::mem::take(&mut cell)),
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut cell));
                    rows.push(std::mem::take(&mut row));
                }
                '\n' => {
                    row.push(std::mem::take(&mut cell));
                    rows.push(std::mem::take(&mut row));
                }
                other => cell.push(other),
            }
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
    rows
}

fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::DateTime(value) => value
            .as_datetime()
            .map(|date| date.format("%Y-%m-%d").to_string())
            .unwrap_or_default(),
        Data::DateTimeIso(value) => value.chars().take(10).collect(),
        other => other.to_string(),
    }
}

fn read_sheets(path: &Path) -> Result<Vec<(String, Vec<Vec<String>>)>, CommandError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_lowercase();
    if extension == "csv" || extension == "txt" {
        let bytes = std::fs::read(path).map_err(CommandError::system)?;
        let text = decode_text(&bytes);
        return Ok(vec![(String::new(), parse_csv(&text))]);
    }
    let mut workbook = open_workbook_auto(path).map_err(|error| {
        CommandError::validation("file", format!("خواندن فایل اکسل ممکن نشد: {error}"))
    })?;
    let names = workbook.sheet_names().to_owned();
    let mut sheets = Vec::new();
    for name in names {
        let range = workbook.worksheet_range(&name).map_err(|error| {
            CommandError::validation("file", format!("خواندن برگهٔ «{name}» ممکن نشد: {error}"))
        })?;
        let rows = range
            .rows()
            .map(|row| row.iter().map(cell_text).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        sheets.push((name, rows));
    }
    Ok(sheets)
}

// --- JSON minutes (the offline HTML form) ----------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonMinutesFile {
    #[serde(default)]
    meetings: Vec<JsonMeeting>,
    #[serde(default)]
    items: Vec<JsonItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonMeeting {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    time: String,
    #[serde(default)]
    start_time: String,
    #[serde(default)]
    end_time: String,
    #[serde(default)]
    location: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    delay_reason: String,
    #[serde(default)]
    minutes: String,
    #[serde(default)]
    present: serde_json::Value,
    #[serde(default)]
    absent: serde_json::Value,
    #[serde(default)]
    excused: serde_json::Value,
    #[serde(default)]
    late: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonItem {
    #[serde(default)]
    meeting_id: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    due: String,
    #[serde(default)]
    progress: serde_json::Value,
}

fn json_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Number(number) => number.to_string(),
        serde_json::Value::Bool(flag) => flag.to_string(),
        other => other.to_string(),
    }
}

fn json_names(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Array(items) => items
            .iter()
            .map(json_text)
            .filter(|name| !name.trim().is_empty())
            .collect::<Vec<_>>()
            .join("، "),
        other => json_text(other),
    }
}

fn json_late(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Array(items) => items
            .iter()
            .filter_map(|entry| match entry {
                serde_json::Value::Object(map) => {
                    let name = map.get("name").map(json_text).unwrap_or_default();
                    if name.trim().is_empty() {
                        return None;
                    }
                    let minutes = map.get("minutes").map(json_text).unwrap_or_default();
                    let minutes = minutes.trim();
                    if minutes.is_empty() || minutes == "0" {
                        Some(name)
                    } else {
                        Some(format!("{name}: {minutes}"))
                    }
                }
                other => {
                    let text = json_text(other);
                    (!text.trim().is_empty()).then_some(text)
                }
            })
            .collect::<Vec<_>>()
            .join("، "),
        other => json_text(other),
    }
}

/// Turns the JSON written by the offline HTML form into the same two tables
/// the workbook importer reads, so matching, warnings and saving stay shared.
fn parse_json_sheets(text: &str) -> Result<Vec<(String, Vec<Vec<String>>)>, CommandError> {
    let payload: JsonMinutesFile = serde_json::from_str(text).map_err(|error| {
        CommandError::validation("file", format!("خواندن فایل صورت‌جلسه ممکن نشد: {error}"))
    })?;
    let mut meeting_rows: Vec<Vec<String>> = vec![MEETING_HEADERS
        .iter()
        .map(|header| (*header).to_owned())
        .collect()];
    for meeting in &payload.meetings {
        let time_cell = if !meeting.start_time.is_empty() && !meeting.end_time.is_empty() {
            format!("{} تا {}", meeting.start_time, meeting.end_time)
        } else {
            meeting.time.clone()
        };
        meeting_rows.push(vec![
            meeting.id.clone(),
            meeting.title.clone(),
            meeting.date.clone(),
            time_cell,
            String::new(),
            meeting.status.clone(),
            meeting.delay_reason.clone(),
            meeting.minutes.clone(),
            json_names(&meeting.present),
            json_names(&meeting.absent),
            json_names(&meeting.excused),
            json_late(&meeting.late),
            meeting.location.clone(),
        ]);
    }
    let mut item_rows: Vec<Vec<String>> = vec![ITEM_HEADERS
        .iter()
        .map(|header| (*header).to_owned())
        .collect()];
    for item in &payload.items {
        // Carry the meeting title/date on item rows so matching still works
        // when a blank form created a meeting that has no database id yet.
        let owner_meeting = payload
            .meetings
            .iter()
            .find(|meeting| meeting.id == item.meeting_id);
        item_rows.push(vec![
            item.meeting_id.clone(),
            item.id.clone(),
            owner_meeting
                .map(|meeting| meeting.title.clone())
                .unwrap_or_default(),
            owner_meeting
                .map(|meeting| meeting.date.clone())
                .unwrap_or_default(),
            item.kind.clone(),
            item.title.clone(),
            item.status.clone(),
            item.owner.clone(),
            item.due.clone(),
            json_text(&item.progress),
        ]);
    }
    Ok(vec![
        (MEETING_SHEET.to_owned(), meeting_rows),
        (ITEM_SHEET.to_owned(), item_rows),
    ])
}

fn read_json_sheets(path: &Path) -> Result<Vec<(String, Vec<Vec<String>>)>, CommandError> {
    let bytes = std::fs::read(path).map_err(CommandError::system)?;
    let text = decode_text(&bytes);
    parse_json_sheets(&text)
}

fn extract_embedded_json(html: &str) -> Option<String> {
    let marker = "id=\"resa-data\"";
    let marker_pos = html.find(marker)?;
    let after_marker = &html[marker_pos..];
    let tag_end = after_marker.find('>')?;
    let body_start = marker_pos + tag_end + 1;
    let rest = &html[body_start..];
    let body_end = rest.find("</script>")?;
    Some(rest[..body_end].to_string())
}

fn read_html_sheets(path: &Path) -> Result<Vec<(String, Vec<Vec<String>>)>, CommandError> {
    let bytes = std::fs::read(path).map_err(CommandError::system)?;
    let text = decode_text(&bytes);
    let json = extract_embedded_json(&text).ok_or_else(|| {
        CommandError::validation("file", "در این فایل HTML داده‌ای برای صورت‌جلسه پیدا نشد.")
    })?;
    parse_json_sheets(&json)
}

// --- Exporting the template -------------------------------------------------

fn contact_names_by_id(connection: &Connection) -> Result<HashMap<String, String>, CommandError> {
    let mut statement = connection
        .prepare("SELECT id,name FROM contacts")
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(CommandError::database)?;
    let mut map = HashMap::new();
    for row in rows {
        let (id, name) = row.map_err(CommandError::database)?;
        map.insert(id, name);
    }
    Ok(map)
}

fn contact_ids_by_name(connection: &Connection) -> Result<HashMap<String, String>, CommandError> {
    let mut statement = connection
        .prepare("SELECT id,name FROM contacts")
        .map_err(CommandError::database)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(CommandError::database)?;
    let mut map = HashMap::new();
    for row in rows {
        let (id, name) = row.map_err(CommandError::database)?;
        map.insert(normalize_key(&name), id);
    }
    Ok(map)
}

fn time_range(starts_at: &str, ends_at: &str) -> String {
    let start = starts_at.get(11..16).unwrap_or("");
    let end = ends_at.get(11..16).unwrap_or("");
    if start.is_empty() {
        String::new()
    } else {
        format!("{start} تا {end}")
    }
}

fn attendance_columns(
    meeting: &Meeting,
    contacts: &HashMap<String, String>,
) -> (String, String, String, String) {
    let name_of = |id: &str| contacts.get(id).cloned().unwrap_or_else(|| id.to_owned());
    let mut present = Vec::new();
    let mut absent = Vec::new();
    let mut excused = Vec::new();
    let mut late = Vec::new();
    for attendee in &meeting.attendees {
        let name = name_of(&attendee.contact_id);
        match attendee.attendance.as_str() {
            "absent" => absent.push(name),
            "excused" => excused.push(name),
            "late" => late.push(format!("{name}: {}", attendee.late_minutes)),
            _ => present.push(name),
        }
    }
    (
        present.join("، "),
        absent.join("، "),
        excused.join("، "),
        late.join("، "),
    )
}

pub fn export_template(
    connection: &Connection,
    ids: &[String],
    path: &Path,
) -> Result<MeetingExport, CommandError> {
    let mut meetings = meetings::list(connection)?;
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    if !wanted.is_empty() {
        meetings.retain(|meeting| wanted.contains(meeting.id.as_str()));
        if meetings.is_empty() {
            return Err(CommandError::validation(
                "ids",
                "جلسه‌ای برای ساخت قالب پیدا نشد.",
            ));
        }
    }
    meetings.sort_by(|left, right| {
        left.starts_at
            .cmp(&right.starts_at)
            .then_with(|| left.id.cmp(&right.id))
    });
    let contacts = contact_names_by_id(connection)?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(CommandError::system)?;
        }
    }

    let mut workbook = Workbook::new();
    let header_format = Format::new()
        .set_bold()
        .set_align(FormatAlign::Center)
        .set_text_wrap()
        .set_background_color("#E8ECFF");
    let body_format = Format::new().set_text_wrap();

    {
        let sheet = workbook.add_worksheet();
        sheet.set_name(MEETING_SHEET).map_err(xlsx_error)?;
        sheet.set_right_to_left(true);
        sheet.set_freeze_panes(1, 0).map_err(xlsx_error)?;
        let widths = [
            10.0, 32.0, 12.0, 14.0, 18.0, 20.0, 26.0, 60.0, 30.0, 24.0, 18.0, 22.0, 20.0,
        ];
        for (column, width) in widths.iter().enumerate() {
            sheet
                .set_column_width(column as u16, *width)
                .map_err(xlsx_error)?;
        }
        sheet.set_column_hidden(0).map_err(xlsx_error)?;
        for (column, header) in MEETING_HEADERS.iter().enumerate() {
            sheet
                .write_string_with_format(0, column as u16, *header, &header_format)
                .map_err(xlsx_error)?;
        }
        sheet.set_row_height(0, 28).map_err(xlsx_error)?;
        for (index, meeting) in meetings.iter().enumerate() {
            let row = (index + 1) as u32;
            let (present, absent, excused, late) = attendance_columns(meeting, &contacts);
            let secretary = if meeting.secretary_name.trim().is_empty() {
                meeting.secretary_role.clone()
            } else {
                meeting.secretary_name.clone()
            };
            let cells = [
                meeting.id.clone(),
                meeting.title.clone(),
                jalali_date_string(&meeting.starts_at),
                time_range(&meeting.starts_at, &meeting.ends_at),
                secretary,
                meeting_status_label(&meeting.status).to_owned(),
                meeting.reschedule_note.clone(),
                meeting.minutes.clone(),
                present,
                absent,
                excused,
                late,
                meeting.location.clone(),
            ];
            for (column, value) in cells.iter().enumerate() {
                if value.is_empty() {
                    continue;
                }
                sheet
                    .write_string_with_format(row, column as u16, value, &body_format)
                    .map_err(xlsx_error)?;
            }
            sheet.set_row_height(row, 48).map_err(xlsx_error)?;
        }
        let validation = DataValidation::new()
            .allow_list_strings(MEETING_STATUS_LABELS)
            .map_err(xlsx_error)?
            .ignore_blank(true);
        let last_row = (meetings.len() + 100) as u32;
        sheet
            .add_data_validation(1, 5, last_row, 5, &validation)
            .map_err(xlsx_error)?;
    }

    {
        let sheet = workbook.add_worksheet();
        sheet.set_name(ITEM_SHEET).map_err(xlsx_error)?;
        sheet.set_right_to_left(true);
        sheet.set_freeze_panes(1, 0).map_err(xlsx_error)?;
        let widths = [10.0, 10.0, 30.0, 12.0, 12.0, 44.0, 18.0, 22.0, 12.0, 12.0];
        for (column, width) in widths.iter().enumerate() {
            sheet
                .set_column_width(column as u16, *width)
                .map_err(xlsx_error)?;
        }
        sheet.set_column_hidden(0).map_err(xlsx_error)?;
        sheet.set_column_hidden(1).map_err(xlsx_error)?;
        for (column, header) in ITEM_HEADERS.iter().enumerate() {
            sheet
                .write_string_with_format(0, column as u16, *header, &header_format)
                .map_err(xlsx_error)?;
        }
        sheet.set_row_height(0, 28).map_err(xlsx_error)?;
        let mut row = 1u32;
        for meeting in &meetings {
            let date = jalali_date_string(&meeting.starts_at);
            for item in &meeting.items {
                let status = if item.kind == "agenda" {
                    agenda_status_label(&item.status)
                } else {
                    action_status_label(&item.status)
                };
                let owner = item
                    .owner_contact_id
                    .as_deref()
                    .and_then(|id| contacts.get(id))
                    .cloned()
                    .unwrap_or_default();
                let due = item
                    .due_date
                    .as_deref()
                    .map(|value| jalali_date_string(value))
                    .unwrap_or_default();
                let cells = [
                    meeting.id.clone(),
                    item.id.clone(),
                    meeting.title.clone(),
                    date.clone(),
                    item_kind_label(&item.kind).to_owned(),
                    item.title.clone(),
                    status.to_owned(),
                    owner,
                    due,
                    item.progress.to_string(),
                ];
                for (column, value) in cells.iter().enumerate() {
                    if value.is_empty() {
                        continue;
                    }
                    sheet
                        .write_string_with_format(row, column as u16, value, &body_format)
                        .map_err(xlsx_error)?;
                }
                row += 1;
            }
        }
        let kind_validation = DataValidation::new()
            .allow_list_strings(ITEM_KIND_LABELS)
            .map_err(xlsx_error)?
            .ignore_blank(true);
        let status_validation = DataValidation::new()
            .allow_list_strings(ITEM_STATUS_LABELS)
            .map_err(xlsx_error)?
            .ignore_blank(true);
        let last_row = row + 100;
        sheet
            .add_data_validation(1, 4, last_row, 4, &kind_validation)
            .map_err(xlsx_error)?;
        sheet
            .add_data_validation(1, 6, last_row, 6, &status_validation)
            .map_err(xlsx_error)?;
    }

    {
        let sheet = workbook.add_worksheet();
        sheet.set_name(GUIDE_SHEET).map_err(xlsx_error)?;
        sheet.set_right_to_left(true);
        sheet.set_column_width(0, 120).map_err(xlsx_error)?;
        let title_format = Format::new().set_bold().set_font_size(13);
        let guide_format = Format::new().set_text_wrap();
        for (index, line) in GUIDE_LINES.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            let format = if index == 0 {
                &title_format
            } else {
                &guide_format
            };
            sheet
                .write_string_with_format(index as u32, 0, *line, format)
                .map_err(xlsx_error)?;
        }
    }

    workbook.save(path).map_err(xlsx_error)?;
    let bytes = std::fs::metadata(path).map_err(CommandError::system)?.len();
    Ok(MeetingExport {
        path: path.to_string_lossy().to_string(),
        bytes,
    })
}

// --- Offline HTML minutes form ----------------------------------------------

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Attendance columns for the form: only states that were actually recorded,
/// so an "unknown" attendee is left for the secretary to mark.
fn form_attendance(
    meeting: &Meeting,
    contacts: &HashMap<String, String>,
) -> (String, String, String, String) {
    let name_of = |id: &str| contacts.get(id).cloned().unwrap_or_else(|| id.to_owned());
    let mut present = Vec::new();
    let mut absent = Vec::new();
    let mut excused = Vec::new();
    let mut late = Vec::new();
    for attendee in &meeting.attendees {
        let name = name_of(&attendee.contact_id);
        match attendee.attendance.as_str() {
            "absent" => absent.push(name),
            "excused" => excused.push(name),
            "late" => late.push(format!("{name}: {}", attendee.late_minutes)),
            "present" => present.push(name),
            _ => {}
        }
    }
    (
        present.join("، "),
        absent.join("، "),
        excused.join("، "),
        late.join("، "),
    )
}

pub fn export_minutes_form(
    connection: &Connection,
    ids: &[String],
    path: &Path,
) -> Result<MeetingExport, CommandError> {
    let mut meetings = meetings::list(connection)?;
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    if !wanted.is_empty() {
        meetings.retain(|meeting| wanted.contains(meeting.id.as_str()));
        if meetings.is_empty() {
            return Err(CommandError::validation(
                "ids",
                "جلسه‌ای برای ساخت فرم پیدا نشد.",
            ));
        }
    }
    meetings.sort_by(|left, right| {
        left.starts_at
            .cmp(&right.starts_at)
            .then_with(|| left.id.cmp(&right.id))
    });
    let contacts = contact_names_by_id(connection)?;
    let mut contact_list: Vec<String> = contacts.values().cloned().collect();
    contact_list.sort();
    contact_list.dedup();

    let mut meeting_values = Vec::new();
    let mut item_values = Vec::new();
    for meeting in &meetings {
        let (present, absent, excused, late) = form_attendance(meeting, &contacts);
        let attendee_names: Vec<String> = meeting
            .attendees
            .iter()
            .map(|attendee| {
                contacts
                    .get(&attendee.contact_id)
                    .cloned()
                    .unwrap_or_else(|| attendee.contact_id.clone())
            })
            .collect();
        let secretary = if meeting.secretary_name.trim().is_empty() {
            meeting.secretary_role.clone()
        } else {
            meeting.secretary_name.clone()
        };
        let start_time = meeting.starts_at.get(11..16).unwrap_or("").to_owned();
        let end_time = meeting.ends_at.get(11..16).unwrap_or("").to_owned();
        meeting_values.push(serde_json::json!({
            "id": meeting.id,
            "title": meeting.title,
            "date": jalali_date_string(&meeting.starts_at),
            "time": time_range(&meeting.starts_at, &meeting.ends_at),
            "startTime": start_time,
            "endTime": end_time,
            "location": meeting.location,
            "secretary": secretary,
            "agenda": meeting.agenda,
            "status": meeting.status,
            "delayReason": meeting.reschedule_note,
            "minutes": meeting.minutes,
            "present": present,
            "absent": absent,
            "excused": excused,
            "late": late,
            "attendeeNames": attendee_names,
        }));
        for item in &meeting.items {
            let owner = item
                .owner_contact_id
                .as_deref()
                .and_then(|id| contacts.get(id))
                .cloned()
                .unwrap_or_default();
            let due = item
                .due_date
                .as_deref()
                .map(jalali_date_string)
                .unwrap_or_default();
            item_values.push(serde_json::json!({
                "meetingId": meeting.id,
                "id": item.id,
                "kind": item.kind,
                "title": item.title,
                "status": item.status,
                "owner": owner,
                "due": due,
                "progress": item.progress,
            }));
        }
    }
    let data = serde_json::json!({
        "format": "resa-meeting-minutes",
        "version": 1,
        "meetings": meeting_values,
        "items": item_values,
        "contacts": contact_list,
    });
    let title = if meetings.len() == 1 {
        format!("صورت‌جلسه — {}", meetings[0].title)
    } else {
        "صورت‌جلسه‌ساز — RESA".to_owned()
    };
    write_minutes_maker(path, &data, &title)
}

fn write_minutes_maker(
    path: &Path,
    data: &serde_json::Value,
    title: &str,
) -> Result<MeetingExport, CommandError> {
    let data_json = serde_json::to_string(data)
        .map_err(|error| CommandError::validation("file", format!("ساخت فرم ممکن نشد: {error}")))?
        .replace("</", "<\\/");
    let html = MINUTES_FORM_HTML
        .replace("__RESA_TITLE__", &html_escape(title))
        .replace("__RESA_DATA__", &data_json);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(CommandError::system)?;
        }
    }
    std::fs::write(path, html.as_bytes()).map_err(CommandError::system)?;
    let bytes = std::fs::metadata(path).map_err(CommandError::system)?.len();
    Ok(MeetingExport {
        path: path.to_string_lossy().to_string(),
        bytes,
    })
}

/// The blank, reusable "minutes maker" file: no meetings pre-filled, just the
/// form and the phone-book names, ready to send to any secretary.
pub fn export_minutes_blank(
    connection: &Connection,
    path: &Path,
) -> Result<MeetingExport, CommandError> {
    let contacts = contact_names_by_id(connection)?;
    let mut contact_list: Vec<String> = contacts.values().cloned().collect();
    contact_list.sort();
    contact_list.dedup();
    let data = serde_json::json!({
        "format": "resa-meeting-minutes",
        "version": 1,
        "meetings": [],
        "items": [],
        "contacts": contact_list,
    });
    write_minutes_maker(path, &data, "صورت‌جلسه‌ساز — RESA")
}

const MINUTES_FORM_HTML: &str = r##"<!doctype html>
<html lang="fa" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__RESA_TITLE__</title>
<style>
  :root { --ink:#1f2937; --muted:#6b7280; --line:#e5e7eb; --bg:#f6f7fb; --card:#ffffff; --accent:#4f46e5; --accent-ink:#ffffff; --ok:#0f9d58; --warn:#c2870a; --bad:#d93025; }
  * { box-sizing: border-box; }
  body { margin:0; background:var(--bg); color:var(--ink); font-family: Vazirmatn, "Segoe UI", Tahoma, sans-serif; line-height:1.7; }
  header.top { position:sticky; top:0; z-index:5; display:flex; flex-wrap:wrap; gap:10px; align-items:center; padding:14px 22px; background:var(--card); border-bottom:1px solid var(--line); box-shadow:0 2px 10px rgba(15,23,42,.05); }
  header.top h1 { margin:0 12px 0 0; font-size:19px; }
  header.top .hint { margin:0; color:var(--muted); font-size:12.5px; flex:1 1 240px; }
  .toolbar { display:flex; flex-wrap:wrap; gap:8px; align-items:center; }
  button { font-family:inherit; cursor:pointer; border-radius:10px; border:1px solid var(--line); background:var(--card); color:var(--ink); padding:8px 14px; font-size:14px; }
  button.primary { background:var(--accent); border-color:var(--accent); color:var(--accent-ink); font-weight:700; }
  button.ghost { padding:5px 10px; font-size:13px; }
  button.danger { color:var(--bad); border-color:#f3c6c2; }
  .saved { color:var(--ok); font-size:12.5px; }
  main { max-width: 1060px; margin: 0 auto; padding: 20px; display:flex; flex-direction:column; gap:20px; }
  .card { background:var(--card); border:1px solid var(--line); border-radius:16px; padding:18px 20px; box-shadow:0 4px 18px rgba(15,23,42,.04); }
  .card-head { display:flex; align-items:center; gap:10px; margin-bottom:10px; }
  .card-head input.title { flex:1; font-size:17px; font-weight:700; }
  .grid { display:grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap:10px; }
  label.field { display:flex; flex-direction:column; gap:4px; font-size:12.5px; color:var(--muted); }
  label.field > span { font-weight:600; color:var(--ink); }
  input, select, textarea { font-family:inherit; font-size:14px; color:var(--ink); padding:8px 10px; border:1px solid var(--line); border-radius:10px; background:#fff; width:100%; }
  textarea { resize:vertical; line-height:1.8; }
  textarea.minutes { min-height:150px; }
  textarea.agenda { min-height:64px; }
  .section-title { margin:16px 0 8px; font-size:14px; font-weight:700; }
  .items { display:flex; flex-direction:column; gap:8px; }
  .item { display:grid; grid-template-columns: 100px minmax(160px, 1fr) 140px 150px 110px 84px 34px; gap:6px; align-items:end; padding:8px; border:1px solid var(--line); border-radius:12px; background:#fbfbfe; }
  .item label { font-size:11px; color:var(--muted); display:flex; flex-direction:column; gap:3px; }
  .item .rm { height:36px; }
  .add-row { margin-top:8px; }
  #print { display:none; }
  @media (max-width: 880px) { .item { grid-template-columns: 1fr 1fr; } }
  @media print {
    header.top, main#app { display:none !important; }
    #print { display:block !important; }
    body { background:#fff; }
  }
  #print .p-meeting { border:1px solid #ccc; border-radius:8px; padding:16px; margin-bottom:16px; page-break-inside:avoid; }
  #print h1 { font-size:19px; margin:0 0 6px; }
  #print .p-meta { color:#444; font-size:13px; margin:0 0 8px; }
  #print table { width:100%; border-collapse:collapse; font-size:13px; margin-top:6px; }
  #print th, #print td { border:1px solid #ccc; padding:6px 8px; text-align:right; }
  #print .p-minutes { margin:8px 0; white-space:pre-wrap; }
</style>
</head>
<body>
<header class="top">
  <h1>صورتجلسه‌ساز</h1>
  <p class="hint">اطلاعات جلسه و بندها را وارد کنید. «ذخیره فایل» یک فایل HTML می‌سازد که هم آرشیو و چاپ شماست و هم بعداً با همان قابل ویرایش است و برای برنامهٔ اصلی قابل ایمپورت.</p>
  <div class="toolbar">
    <button id="add-meeting" type="button">+ افزودن جلسه</button>
    <button id="save" type="button" class="primary">ذخیره فایل</button>
    <button id="print" type="button">چاپ</button>
    <button id="load" type="button">باز کردن فایل</button>
    <input id="load-input" type="file" accept=".html,.htm,.json" hidden>
    <span id="saved" class="saved"></span>
  </div>
</header>
<main id="app"></main>
<div id="print"></div>
<datalist id="contacts"></datalist>
<script type="application/json" id="resa-data">__RESA_DATA__</script>
<script>
(function () {
  var data = {};
  try { data = JSON.parse(document.getElementById('resa-data').textContent || '{}'); } catch (e) { data = {}; }
  var contacts = data.contacts || [];
  var MEETING_STATUS = [['planned', 'برنامه‌ریزی‌شده'], ['held', 'برگزارشده'], ['held_late', 'با تأخیر برگزار شد'], ['cancelled', 'لغوشده']];
  var KIND = [['agenda', 'دستور کار'], ['followup', 'مصوبه']];
  var AGENDA_STATUS = [['open', 'مطرح نشده'], ['discussed', 'مطرح شد'], ['suspended', 'معلق'], ['deferred', 'موکول به جلسهٔ بعد'], ['dropped', 'حذف شد'], ['decided', 'مصوبه شد']];
  var ACTION_STATUS = [['open', 'باز'], ['in_progress', 'در جریان'], ['done', 'انجام شد'], ['cancelled', 'لغو شد']];
  var app = document.getElementById('app');
  var savedLabel = document.getElementById('saved');
  var cards = [];

  function el(tag, attrs, children) {
    var node = document.createElement(tag);
    if (attrs) Object.keys(attrs).forEach(function (key) {
      if (key === 'text') node.textContent = attrs[key];
      else if (key.indexOf('on') === 0) node.addEventListener(key.slice(2), attrs[key]);
      else if (attrs[key] !== null && attrs[key] !== undefined) node.setAttribute(key, attrs[key]);
    });
    (children || []).forEach(function (child) { if (child) node.appendChild(child); });
    return node;
  }
  function fillOptions(select, list, selected) {
    select.innerHTML = '';
    list.forEach(function (pair) {
      var option = document.createElement('option');
      option.value = pair[0];
      option.textContent = pair[1];
      if (pair[0] === selected) option.selected = true;
      select.appendChild(option);
    });
  }
  function statusList(kind) { return kind === 'agenda' ? AGENDA_STATUS : ACTION_STATUS; }
  function labelOf(list, value) {
    for (var i = 0; i < list.length; i++) { if (list[i][0] === value) return list[i][1]; }
    return value || '';
  }
  function esc(text) {
    return String(text === null || text === undefined ? '' : text)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }
  function newId() {
    return 'm-' + Date.now().toString(36) + '-' + Math.floor(Math.random() * 1e6).toString(36);
  }
  function refreshContacts() {
    var datalist = document.getElementById('contacts');
    datalist.innerHTML = '';
    contacts.forEach(function (name) {
      var option = document.createElement('option');
      option.value = name;
      datalist.appendChild(option);
    });
  }

  function itemRow(meetingId, item) {
    var kindSelect = el('select', {});
    fillOptions(kindSelect, KIND, item.kind || 'agenda');
    var statusSelect = el('select', {});
    fillOptions(statusSelect, statusList(item.kind || 'agenda'), item.status || 'open');
    kindSelect.addEventListener('change', function () {
      fillOptions(statusSelect, statusList(kindSelect.value), 'open');
    });
    var title = el('input', { type: 'text', value: item.title || '', placeholder: 'عنوان بند' });
    var owner = el('input', { type: 'text', value: item.owner || '', placeholder: 'نام مسئول', list: 'contacts' });
    var due = el('input', { type: 'text', value: item.due || '', placeholder: '1405/10/01' });
    var progress = el('input', { type: 'number', min: '0', max: '100', value: String(item.progress === null || item.progress === undefined ? 0 : item.progress) });
    var remove = el('button', { type: 'button', class: 'ghost danger rm', text: '×', title: 'حذف بند' });
    var row = el('div', { class: 'item' }, [
      el('label', { text: 'نوع' }, [kindSelect]),
      el('label', { text: 'عنوان' }, [title]),
      el('label', { text: 'وضعیت' }, [statusSelect]),
      el('label', { text: 'مسئول اقدام' }, [owner]),
      el('label', { text: 'مهلت' }, [due]),
      el('label', { text: 'پیشرفت٪' }, [progress]),
      remove
    ]);
    row._read = function () {
      return {
        meetingId: meetingId,
        id: item.id || '',
        kind: kindSelect.value,
        title: title.value.trim(),
        status: statusSelect.value,
        owner: owner.value.trim(),
        due: due.value.trim(),
        progress: Number(progress.value) || 0
      };
    };
    remove.addEventListener('click', function () { row.remove(); });
    return row;
  }

  function meetingCard(meeting) {
    if (!meeting.id) meeting.id = newId();
    var meetingId = meeting.id;

    var titleInput = el('input', { type: 'text', class: 'title', value: meeting.title || '', placeholder: 'موضوع جلسه' });
    var removeMeeting = el('button', { type: 'button', class: 'ghost danger', text: 'حذف جلسه' });
    var head = el('div', { class: 'card-head' }, [titleInput, removeMeeting]);

    var date = el('input', { type: 'text', value: meeting.date || '', placeholder: '1405/09/25' });
    var startTime = el('input', { type: 'text', value: meeting.startTime || '', placeholder: '06:30' });
    var endTime = el('input', { type: 'text', value: meeting.endTime || '', placeholder: '07:30' });
    var location = el('input', { type: 'text', value: meeting.location || '', placeholder: 'اتاق جلسات' });
    var secretary = el('input', { type: 'text', value: meeting.secretary || '', placeholder: 'نام دبیر' });
    var statusSelect = el('select', {});
    fillOptions(statusSelect, MEETING_STATUS, meeting.status || 'held');
    var delay = el('input', { type: 'text', value: meeting.delayReason || '', placeholder: 'در صورت تأخیر یا جابه‌جایی' });

    var metaGrid = el('div', { class: 'grid' }, [
      el('label', { class: 'field' }, [el('span', { text: 'تاریخ' }), date]),
      el('label', { class: 'field' }, [el('span', { text: 'ساعت شروع' }), startTime]),
      el('label', { class: 'field' }, [el('span', { text: 'ساعت پایان' }), endTime]),
      el('label', { class: 'field' }, [el('span', { text: 'مکان' }), location]),
      el('label', { class: 'field' }, [el('span', { text: 'دبیر' }), secretary]),
      el('label', { class: 'field' }, [el('span', { text: 'وضعیت جلسه' }), statusSelect])
    ]);

    var agenda = el('textarea', { class: 'agenda', placeholder: 'دستور کار جلسه…' });
    agenda.value = meeting.agenda || '';
    var minutes = el('textarea', { class: 'minutes', placeholder: 'متن صورت‌جلسه…' });
    minutes.value = meeting.minutes || '';

    var present = el('input', { type: 'text', value: meeting.present || '', list: 'contacts', placeholder: 'نام‌ها با ، جدا شوند' });
    var absent = el('input', { type: 'text', value: meeting.absent || '', list: 'contacts' });
    var excused = el('input', { type: 'text', value: meeting.excused || '', list: 'contacts' });
    var late = el('input', { type: 'text', value: meeting.late || '', placeholder: 'نام: دقیقه' });
    var attendanceGrid = el('div', { class: 'grid' }, [
      el('label', { class: 'field' }, [el('span', { text: 'حاضران' }), present]),
      el('label', { class: 'field' }, [el('span', { text: 'غایبان' }), absent]),
      el('label', { class: 'field' }, [el('span', { text: 'معذوران' }), excused]),
      el('label', { class: 'field' }, [el('span', { text: 'تأخیر (نام: دقیقه)' }), late])
    ]);

    var itemsWrap = el('div', { class: 'items' });
    var rows = [];
    (meeting.items || []).forEach(function (it) {
      var row = itemRow(meetingId, it);
      rows.push(row);
      itemsWrap.appendChild(row);
    });
    var addItem = el('button', { type: 'button', class: 'add-row ghost', text: '+ افزودن بند' });
    addItem.addEventListener('click', function () {
      var row = itemRow(meetingId, { kind: 'agenda', status: 'open', title: '', owner: '', due: '', progress: 0 });
      rows.push(row);
      itemsWrap.insertBefore(row, addItem);
    });
    itemsWrap.appendChild(addItem);

    var card = el('section', { class: 'card' }, [
      head,
      metaGrid,
      el('div', { class: 'grid' }, [el('label', { class: 'field' }, [el('span', { text: 'دلیل تأخیر / جابه‌جایی' }), delay])]),
      el('div', { class: 'section-title', text: 'دستور کار' }), agenda,
      el('div', { class: 'section-title', text: 'صورت‌جلسه' }), minutes,
      el('div', { class: 'section-title', text: 'حضور و غیاب' }), attendanceGrid,
      el('div', { class: 'section-title', text: 'بندهای دستور کار و مصوبات' }), itemsWrap
    ]);

    removeMeeting.addEventListener('click', function () {
      card.remove();
      cards = cards.filter(function (entry) { return entry.node !== card; });
    });

    card._read = function () {
      var outItems = [];
      rows.forEach(function (row) {
        var value = row._read();
        if (value.title || value.id) outItems.push(value);
      });
      return {
        meeting: {
          id: meetingId,
          title: titleInput.value.trim(),
          date: date.value.trim(),
          startTime: startTime.value.trim(),
          endTime: endTime.value.trim(),
          location: location.value.trim(),
          secretary: secretary.value.trim(),
          status: statusSelect.value,
          delayReason: delay.value.trim(),
          agenda: agenda.value,
          minutes: minutes.value,
          present: present.value.trim(),
          absent: absent.value.trim(),
          excused: excused.value.trim(),
          late: late.value.trim()
        },
        items: outItems
      };
    };
    return { node: card, read: card._read };
  }

  function blankMeeting() {
    return { id: newId(), title: '', date: '', startTime: '', endTime: '', location: '', secretary: '', status: 'held', delayReason: '', agenda: '', minutes: '', present: '', absent: '', excused: '', late: '' };
  }

  function addCard(meeting) {
    meeting.items = (data.items || []).filter(function (it) { return it.meetingId === meeting.id; });
    var entry = meetingCard(meeting);
    cards.push(entry);
    app.appendChild(entry.node);
  }

  function renderAll() {
    app.innerHTML = '';
    cards = [];
    var list = (data.meetings && data.meetings.length) ? data.meetings : [blankMeeting()];
    list.forEach(addCard);
  }

  function collect() {
    var meetings = [];
    var items = [];
    cards.forEach(function (entry) {
      var read = entry.read();
      var m = read.meeting;
      var hasContent = m.title || m.minutes.trim() || m.agenda.trim() || m.present || m.absent || read.items.length > 0;
      if (!hasContent) return;
      if (!m.title) m.title = 'صورت‌جلسه';
      meetings.push(m);
      items = items.concat(read.items);
    });
    return { format: 'resa-meeting-minutes', version: 1, exportedAt: new Date().toISOString(), meetings: meetings, items: items, contacts: contacts };
  }

  function serialize(payload) {
    var clone = document.documentElement.cloneNode(true);
    var dataEl = clone.querySelector('#resa-data');
    if (dataEl) dataEl.textContent = JSON.stringify(payload).replace(/</g, '\\u003c');
    var appEl = clone.querySelector('#app');
    if (appEl) appEl.innerHTML = '';
    var printEl = clone.querySelector('#print');
    if (printEl) printEl.innerHTML = '';
    return '<!doctype html>\n' + clone.outerHTML;
  }

  function download() {
    var payload = collect();
    if (!payload.meetings.length) {
      savedLabel.textContent = 'هنوز چیزی برای ذخیره وارد نشده است.';
      return;
    }
    var html = serialize(payload);
    var blob = new Blob([html], { type: 'text/html;charset=utf-8' });
    var url = URL.createObjectURL(blob);
    var link = document.createElement('a');
    link.href = url;
    var stamp = (payload.meetings[0].date || 'resa').replace(/[\/\\\s:]/g, '-');
    link.download = 'minutes-' + stamp + '.html';
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
    savedLabel.textContent = 'فایل ذخیره شد: ' + link.download;
  }

  function buildPrint() {
    var payload = collect();
    var root = document.getElementById('print');
    var html = '';
    payload.meetings.forEach(function (m) {
      var items = payload.items.filter(function (it) { return it.meetingId === m.id; });
      html += '<article class="p-meeting">';
      html += '<h1>' + esc(m.title) + '</h1>';
      var meta = [];
      if (m.date) meta.push(m.date);
      if (m.startTime || m.endTime) meta.push((m.startTime || '') + (m.endTime ? '–' + m.endTime : ''));
      if (m.location) meta.push(m.location);
      if (m.secretary) meta.push('دبیر: ' + m.secretary);
      meta.push('وضعیت: ' + labelOf(MEETING_STATUS, m.status));
      html += '<p class="p-meta">' + esc(meta.join(' · ')) + '</p>';
      if (m.agenda) html += '<p><b>دستور کار:</b> ' + esc(m.agenda).replace(/\n/g, '<br>') + '</p>';
      if (m.minutes) html += '<div class="p-minutes"><b>صورت‌جلسه:</b><br>' + esc(m.minutes).replace(/\n/g, '<br>') + '</div>';
      var att = [];
      if (m.present) att.push('حاضر: ' + m.present);
      if (m.late) att.push('با تأخیر: ' + m.late);
      if (m.absent) att.push('غایب: ' + m.absent);
      if (m.excused) att.push('معذور: ' + m.excused);
      if (att.length) html += '<p>' + esc(att.join(' · ')) + '</p>';
      if (items.length) {
        html += '<table><thead><tr><th>نوع</th><th>عنوان</th><th>وضعیت</th><th>مسئول</th><th>مهلت</th><th>پیشرفت</th></tr></thead><tbody>';
        items.forEach(function (it) {
          var statusText = it.kind === 'agenda' ? labelOf(AGENDA_STATUS, it.status) : labelOf(ACTION_STATUS, it.status);
          html += '<tr><td>' + esc(it.kind === 'agenda' ? 'دستور کار' : 'مصوبه') + '</td><td>' + esc(it.title) + '</td><td>' + esc(statusText) + '</td><td>' + esc(it.owner || '—') + '</td><td>' + esc(it.due || '—') + '</td><td>' + (Number(it.progress) || 0) + '٪</td></tr>';
        });
        html += '</tbody></table>';
      }
      html += '</article>';
    });
    root.innerHTML = html || '<p>موردی برای چاپ نیست.</p>';
  }

  document.getElementById('add-meeting').addEventListener('click', function () { addCard(blankMeeting()); });
  document.getElementById('save').addEventListener('click', download);
  document.getElementById('print').addEventListener('click', function () { buildPrint(); window.print(); });

  var loadInput = document.getElementById('load-input');
  document.getElementById('load').addEventListener('click', function () { loadInput.click(); });
  loadInput.addEventListener('change', function () {
    var file = loadInput.files && loadInput.files[0];
    if (!file) return;
    var reader = new FileReader();
    reader.onload = function () {
      var loaded = String(reader.result || '');
      var payload = null;
      try {
        if (loaded.replace(/^\s+/, '').charAt(0) === '{') {
          payload = JSON.parse(loaded);
        } else {
          var match = loaded.match(/id="resa-data"[^>]*>([\s\S]*?)<\/script>/);
          if (match) payload = JSON.parse(match[1]);
        }
      } catch (e) { payload = null; }
      if (!payload) { alert('این فایل قابل خواندن نبود.'); return; }
      data = payload;
      contacts = payload.contacts || contacts;
      refreshContacts();
      renderAll();
      savedLabel.textContent = 'فایل باز شد.';
      loadInput.value = '';
    };
    reader.readAsText(file, 'utf-8');
  });

  refreshContacts();
  renderAll();
})();
</script>
</body>
</html>"##;

// --- Weekly HTML report -----------------------------------------------------

fn is_overdue_followup(item: &MeetingItem, today: &str) -> bool {
    item.kind == "followup"
        && matches!(item.status.as_str(), "open" | "in_progress")
        && item.due_date.as_deref().is_some_and(|due| due < today)
}

fn owner_display(owner_contact_id: Option<&str>, contacts: &HashMap<String, String>) -> String {
    owner_contact_id
        .and_then(|id| contacts.get(id))
        .cloned()
        .unwrap_or_else(|| "بدون مسئول".to_owned())
}

fn attendance_lists(
    meeting: &Meeting,
    contacts: &HashMap<String, String>,
) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let mut present = Vec::new();
    let mut late = Vec::new();
    let mut absent = Vec::new();
    let mut excused = Vec::new();
    for attendee in &meeting.attendees {
        let name = contacts
            .get(&attendee.contact_id)
            .cloned()
            .unwrap_or_else(|| attendee.contact_id.clone());
        match attendee.attendance.as_str() {
            "present" => present.push(name),
            "late" => late.push(format!("{name} ({} دقیقه)", attendee.late_minutes)),
            "absent" => absent.push(name),
            "excused" => excused.push(name),
            _ => {}
        }
    }
    (present, late, absent, excused)
}

struct OwnerStat {
    name: String,
    total: i64,
    done: i64,
    open: i64,
    overdue: i64,
}

pub fn export_report_html(
    connection: &Connection,
    path: &Path,
    from: &str,
    to: &str,
) -> Result<MeetingExport, CommandError> {
    let from_date = NaiveDate::parse_from_str(from.trim(), "%Y-%m-%d")
        .map_err(|_| CommandError::validation("from", "تاریخ شروع معتبر نیست."))?;
    let to_date = NaiveDate::parse_from_str(to.trim(), "%Y-%m-%d")
        .map_err(|_| CommandError::validation("to", "تاریخ پایان معتبر نیست."))?;
    let (from_date, to_date) = if from_date <= to_date {
        (from_date, to_date)
    } else {
        (to_date, from_date)
    };
    let from_iso = from_date.format("%Y-%m-%d").to_string();
    let to_iso = to_date.format("%Y-%m-%d").to_string();
    let today_date = chrono::Local::now().date_naive();
    let today = today_date.format("%Y-%m-%d").to_string();

    let contacts = contact_names_by_id(connection)?;
    let mut meetings = meetings::list(connection)?;
    meetings.sort_by(|left, right| {
        left.starts_at
            .cmp(&right.starts_at)
            .then_with(|| left.id.cmp(&right.id))
    });
    let in_range = |meeting: &Meeting| -> bool {
        let day = meeting.starts_at.get(0..10).unwrap_or("");
        day >= from_iso.as_str() && day <= to_iso.as_str()
    };

    // Overdue follow-ups across every meeting.
    let mut overdue: Vec<(String, String, String, String, String, i64, i64)> = Vec::new();
    for meeting in &meetings {
        for item in &meeting.items {
            if !is_overdue_followup(item, &today) {
                continue;
            }
            let due = item.due_date.clone().unwrap_or_default();
            let days_late = NaiveDate::parse_from_str(&due, "%Y-%m-%d")
                .ok()
                .map(|due_date| (today_date - due_date).num_days())
                .unwrap_or(0);
            overdue.push((
                meeting.title.clone(),
                item.title.clone(),
                owner_display(item.owner_contact_id.as_deref(), &contacts),
                due,
                item.status.clone(),
                item.progress,
                days_late,
            ));
        }
    }
    overdue.sort_by(|left, right| right.6.cmp(&left.6).then_with(|| left.1.cmp(&right.1)));

    // Per-owner roll-up: follow-ups of meetings in range plus overdue ones.
    let mut seen: HashSet<String> = HashSet::new();
    let mut owner_rows: Vec<(String, String, bool)> = Vec::new();
    for meeting in &meetings {
        let ranged = in_range(meeting);
        for item in &meeting.items {
            if item.kind != "followup" {
                continue;
            }
            let is_overdue = is_overdue_followup(item, &today);
            if !ranged && !is_overdue {
                continue;
            }
            if !seen.insert(item.id.clone()) {
                continue;
            }
            owner_rows.push((
                owner_display(item.owner_contact_id.as_deref(), &contacts),
                item.status.clone(),
                is_overdue,
            ));
        }
    }
    let mut stats: HashMap<String, OwnerStat> = HashMap::new();
    for (owner, status, is_overdue) in &owner_rows {
        let entry = stats.entry(owner.clone()).or_insert_with(|| OwnerStat {
            name: owner.clone(),
            total: 0,
            done: 0,
            open: 0,
            overdue: 0,
        });
        entry.total += 1;
        match status.as_str() {
            "done" => entry.done += 1,
            "cancelled" => {}
            _ => entry.open += 1,
        }
        if *is_overdue {
            entry.overdue += 1;
        }
    }
    let mut owner_stats: Vec<OwnerStat> = stats.into_values().collect();
    owner_stats.sort_by(|left, right| {
        right
            .overdue
            .cmp(&left.overdue)
            .then_with(|| right.total.cmp(&left.total))
            .then_with(|| left.name.cmp(&right.name))
    });

    let period: Vec<&Meeting> = meetings
        .iter()
        .filter(|meeting| in_range(meeting))
        .collect();
    let held = period
        .iter()
        .filter(|meeting| matches!(meeting.status.as_str(), "held" | "held_late"))
        .count();
    let cancelled = period
        .iter()
        .filter(|meeting| meeting.status == "cancelled")
        .count();
    let mut attendance_present = 0i64;
    let mut attendance_late = 0i64;
    let mut attendance_absent = 0i64;
    let mut attendance_total = 0i64;
    for meeting in &period {
        attendance_total += meeting.attendees.len() as i64;
        for attendee in &meeting.attendees {
            match attendee.attendance.as_str() {
                "present" => attendance_present += 1,
                "late" => attendance_late += 1,
                "absent" | "excused" => attendance_absent += 1,
                _ => {}
            }
        }
    }
    let actions_total = owner_rows.len() as i64;
    let actions_done = owner_rows.iter().filter(|row| row.1 == "done").count() as i64;
    let actions_open = owner_rows
        .iter()
        .filter(|row| matches!(row.1.as_str(), "open" | "in_progress"))
        .count() as i64;
    let actions_overdue = owner_rows.iter().filter(|row| row.2).count() as i64;

    let mut body = String::new();
    body.push_str("<section class=\"cards\">");
    body.push_str(&format!(
        "<div class=\"stat\"><span>جلسات بازه</span><b>{}</b><small>برگزارشده {} · لغوشده {}</small></div>",
        period.len(),
        held,
        cancelled
    ));
    body.push_str(&format!(
        "<div class=\"stat\"><span>مصوبات / اقدامات</span><b>{}</b></div>",
        actions_total
    ));
    body.push_str(&format!(
        "<div class=\"stat ok\"><span>انجام‌شده</span><b>{}</b></div>",
        actions_done
    ));
    body.push_str(&format!(
        "<div class=\"stat warn\"><span>در جریان / باز</span><b>{}</b></div>",
        actions_open
    ));
    body.push_str(&format!(
        "<div class=\"stat bad\"><span>عقب‌افتاده</span><b>{}</b></div>",
        actions_overdue
    ));
    body.push_str(&format!(
        "<div class=\"stat\"><span>حضور</span><b>{} از {}</b><small>با تأخیر {} · غایب {}</small></div>",
        attendance_present + attendance_late,
        attendance_total,
        attendance_late,
        attendance_absent
    ));
    body.push_str("</section>");

    body.push_str(&format!(
        "<section class=\"block\"><h2>مصوبات عقب‌افتاده <span class=\"count\">{}</span></h2>",
        overdue.len()
    ));
    if overdue.is_empty() {
        body.push_str("<p class=\"empty\">مصوبهٔ عقب‌افتاده‌ای نیست.</p>");
    } else {
        body.push_str("<table><thead><tr><th>جلسه</th><th>عنوان</th><th>مسئول</th><th>مهلت</th><th>وضعیت</th><th>پیشرفت</th><th>تأخیر</th></tr></thead><tbody>");
        for (meeting_title, title, owner, due, status, progress, days_late) in &overdue {
            body.push_str(&format!(
                "<tr class=\"overdue\"><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}٪</td><td>{} روز</td></tr>",
                html_escape(meeting_title),
                html_escape(title),
                html_escape(owner),
                html_escape(&jalali_date_string(due)),
                html_escape(action_status_label(status)),
                progress,
                days_late
            ));
        }
        body.push_str("</tbody></table>");
    }
    body.push_str("</section>");

    body.push_str("<section class=\"block\"><h2>وضعیت به تفکیک مسئول</h2>");
    if owner_stats.is_empty() {
        body.push_str("<p class=\"empty\">مصوبه‌ای در این بازه نیست.</p>");
    } else {
        body.push_str("<table><thead><tr><th>مسئول</th><th>کل</th><th>انجام‌شده</th><th>در جریان / باز</th><th>عقب‌افتاده</th></tr></thead><tbody>");
        for stat in &owner_stats {
            body.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td{}>{}</td></tr>",
                html_escape(&stat.name),
                stat.total,
                stat.done,
                stat.open,
                if stat.overdue > 0 {
                    " class=\"bad\""
                } else {
                    ""
                },
                stat.overdue
            ));
        }
        body.push_str("</tbody></table>");
    }
    body.push_str("</section>");

    body.push_str("<section class=\"block\"><h2>جلسات بازه</h2>");
    if period.is_empty() {
        body.push_str("<p class=\"empty\">در این بازه جلسه‌ای ثبت نشده است.</p>");
    }
    for meeting in &period {
        let (present, late, absent, excused) = attendance_lists(meeting, &contacts);
        let badge = match meeting.status.as_str() {
            "held" => "ok",
            "held_late" => "warn",
            "cancelled" => "muted",
            _ => "info",
        };
        body.push_str("<article class=\"meeting\">");
        body.push_str(&format!(
            "<div class=\"meeting-head\"><h3>{}</h3><span class=\"badge {}\">{}</span></div>",
            html_escape(&meeting.title),
            badge,
            html_escape(meeting_status_label(&meeting.status))
        ));
        let secretary = if meeting.secretary_name.trim().is_empty() {
            meeting.secretary_role.clone()
        } else {
            meeting.secretary_name.clone()
        };
        let secretary_text = if secretary.trim().is_empty() {
            "—".to_owned()
        } else {
            secretary
        };
        body.push_str(&format!(
            "<div class=\"meeting-meta\">{} · {} · دبیر: {}</div>",
            html_escape(&jalali_date_string(&meeting.starts_at)),
            html_escape(&time_range(&meeting.starts_at, &meeting.ends_at)),
            html_escape(&secretary_text)
        ));
        let mut attendance_bits: Vec<String> = Vec::new();
        if !present.is_empty() {
            attendance_bits.push(format!("حاضر: {}", html_escape(&present.join("، "))));
        }
        if !late.is_empty() {
            attendance_bits.push(format!("با تأخیر: {}", html_escape(&late.join("، "))));
        }
        if !absent.is_empty() {
            attendance_bits.push(format!("غایب: {}", html_escape(&absent.join("، "))));
        }
        if !excused.is_empty() {
            attendance_bits.push(format!("معذور: {}", html_escape(&excused.join("، "))));
        }
        if !attendance_bits.is_empty() {
            body.push_str(&format!(
                "<div class=\"attendance\">{}</div>",
                attendance_bits.join(" · ")
            ));
        }
        if !meeting.minutes.trim().is_empty() {
            body.push_str(&format!(
                "<div class=\"minutes\"><b>صورت‌جلسه:</b><div>{}</div></div>",
                html_escape(&meeting.minutes).replace('\n', "<br>")
            ));
        }
        if !meeting.items.is_empty() {
            body.push_str("<table class=\"items\"><thead><tr><th>نوع</th><th>عنوان</th><th>وضعیت</th><th>مسئول</th><th>مهلت</th><th>پیشرفت</th></tr></thead><tbody>");
            for item in &meeting.items {
                let status_label = if item.kind == "agenda" {
                    agenda_status_label(&item.status)
                } else {
                    action_status_label(&item.status)
                };
                let owner = item
                    .owner_contact_id
                    .as_deref()
                    .and_then(|id| contacts.get(id))
                    .cloned()
                    .unwrap_or_default();
                let owner_text = if owner.is_empty() {
                    "—".to_owned()
                } else {
                    owner
                };
                let due = item
                    .due_date
                    .as_deref()
                    .map(jalali_date_string)
                    .unwrap_or_default();
                let due_text = if due.is_empty() {
                    "—".to_owned()
                } else {
                    due
                };
                let is_overdue = is_overdue_followup(item, &today);
                body.push_str(&format!(
                    "<tr{}><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}٪</td></tr>",
                    if is_overdue { " class=\"overdue\"" } else { "" },
                    html_escape(item_kind_label(&item.kind)),
                    html_escape(&item.title),
                    html_escape(status_label),
                    html_escape(&owner_text),
                    html_escape(&due_text),
                    item.progress
                ));
            }
            body.push_str("</tbody></table>");
        }
        body.push_str("</article>");
    }
    body.push_str("</section>");

    let range_label = format!(
        "{} تا {}",
        jalali_date_string(&from_iso),
        jalali_date_string(&to_iso)
    );
    let generated = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    let html = REPORT_HTML
        .replace("__RESA_TITLE__", "گزارش هفتگی جلسات و مصوبات")
        .replace("__RESA_RANGE__", &html_escape(&range_label))
        .replace("__RESA_GENERATED__", &html_escape(&generated))
        .replace("__RESA_BODY__", &body);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(CommandError::system)?;
        }
    }
    std::fs::write(path, html.as_bytes()).map_err(CommandError::system)?;
    let bytes = std::fs::metadata(path).map_err(CommandError::system)?.len();
    Ok(MeetingExport {
        path: path.to_string_lossy().to_string(),
        bytes,
    })
}

const REPORT_HTML: &str = r##"<!doctype html>
<html lang="fa" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__RESA_TITLE__</title>
<style>
  :root { --ink:#1f2937; --muted:#6b7280; --line:#e5e7eb; --bg:#f6f7fb; --card:#ffffff; --ok:#0f9d58; --warn:#c2870a; --bad:#d93025; --info:#2563eb; }
  * { box-sizing: border-box; }
  body { margin:0; background:var(--bg); color:var(--ink); font-family: Vazirmatn, "Segoe UI", Tahoma, sans-serif; line-height:1.7; }
  header.report-head { display:flex; flex-wrap:wrap; gap:12px; align-items:center; justify-content:space-between; padding:22px 28px; background:var(--card); border-bottom:1px solid var(--line); }
  header.report-head h1 { margin:0; font-size:22px; }
  header.report-head .range { margin:4px 0 0; color:var(--muted); font-size:14px; }
  header.report-head .range b { color:var(--ink); }
  header.report-head button { font-family:inherit; cursor:pointer; border-radius:10px; border:1px solid var(--line); background:var(--card); color:var(--ink); padding:8px 14px; font-size:14px; }
  main { max-width: 1100px; margin: 0 auto; padding: 24px; display:flex; flex-direction:column; gap:20px; }
  .cards { display:grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap:12px; }
  .stat { background:var(--card); border:1px solid var(--line); border-radius:14px; padding:14px 16px; display:flex; flex-direction:column; gap:2px; }
  .stat span { color:var(--muted); font-size:13px; }
  .stat b { font-size:26px; }
  .stat small { color:var(--muted); font-size:12px; }
  .stat.ok b { color:var(--ok); }
  .stat.warn b { color:var(--warn); }
  .stat.bad b { color:var(--bad); }
  .block { background:var(--card); border:1px solid var(--line); border-radius:16px; padding:18px 20px; }
  .block h2 { margin:0 0 12px; font-size:17px; display:flex; align-items:center; gap:8px; }
  .block h2 .count { background:#eef2ff; color:#3730a3; border-radius:999px; padding:1px 10px; font-size:13px; }
  table { width:100%; border-collapse:collapse; font-size:13px; }
  th, td { text-align:right; padding:8px 10px; border-bottom:1px solid var(--line); vertical-align:top; }
  th { color:var(--muted); font-weight:600; font-size:12px; }
  tr.overdue td { background:#fff5f5; }
  td.bad { color:var(--bad); font-weight:700; }
  .empty { color:var(--muted); margin:4px 0; }
  .meeting { border:1px solid var(--line); border-radius:14px; padding:14px 16px; margin-top:12px; }
  .meeting-head { display:flex; align-items:center; justify-content:space-between; gap:10px; }
  .meeting-head h3 { margin:0; font-size:16px; }
  .badge { border-radius:999px; padding:2px 10px; font-size:12px; white-space:nowrap; }
  .badge.ok { background:#e7f7ee; color:#0b7a43; }
  .badge.warn { background:#fdf3df; color:#8a5a00; }
  .badge.muted { background:#eef0f3; color:#5b6472; }
  .badge.info { background:#e8f0fe; color:#1d4ed8; }
  .meeting-meta { color:var(--muted); font-size:13px; margin:4px 0 8px; }
  .attendance { font-size:13px; margin-bottom:8px; }
  .minutes { background:#f8f9ff; border:1px dashed #c7cbf5; border-radius:10px; padding:10px 12px; font-size:13px; margin-bottom:10px; }
  table.items { margin-top:6px; }
  footer.report-foot { text-align:center; color:var(--muted); font-size:12px; padding:18px; }
  @media print { header.report-head button { display:none; } body { background:#fff; } .block, .stat, .meeting { box-shadow:none; } }
</style>
</head>
<body>
<header class="report-head">
  <div>
    <h1>گزارش هفتگی جلسات و مصوبات</h1>
    <p class="range">بازهٔ گزارش: <b>__RESA_RANGE__</b></p>
  </div>
  <div class="no-print">
    <button type="button" onclick="window.print()">چاپ / PDF</button>
  </div>
</header>
<main>
__RESA_BODY__
</main>
<footer class="report-foot">تولیدشده توسط RESA · __RESA_GENERATED__</footer>
</body>
</html>
"##;

// --- Importing filled minutes ----------------------------------------------

fn draft_from_meeting(meeting: &Meeting) -> MeetingDraft {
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

fn header_map(header: &[String]) -> HashMap<String, usize> {
    header
        .iter()
        .enumerate()
        .map(|(index, value)| (normalize_key(value), index))
        .collect()
}

fn find_column(map: &HashMap<String, usize>, aliases: &[&str]) -> Option<usize> {
    aliases
        .iter()
        .find_map(|alias| map.get(&normalize_key(alias)).copied())
}

fn row_is_empty(row: &[String]) -> bool {
    row.iter().all(|cell| cell.trim().is_empty())
}

fn cell_at(row: &[String], column: Option<usize>) -> &str {
    column
        .and_then(|index| row.get(index))
        .map(|value| value.trim())
        .unwrap_or("")
}

fn find_meeting<'a>(
    meetings: &'a [Meeting],
    by_id: &HashMap<String, usize>,
    by_title_date: &HashMap<(String, String), usize>,
    by_date: &HashMap<String, Vec<usize>>,
    id: &str,
    title: &str,
    date: &str,
) -> Option<&'a Meeting> {
    if !id.is_empty() {
        if let Some(index) = by_id.get(id) {
            return meetings.get(*index);
        }
    }
    let gregorian = parse_date(date)?;
    let title_key = normalize_key(title);
    if !title_key.is_empty() {
        if let Some(index) = by_title_date.get(&(title_key, gregorian.clone())) {
            return meetings.get(*index);
        }
        return None;
    }
    let candidates = by_date.get(&gregorian)?;
    if candidates.len() == 1 {
        meetings.get(candidates[0])
    } else {
        None
    }
}

fn apply_attendance(
    draft: &mut MeetingDraft,
    present: &str,
    absent: &str,
    excused: &str,
    late: &str,
    contacts: &HashMap<String, String>,
    row_label: &str,
    warnings: &mut Vec<String>,
) -> bool {
    if present.trim().is_empty()
        && absent.trim().is_empty()
        && excused.trim().is_empty()
        && late.trim().is_empty()
    {
        return false;
    }
    let mut entries: Vec<(String, &'static str, i64)> = Vec::new();
    for name in split_names(present) {
        entries.push((name, "present", 0));
    }
    for (name, minutes) in split_late(late) {
        entries.push((name, "late", minutes));
    }
    for name in split_names(absent) {
        entries.push((name, "absent", 0));
    }
    for name in split_names(excused) {
        entries.push((name, "excused", 0));
    }
    let mut changed = false;
    for (name, attendance, minutes) in entries {
        let Some(contact_id) = contacts.get(&normalize_key(&name)).cloned() else {
            push_warning(
                warnings,
                format!("{row_label}: مخاطب «{name}» در دفتر تلفن پیدا نشد."),
            );
            continue;
        };
        if let Some(attendee) = draft
            .attendees
            .iter_mut()
            .find(|attendee| attendee.contact_id == contact_id)
        {
            let late_minutes = if attendance == "late" { minutes } else { 0 };
            if attendee.attendance != attendance || attendee.late_minutes != late_minutes {
                attendee.attendance = attendance.to_owned();
                attendee.late_minutes = late_minutes;
                changed = true;
            }
        } else {
            draft.attendees.push(MeetingAttendee {
                contact_id,
                required: false,
                attendance: attendance.to_owned(),
                late_minutes: if attendance == "late" { minutes } else { 0 },
            });
            changed = true;
        }
    }
    changed
}

fn resolve_owner(
    raw: &str,
    contacts: &HashMap<String, String>,
    row_label: &str,
    warnings: &mut Vec<String>,
) -> Option<Option<String>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let key = normalize_key(trimmed);
    if trimmed == "-" || key == "بدونمسئول" || key == "ندارد" || key == "none" {
        return Some(None);
    }
    match contacts.get(&key) {
        Some(id) => Some(Some(id.clone())),
        None => {
            push_warning(
                warnings,
                format!("{row_label}: مخاطب «{trimmed}» در دفتر تلفن پیدا نشد."),
            );
            None
        }
    }
}

fn resolve_due(raw: &str, row_label: &str, warnings: &mut Vec<String>) -> Option<Option<String>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed == "-" {
        return Some(None);
    }
    match parse_date(trimmed) {
        Some(date) => Some(Some(date)),
        None => {
            push_warning(
                warnings,
                format!("{row_label}: تاریخ «{trimmed}» معتبر نیست."),
            );
            None
        }
    }
}

fn parse_time_range(value: &str) -> (String, String) {
    let raw = normalize_digits(value);
    let mut times: Vec<String> = Vec::new();
    for token in raw.split(|character: char| !(character.is_ascii_digit() || character == ':')) {
        if !token.contains(':') {
            continue;
        }
        let mut parts = token.split(':');
        let (Some(hour), Some(minute)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Ok(hour), Ok(minute)) = (hour.parse::<u32>(), minute.parse::<u32>()) else {
            continue;
        };
        if hour < 24 && minute < 60 {
            times.push(format!("{hour:02}:{minute:02}"));
        }
    }
    match times.len() {
        0 => (String::new(), String::new()),
        1 => (times[0].clone(), String::new()),
        _ => (times[0].clone(), times[1].clone()),
    }
}

fn add_one_hour(time: &str) -> String {
    let mut parts = time.split(':');
    let hour = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(9);
    let minute = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    format!("{:02}:{:02}", (hour + 1) % 24, minute)
}

pub fn import_minutes(
    connection: &mut Connection,
    path: &Path,
    commit: bool,
) -> Result<MeetingImportSummary, CommandError> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_lowercase();
    let from_form = matches!(extension.as_str(), "json" | "html" | "htm");
    let sheets = if extension == "json" {
        read_json_sheets(path)?
    } else if extension == "html" || extension == "htm" {
        read_html_sheets(path)?
    } else {
        read_sheets(path)?
    };
    let mut meeting_rows: Option<&Vec<Vec<String>>> = None;
    let mut item_rows: Option<&Vec<Vec<String>>> = None;
    for (name, rows) in &sheets {
        let key = normalize_key(name);
        if key.contains("جلس") || key.contains("meeting") {
            meeting_rows = Some(rows);
        } else if key.contains("مصوب")
            || key.contains("دستور")
            || key.contains("item")
            || key.contains("action")
        {
            item_rows = Some(rows);
        }
    }
    if meeting_rows.is_none() && item_rows.is_none() {
        if let Some((_, rows)) = sheets.first() {
            let header = rows
                .first()
                .map(|row| {
                    row.iter()
                        .map(|cell| normalize_key(cell))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if header.iter().any(|cell| {
                cell.contains("صورتجلسه")
                    || cell.contains("حاضران")
                    || cell.contains("minutes")
                    || cell.contains("present")
            }) {
                meeting_rows = Some(rows);
            } else {
                item_rows = Some(rows);
            }
        }
    }
    if meeting_rows.is_none() && item_rows.is_none() {
        return Err(CommandError::validation("file", "فایل خالی است."));
    }

    let mut existing = meetings::list(connection)?;
    let mut by_id: HashMap<String, usize> = HashMap::new();
    let mut by_title_date: HashMap<(String, String), usize> = HashMap::new();
    let mut by_date: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, meeting) in existing.iter().enumerate() {
        by_id.insert(meeting.id.clone(), index);
        let date = meeting.starts_at.chars().take(10).collect::<String>();
        by_title_date.insert((normalize_key(&meeting.title), date.clone()), index);
        by_date.entry(date).or_default().push(index);
    }
    let contacts = contact_ids_by_name(connection)?;
    let mut drafts: HashMap<String, MeetingDraft> = existing
        .iter()
        .map(|meeting| (meeting.id.clone(), draft_from_meeting(meeting)))
        .collect();
    let mut touched: HashSet<String> = HashSet::new();
    let mut summary = MeetingImportSummary::empty();

    // A blank HTML form has no database ids: create meetings that do not exist
    // yet so a secretary's minutes can add a new meeting, not only update one.
    let mut new_meeting_ids: HashSet<String> = HashSet::new();
    if from_form {
        if let Some(rows) = meeting_rows {
            if let Some(header) = rows.first() {
                let map = header_map(header);
                let id_col = find_column(&map, &["شناسه", "شناسه جلسه", "meetingId", "id"]);
                let title_col = find_column(
                    &map,
                    &["موضوع جلسه", "عنوان جلسه", "جلسه", "meeting", "title"],
                );
                let date_col = find_column(&map, &["تاریخ", "تاریخ جلسه", "date"]);
                let time_col = find_column(&map, &["ساعت", "زمان", "time"]);
                let secretary_col = find_column(&map, &["دبیر", "secretary"]);
                let status_col = find_column(&map, &["وضعیت جلسه", "وضعیت", "status"]);
                let delay_col = find_column(
                    &map,
                    &[
                        "دلیل تأخیر",
                        "دلیل تاخیر",
                        "دلیل جابه‌جایی",
                        "دلیل",
                        "rescheduleNote",
                        "delayReason",
                    ],
                );
                let minutes_col =
                    find_column(&map, &["صورت‌جلسه", "صورت جلسه", "متن صورت‌جلسه", "minutes"]);
                let location_col = find_column(&map, &["مکان", "محل", "location"]);
                for (offset, row) in rows.iter().skip(1).enumerate() {
                    if row_is_empty(row) {
                        continue;
                    }
                    let id = cell_at(row, id_col);
                    let title = cell_at(row, title_col);
                    let date = cell_at(row, date_col);
                    if find_meeting(&existing, &by_id, &by_title_date, &by_date, id, title, date)
                        .is_some()
                    {
                        continue;
                    }
                    let Some(gregorian) = parse_date(date) else {
                        continue;
                    };
                    if title.trim().is_empty() {
                        continue;
                    }
                    let key = if id.trim().is_empty() {
                        format!("new-{}", offset + 1)
                    } else {
                        id.to_owned()
                    };
                    if drafts.contains_key(&key) {
                        continue;
                    }
                    let (start, end) = parse_time_range(cell_at(row, time_col));
                    let start = if start.is_empty() {
                        "09:00".to_owned()
                    } else {
                        start
                    };
                    let end = if end.is_empty() {
                        add_one_hour(&start)
                    } else {
                        end
                    };
                    let status = parse_meeting_status(cell_at(row, status_col))
                        .unwrap_or("planned")
                        .to_owned();
                    let draft = MeetingDraft {
                        title: title.to_owned(),
                        agenda: String::new(),
                        minutes: cell_at(row, minutes_col).to_owned(),
                        location: cell_at(row, location_col).to_owned(),
                        starts_at: format!("{gregorian}T{start}"),
                        ends_at: format!("{gregorian}T{end}"),
                        status,
                        project_id: None,
                        secretary_contact_id: None,
                        secretary_name: cell_at(row, secretary_col).to_owned(),
                        secretary_role: String::new(),
                        secretary_phone: String::new(),
                        reschedule_note: cell_at(row, delay_col).to_owned(),
                        attendees: Vec::new(),
                        items: Vec::new(),
                    };
                    existing.push(Meeting {
                        id: key.clone(),
                        title: title.to_owned(),
                        agenda: String::new(),
                        minutes: draft.minutes.clone(),
                        location: draft.location.clone(),
                        starts_at: draft.starts_at.clone(),
                        ends_at: draft.ends_at.clone(),
                        status: draft.status.clone(),
                        project_id: None,
                        series_id: None,
                        occurrence_date: None,
                        secretary_contact_id: None,
                        secretary_name: draft.secretary_name.clone(),
                        secretary_role: String::new(),
                        secretary_phone: String::new(),
                        reschedule_note: draft.reschedule_note.clone(),
                        attendees: Vec::new(),
                        items: Vec::new(),
                        created_at: String::new(),
                        updated_at: String::new(),
                    });
                    let index = existing.len() - 1;
                    by_id.insert(key.clone(), index);
                    by_title_date.insert((normalize_key(title), gregorian.clone()), index);
                    by_date.entry(gregorian).or_default().push(index);
                    drafts.insert(key.clone(), draft);
                    touched.insert(key.clone());
                    new_meeting_ids.insert(key);
                }
            }
        }
    }

    if let Some(rows) = meeting_rows {
        if let Some(header) = rows.first() {
            let map = header_map(header);
            let id_col = find_column(&map, &["شناسه", "شناسه جلسه", "meetingId", "id"]);
            let title_col = find_column(
                &map,
                &["موضوع جلسه", "عنوان جلسه", "جلسه", "meeting", "title"],
            );
            let date_col = find_column(&map, &["تاریخ", "تاریخ جلسه", "date"]);
            let status_col = find_column(&map, &["وضعیت جلسه", "وضعیت", "status"]);
            let delay_col = find_column(
                &map,
                &[
                    "دلیل تأخیر",
                    "دلیل تاخیر",
                    "دلیل جابه‌جایی",
                    "دلیل",
                    "rescheduleNote",
                    "delayReason",
                ],
            );
            let minutes_col =
                find_column(&map, &["صورت‌جلسه", "صورت جلسه", "متن صورت‌جلسه", "minutes"]);
            let present_col = find_column(&map, &["حاضران", "حاضر", "present"]);
            let absent_col = find_column(&map, &["غایبان", "غایب", "absent"]);
            let excused_col = find_column(&map, &["معذوران", "موجه", "معذور", "excused"]);
            let late_col = find_column(&map, &["تأخیر", "تاخیر", "با تأخیر", "late"]);
            let location_col = find_column(&map, &["مکان", "محل", "location"]);

            for (offset, row) in rows.iter().skip(1).enumerate() {
                if row_is_empty(row) {
                    continue;
                }
                summary.read_meetings += 1;
                let row_label = format!("ردیف {}", offset + 2);
                let id = cell_at(row, id_col);
                let title = cell_at(row, title_col);
                let date = cell_at(row, date_col);
                let Some(meeting) =
                    find_meeting(&existing, &by_id, &by_title_date, &by_date, id, title, date)
                else {
                    summary.skipped += 1;
                    push_warning(
                        &mut summary.warnings,
                        format!("{row_label} برگهٔ جلسات: جلسه پیدا نشد."),
                    );
                    continue;
                };
                let Some(draft) = drafts.get_mut(&meeting.id) else {
                    continue;
                };
                let mut changed = false;
                let minutes = cell_at(row, minutes_col);
                if !minutes.is_empty() && draft.minutes != minutes {
                    draft.minutes = minutes.to_owned();
                    changed = true;
                }
                let status_raw = cell_at(row, status_col);
                if !status_raw.is_empty() {
                    match parse_meeting_status(status_raw) {
                        Some(status) => {
                            if draft.status != status {
                                draft.status = status.to_owned();
                                changed = true;
                            }
                        }
                        None => push_warning(
                            &mut summary.warnings,
                            format!("{row_label}: وضعیت جلسه «{status_raw}» معتبر نیست."),
                        ),
                    }
                }
                let delay = cell_at(row, delay_col);
                if !delay.is_empty() && draft.reschedule_note != delay {
                    draft.reschedule_note = delay.to_owned();
                    changed = true;
                }
                let location = cell_at(row, location_col);
                if !location.is_empty() && draft.location != location {
                    draft.location = location.to_owned();
                    changed = true;
                }
                if apply_attendance(
                    draft,
                    cell_at(row, present_col),
                    cell_at(row, absent_col),
                    cell_at(row, excused_col),
                    cell_at(row, late_col),
                    &contacts,
                    &row_label,
                    &mut summary.warnings,
                ) {
                    changed = true;
                }
                if changed {
                    touched.insert(meeting.id.clone());
                }
            }
        }
    }

    if let Some(rows) = item_rows {
        if let Some(header) = rows.first() {
            let map = header_map(header);
            let meeting_id_col = find_column(&map, &["شناسه جلسه", "شناسه", "meetingId"]);
            let item_id_col = find_column(&map, &["شناسه بند", "شناسه مصوبه", "itemId"]);
            let title_col = find_column(&map, &["موضوع جلسه", "عنوان جلسه", "جلسه", "meeting"]);
            let date_col = find_column(&map, &["تاریخ", "تاریخ جلسه", "date"]);
            let kind_col = find_column(&map, &["نوع", "نوع بند", "kind"]);
            let item_title_col =
                find_column(&map, &["عنوان", "عنوان بند", "بند", "مصوبه", "title"]);
            let status_col = find_column(
                &map,
                &["وضعیت", "وضعیت بند", "نتیجه", "نتیجه بند", "status"],
            );
            let owner_col = find_column(&map, &["مسئول اقدام", "مسئول", "مالک", "owner"]);
            let due_col = find_column(
                &map,
                &["مهلت", "مهلت اقدام", "تاریخ اقدام", "due", "dueDate"],
            );
            let progress_col = find_column(&map, &["درصد پیشرفت", "پیشرفت", "progress"]);

            for (offset, row) in rows.iter().skip(1).enumerate() {
                if row_is_empty(row) {
                    continue;
                }
                summary.read_items += 1;
                let row_label = format!("ردیف {}", offset + 2);
                let meeting_id = cell_at(row, meeting_id_col);
                let meeting_title = cell_at(row, title_col);
                let date = cell_at(row, date_col);
                let Some(meeting) = find_meeting(
                    &existing,
                    &by_id,
                    &by_title_date,
                    &by_date,
                    meeting_id,
                    meeting_title,
                    date,
                ) else {
                    summary.skipped += 1;
                    push_warning(
                        &mut summary.warnings,
                        format!("{row_label} برگهٔ مصوبات: جلسه پیدا نشد."),
                    );
                    continue;
                };
                let Some(draft) = drafts.get_mut(&meeting.id) else {
                    continue;
                };
                let item_id = cell_at(row, item_id_col);
                let item_title = cell_at(row, item_title_col);
                if item_id.is_empty() && item_title.is_empty() {
                    continue;
                }
                let kind_raw = cell_at(row, kind_col);
                let kind_parsed = parse_kind(kind_raw);
                if !kind_raw.is_empty() && kind_parsed.is_none() {
                    push_warning(
                        &mut summary.warnings,
                        format!("{row_label}: نوع «{kind_raw}» معتبر نیست."),
                    );
                }
                let status_raw = cell_at(row, status_col);
                let owner_raw = cell_at(row, owner_col);
                let due_raw = cell_at(row, due_col);
                let progress_raw = cell_at(row, progress_col);

                let existing_index = if !item_id.is_empty() {
                    draft
                        .items
                        .iter()
                        .position(|item| item.id.as_deref() == Some(item_id))
                } else {
                    let key = normalize_key(item_title);
                    draft.items.iter().position(|item| {
                        normalize_key(&item.title) == key
                            && kind_parsed.map(|kind| item.kind == kind).unwrap_or(true)
                    })
                };

                if let Some(index) = existing_index {
                    let item = &mut draft.items[index];
                    let kind = item.kind.clone();
                    let mut changed = false;
                    if !item_title.is_empty() && item.title != item_title {
                        item.title = item_title.to_owned();
                        changed = true;
                    }
                    if !status_raw.is_empty() {
                        match parse_item_status(&kind, status_raw) {
                            Some(status) => {
                                if item.status != status {
                                    item.status = status.to_owned();
                                    if status == "done" {
                                        item.progress = 100;
                                    }
                                    changed = true;
                                }
                            }
                            None => push_warning(
                                &mut summary.warnings,
                                format!(
                                    "{row_label}: وضعیت «{status_raw}» برای این بند معتبر نیست."
                                ),
                            ),
                        }
                    }
                    if let Some(owner) =
                        resolve_owner(owner_raw, &contacts, &row_label, &mut summary.warnings)
                    {
                        if item.owner_contact_id != owner {
                            item.owner_contact_id = owner;
                            changed = true;
                        }
                    }
                    if let Some(due) = resolve_due(due_raw, &row_label, &mut summary.warnings) {
                        if item.due_date != due {
                            item.due_date = due;
                            changed = true;
                        }
                    }
                    if let Some(progress) = parse_progress(progress_raw) {
                        if item.progress != progress {
                            item.progress = progress;
                            changed = true;
                        }
                    }
                    if changed {
                        summary.updated_items += 1;
                        touched.insert(meeting.id.clone());
                    }
                } else {
                    if item_title.is_empty() {
                        summary.skipped += 1;
                        push_warning(
                            &mut summary.warnings,
                            format!("{row_label}: عنوان بند خالی است."),
                        );
                        continue;
                    }
                    let kind = kind_parsed.unwrap_or_else(|| default_kind_for(status_raw));
                    let status = if status_raw.is_empty() {
                        "open".to_owned()
                    } else {
                        match parse_item_status(kind, status_raw) {
                            Some(status) => status.to_owned(),
                            None => {
                                push_warning(
                                    &mut summary.warnings,
                                    format!("{row_label}: وضعیت «{status_raw}» برای این بند معتبر نیست."),
                                );
                                "open".to_owned()
                            }
                        }
                    };
                    let owner =
                        resolve_owner(owner_raw, &contacts, &row_label, &mut summary.warnings)
                            .flatten();
                    let due = resolve_due(due_raw, &row_label, &mut summary.warnings).flatten();
                    let progress = parse_progress(progress_raw).unwrap_or(0);
                    let progress = if progress == 0 && status == "done" {
                        100
                    } else {
                        progress
                    };
                    draft.items.push(MeetingItemDraft {
                        id: None,
                        kind: kind.to_owned(),
                        title: item_title.to_owned(),
                        owner_contact_id: owner,
                        due_date: due,
                        task_id: None,
                        status,
                        progress,
                        closed_at: None,
                        carried_from_meeting_id: None,
                    });
                    summary.created_items += 1;
                    touched.insert(meeting.id.clone());
                }
            }
        }
    }

    let touched_ids: Vec<String> = touched.into_iter().collect();
    if commit {
        for id in &touched_ids {
            let Some(draft) = drafts.remove(id) else {
                continue;
            };
            let is_new = new_meeting_ids.contains(id);
            let result = if is_new {
                meetings::save(connection, None, draft)
            } else {
                meetings::save(connection, Some(id), draft)
            };
            match result {
                Ok(_) => {
                    if is_new {
                        summary.created_meetings += 1;
                    } else {
                        summary.updated_meetings += 1;
                    }
                }
                Err(error) => {
                    summary.skipped += 1;
                    push_warning(
                        &mut summary.warnings,
                        format!("ذخیرهٔ جلسه ممکن نشد: {}", error.message),
                    );
                }
            }
        }
    } else {
        summary.updated_meetings = touched_ids
            .iter()
            .filter(|id| !new_meeting_ids.contains(*id))
            .count() as i64;
        summary.created_meetings = touched_ids
            .iter()
            .filter(|id| new_meeting_ids.contains(*id))
            .count() as i64;
    }
    Ok(summary)
}

// --- Tauri commands ---------------------------------------------------------

#[tauri::command]
pub fn export_meeting_template(
    db: State<'_, AppDb>,
    path: String,
    ids: Vec<String>,
) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export_template(&connection, &ids, Path::new(&path))
}

#[tauri::command]
pub fn import_meeting_minutes(
    db: State<'_, AppDb>,
    path: String,
    commit: bool,
) -> Result<MeetingImportSummary, CommandError> {
    let mut connection = db.0.lock().map_err(CommandError::database)?;
    import_minutes(&mut connection, Path::new(&path), commit)
}

#[tauri::command]
pub fn export_meeting_minutes_form(
    db: State<'_, AppDb>,
    path: String,
    ids: Vec<String>,
) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export_minutes_form(&connection, &ids, Path::new(&path))
}

#[tauri::command]
pub fn export_meeting_minutes_blank(
    db: State<'_, AppDb>,
    path: String,
) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export_minutes_blank(&connection, Path::new(&path))
}

#[tauri::command]
pub fn export_meeting_report_html(
    db: State<'_, AppDb>,
    path: String,
    from: String,
    to: String,
) -> Result<MeetingExport, CommandError> {
    let connection = db.0.lock().map_err(CommandError::database)?;
    export_report_html(&connection, Path::new(&path), &from, &to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::MeetingItem;

    fn memory_db() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        crate::db::migrate(&mut connection).unwrap();
        connection
    }

    fn seed(connection: &mut Connection) -> Meeting {
        connection
            .execute(
                "INSERT INTO contacts(id,name,personality,roles,tags,is_internal,is_favorite,is_active,
                                      phone,extension,organization,job_title,company_name,email,address,
                                      birthday,contract_status,note,profile,created_at,updated_at)
                 VALUES ('c1','علی رضایی','individual','[]','[]',0,0,1,'','','','','','','','','','','{}','2026-01-01','2026-01-01')",
                [],
            )
            .unwrap();
        let draft = MeetingDraft {
            title: "جلسه انبار".into(),
            agenda: "بررسی موجودی".into(),
            minutes: String::new(),
            location: "اتاق جلسات".into(),
            starts_at: "2026-12-16T06:30".into(),
            ends_at: "2026-12-16T07:30".into(),
            status: "planned".into(),
            project_id: None,
            secretary_contact_id: None,
            secretary_name: "دبیر".into(),
            secretary_role: String::new(),
            secretary_phone: String::new(),
            reschedule_note: String::new(),
            attendees: vec![MeetingAttendee {
                contact_id: "c1".into(),
                required: true,
                attendance: "unknown".into(),
                late_minutes: 0,
            }],
            items: vec![
                MeetingItemDraft {
                    id: None,
                    kind: "agenda".into(),
                    title: "موجودی انبار".into(),
                    owner_contact_id: None,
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
                    title: "تهیه گزارش".into(),
                    owner_contact_id: Some("c1".into()),
                    due_date: Some("2026-12-20".into()),
                    task_id: None,
                    status: "open".into(),
                    progress: 0,
                    closed_at: None,
                    carried_from_meeting_id: None,
                },
            ],
        };
        meetings::save(connection, None, draft).unwrap()
    }

    #[test]
    fn jalali_round_trip_matches_known_dates() {
        assert_eq!(gregorian_to_jalali(2026, 12, 16), (1405, 9, 25));
        assert_eq!(jalali_to_gregorian(1405, 9, 25), (2026, 12, 16));
        assert_eq!(parse_date("1405/09/25").as_deref(), Some("2026-12-16"));
        assert_eq!(parse_date("2026-12-16").as_deref(), Some("2026-12-16"));
        assert_eq!(parse_date("۱۴۰۵/۰۹/۲۵").as_deref(), Some("2026-12-16"));
    }

    #[test]
    fn template_contains_hidden_ids_and_meeting_rows() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let path = std::env::temp_dir().join(format!("resa-template-{}.xlsx", std::process::id()));
        export_template(&connection, &[], &path).unwrap();
        let sheets = read_sheets(&path).unwrap();
        let meetings_sheet = sheets
            .iter()
            .find(|(name, _)| name == MEETING_SHEET)
            .expect("meeting sheet");
        assert_eq!(meetings_sheet.1[0][0], "شناسه");
        assert_eq!(meetings_sheet.1[1][0], meeting.id);
        assert_eq!(meetings_sheet.1[1][1], "جلسه انبار");
        assert_eq!(meetings_sheet.1[1][2], "1405/09/25");
        let items_sheet = sheets
            .iter()
            .find(|(name, _)| name == ITEM_SHEET)
            .expect("item sheet");
        assert_eq!(items_sheet.1.len(), 3);
        assert_eq!(items_sheet.1[1][5], "موجودی انبار");
        if std::env::var("RESA_KEEP_TEMPLATE").is_err() {
            let _ = std::fs::remove_file(&path);
        } else {
            println!("kept template at {}", path.display());
        }
    }

    #[test]
    fn importing_filled_workbook_updates_minutes_items_and_attendance() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let path = std::env::temp_dir().join(format!("resa-import-{}.xlsx", std::process::id()));
        export_template(&connection, &[meeting.id.clone()], &path).unwrap();

        // Fill the exported workbook the way a secretary would: edit the
        // minutes cell, mark attendance, complete the agenda outcome and add
        // one new decision.
        let mut workbook = Workbook::new();
        {
            let sheet = workbook.add_worksheet();
            sheet.set_name(MEETING_SHEET).unwrap();
            for (column, header) in MEETING_HEADERS.iter().enumerate() {
                sheet.write_string(0, column as u16, *header).unwrap();
            }
            let row = [
                meeting.id.clone(),
                "جلسه انبار".to_owned(),
                "1405/09/25".to_owned(),
                "06:30 تا 07:30".to_owned(),
                "دبیر".to_owned(),
                "برگزارشده".to_owned(),
                String::new(),
                "صورتجلسهٔ تکمیل‌شده".to_owned(),
                "علی رضایی".to_owned(),
                String::new(),
                String::new(),
                String::new(),
            ];
            for (column, value) in row.iter().enumerate() {
                sheet.write_string(1, column as u16, value).unwrap();
            }
        }
        {
            let sheet = workbook.add_worksheet();
            sheet.set_name(ITEM_SHEET).unwrap();
            for (column, header) in ITEM_HEADERS.iter().enumerate() {
                sheet.write_string(0, column as u16, *header).unwrap();
            }
            let agenda = meeting
                .items
                .iter()
                .find(|item| item.kind == "agenda")
                .unwrap();
            let followup = meeting
                .items
                .iter()
                .find(|item| item.kind == "followup")
                .unwrap();
            let rows = [
                vec![
                    meeting.id.clone(),
                    agenda.id.clone(),
                    "جلسه انبار".to_owned(),
                    "1405/09/25".to_owned(),
                    "دستور کار".to_owned(),
                    "موجودی انبار".to_owned(),
                    "مصوبه شد".to_owned(),
                    "علی رضایی".to_owned(),
                    String::new(),
                    String::new(),
                ],
                vec![
                    meeting.id.clone(),
                    followup.id.clone(),
                    "جلسه انبار".to_owned(),
                    "1405/09/25".to_owned(),
                    "مصوبه".to_owned(),
                    "تهیه گزارش".to_owned(),
                    "انجام شد".to_owned(),
                    "علی رضایی".to_owned(),
                    "1405/09/30".to_owned(),
                    "100".to_owned(),
                ],
                vec![
                    meeting.id.clone(),
                    String::new(),
                    "جلسه انبار".to_owned(),
                    "1405/09/25".to_owned(),
                    "مصوبه".to_owned(),
                    "پیگیری خرید".to_owned(),
                    "در جریان".to_owned(),
                    "علی رضایی".to_owned(),
                    "1405/10/05".to_owned(),
                    "30".to_owned(),
                ],
            ];
            for (index, row) in rows.iter().enumerate() {
                for (column, value) in row.iter().enumerate() {
                    if value.is_empty() {
                        continue;
                    }
                    sheet
                        .write_string((index + 1) as u32, column as u16, value)
                        .unwrap();
                }
            }
        }
        workbook.save(&path).unwrap();

        let preview = import_minutes(&mut connection, &path, false).unwrap();
        assert_eq!(preview.updated_meetings, 1);
        assert_eq!(preview.created_items, 1);
        assert_eq!(preview.updated_items, 2);
        let untouched = meetings::list(&connection).unwrap();
        assert!(untouched[0].minutes.is_empty());

        let summary = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(summary.updated_meetings, 1);
        assert_eq!(summary.created_items, 1);
        let saved = meetings::list(&connection).unwrap().remove(0);
        assert_eq!(saved.minutes, "صورتجلسهٔ تکمیل‌شده");
        assert_eq!(saved.status, "held");
        assert_eq!(saved.attendees[0].attendance, "present");
        let agenda = saved
            .items
            .iter()
            .find(|item| item.kind == "agenda")
            .unwrap();
        assert_eq!(agenda.status, "decided");
        let followup = saved
            .items
            .iter()
            .find(|item| item.title == "تهیه گزارش")
            .unwrap();
        assert_eq!(followup.status, "done");
        assert_eq!(followup.progress, 100);
        assert_eq!(followup.due_date.as_deref(), Some("2026-12-21"));
        let created = saved
            .items
            .iter()
            .find(|item| item.title == "پیگیری خرید")
            .unwrap();
        assert_eq!(created.kind, "followup");
        assert_eq!(created.status, "in_progress");
        assert_eq!(created.progress, 30);
        assert_eq!(created.owner_contact_id.as_deref(), Some("c1"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn csv_import_accepts_persian_headers_and_semicolon_delimiter() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let path = std::env::temp_dir().join(format!("resa-import-{}.csv", std::process::id()));
        let text = format!(
            "شناسه؛موضوع جلسه؛تاریخ؛وضعیت جلسه؛صورت‌جلسه؛حاضران\n{}؛جلسه انبار؛1405/09/25؛با تأخیر برگزار شد؛متن آزمایشی؛علی رضایی\n",
            meeting.id
        );
        std::fs::write(&path, text.as_bytes()).unwrap();
        let summary = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(summary.updated_meetings, 1);
        let saved = meetings::list(&connection).unwrap().remove(0);
        assert_eq!(saved.minutes, "متن آزمایشی");
        assert_eq!(saved.status, "held_late");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unmatched_rows_are_reported_not_written() {
        let mut connection = memory_db();
        let path = std::env::temp_dir().join(format!("resa-import-bad-{}.csv", std::process::id()));
        std::fs::write(
            &path,
            "شناسه؛موضوع جلسه؛تاریخ؛صورت‌جلسه\nmissing؛ناموجود؛1405/01/01؛متن\n".as_bytes(),
        )
        .unwrap();
        let summary = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(summary.updated_meetings, 0);
        assert_eq!(summary.skipped, 1);
        assert!(!summary.warnings.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn meeting_item_import_keeps_unknown_owner_as_warning() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let path =
            std::env::temp_dir().join(format!("resa-import-owner-{}.csv", std::process::id()));
        let text = format!(
            "شناسه جلسه؛موضوع جلسه؛تاریخ؛نوع؛عنوان؛وضعیت؛مسئول اقدام؛مهلت؛درصد پیشرفت\n{}؛جلسه انبار؛1405/09/25؛مصوبه؛کار جدید؛باز؛نام ناشناس؛-؛0\n",
            meeting.id
        );
        std::fs::write(&path, text.as_bytes()).unwrap();
        let summary = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(summary.created_items, 1);
        assert!(summary
            .warnings
            .iter()
            .any(|warning| warning.contains("نام ناشناس")));
        let saved = meetings::list(&connection).unwrap().remove(0);
        let created = saved
            .items
            .iter()
            .find(|item| item.title == "کار جدید")
            .unwrap();
        assert!(created.owner_contact_id.is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reimporting_the_same_file_does_not_duplicate_items() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let path =
            std::env::temp_dir().join(format!("resa-import-twice-{}.csv", std::process::id()));
        let text = format!(
            "شناسه جلسه؛موضوع جلسه؛تاریخ؛نوع؛عنوان؛وضعیت\n{}؛جلسه انبار؛1405/09/25؛مصوبه؛کار تکراری؛باز\n",
            meeting.id
        );
        std::fs::write(&path, text.as_bytes()).unwrap();
        import_minutes(&mut connection, &path, true).unwrap();
        let second = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(second.created_items, 0);
        let saved = meetings::list(&connection).unwrap().remove(0);
        assert_eq!(
            saved
                .items
                .iter()
                .filter(|item| item.title == "کار تکراری")
                .count(),
            1
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn meeting_item_struct_is_unchanged_by_transfer() {
        // Guard against accidentally dropping fields when copying a draft.
        let meeting = Meeting {
            id: "m".into(),
            title: "t".into(),
            agenda: String::new(),
            minutes: String::new(),
            location: String::new(),
            starts_at: "2026-12-16T06:30".into(),
            ends_at: "2026-12-16T07:30".into(),
            status: "planned".into(),
            project_id: None,
            series_id: None,
            occurrence_date: None,
            secretary_contact_id: None,
            secretary_name: String::new(),
            secretary_role: String::new(),
            secretary_phone: String::new(),
            reschedule_note: String::new(),
            attendees: Vec::new(),
            items: vec![MeetingItem {
                id: "i".into(),
                kind: "agenda".into(),
                title: "x".into(),
                owner_contact_id: None,
                due_date: None,
                task_id: Some("task".into()),
                status: "open".into(),
                progress: 0,
                closed_at: None,
                position: 0,
                carried_from_meeting_id: Some("prev".into()),
            }],
            created_at: String::new(),
            updated_at: String::new(),
        };
        let draft = draft_from_meeting(&meeting);
        assert_eq!(draft.items[0].task_id.as_deref(), Some("task"));
        assert_eq!(
            draft.items[0].carried_from_meeting_id.as_deref(),
            Some("prev")
        );
    }

    #[test]
    fn minutes_form_embeds_meeting_items_and_contacts() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let path = std::env::temp_dir().join(format!("resa-form-{}.html", std::process::id()));
        export_minutes_form(&connection, &[meeting.id.clone()], &path).unwrap();
        let html = std::fs::read_to_string(&path).unwrap();
        assert!(html.contains("resa-meeting-minutes"));
        assert!(html.contains("جلسه انبار"));
        assert!(html.contains("موجودی انبار"));
        assert!(html.contains("علی رضایی"));
        assert!(!html.contains("__RESA_DATA__"));
        if std::env::var("RESA_KEEP_FORM").is_err() {
            let _ = std::fs::remove_file(&path);
        } else {
            println!("kept form at {}", path.display());
        }
    }

    #[test]
    fn json_import_updates_meeting_and_items() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let agenda = meeting
            .items
            .iter()
            .find(|item| item.kind == "agenda")
            .unwrap();
        let followup = meeting
            .items
            .iter()
            .find(|item| item.kind == "followup")
            .unwrap();
        let payload = serde_json::json!({
            "format": "resa-meeting-minutes",
            "version": 1,
            "meetings": [{
                "id": meeting.id,
                "title": "جلسه انبار",
                "date": "1405/09/25",
                "status": "held",
                "delayReason": "",
                "minutes": "صورت‌جلسه از فرم",
                "present": ["علی رضایی"],
                "absent": [],
                "excused": [],
                "late": []
            }],
            "items": [
                {
                    "meetingId": meeting.id,
                    "id": agenda.id,
                    "kind": "agenda",
                    "title": "موجودی انبار",
                    "status": "discussed",
                    "owner": "",
                    "due": "",
                    "progress": 0
                },
                {
                    "meetingId": meeting.id,
                    "id": followup.id,
                    "kind": "followup",
                    "title": "تهیه گزارش",
                    "status": "in_progress",
                    "owner": "علی رضایی",
                    "due": "1405/10/01",
                    "progress": 40
                },
                {
                    "meetingId": meeting.id,
                    "id": "",
                    "kind": "followup",
                    "title": "بند جدید از فرم",
                    "status": "open",
                    "owner": "علی رضایی",
                    "due": "1405/10/05",
                    "progress": 0
                }
            ]
        });
        let path = std::env::temp_dir().join(format!("resa-import-{}.json", std::process::id()));
        std::fs::write(&path, serde_json::to_string(&payload).unwrap().as_bytes()).unwrap();
        let preview = import_minutes(&mut connection, &path, false).unwrap();
        assert_eq!(preview.created_items, 1);
        assert_eq!(preview.updated_items, 2);
        let summary = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(summary.updated_meetings, 1);
        let saved = meetings::list(&connection).unwrap().remove(0);
        assert_eq!(saved.status, "held");
        assert_eq!(saved.minutes, "صورت‌جلسه از فرم");
        assert_eq!(saved.attendees[0].attendance, "present");
        let agenda_saved = saved
            .items
            .iter()
            .find(|item| item.id == agenda.id)
            .unwrap();
        assert_eq!(agenda_saved.status, "discussed");
        let followup_saved = saved
            .items
            .iter()
            .find(|item| item.id == followup.id)
            .unwrap();
        assert_eq!(followup_saved.status, "in_progress");
        assert_eq!(followup_saved.progress, 40);
        assert_eq!(followup_saved.due_date.as_deref(), Some("2026-12-22"));
        assert!(saved
            .items
            .iter()
            .any(|item| item.title == "بند جدید از فرم"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn report_html_lists_overdue_and_owner_stats() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let mut all = meetings::list(&connection).unwrap();
        let mut draft = draft_from_meeting(&all.remove(0));
        for item in &mut draft.items {
            if item.kind == "followup" {
                item.due_date = Some("2020-01-01".into());
            }
        }
        meetings::save(&mut connection, Some(&meeting.id), draft).unwrap();
        let path = std::env::temp_dir().join(format!("resa-report-{}.html", std::process::id()));
        export_report_html(&connection, &path, "2026-12-14", "2026-12-20").unwrap();
        let html = std::fs::read_to_string(&path).unwrap();
        assert!(html.contains("گزارش هفتگی جلسات و مصوبات"));
        assert!(html.contains("تهیه گزارش"));
        assert!(html.contains("علی رضایی"));
        assert!(html.contains("عقب‌افتاده"));
        assert!(html.contains("1405/09/25"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn blank_form_exports_maker_ui_without_meetings() {
        let mut connection = memory_db();
        seed(&mut connection);
        let path =
            std::env::temp_dir().join(format!("resa-blank-{}.html", std::process::id()));
        export_minutes_blank(&connection, &path).unwrap();
        let html = std::fs::read_to_string(&path).unwrap();
        assert!(html.contains("صورت‌جلسه‌ساز"));
        assert!(html.contains("add-meeting"));
        let json = extract_embedded_json(&html).unwrap();
        assert!(json.contains("\"meetings\":[]"));
        assert!(json.contains("علی رضایی"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn html_form_import_creates_a_new_meeting() {
        let mut connection = memory_db();
        seed(&mut connection);
        let payload = serde_json::json!({
            "format": "resa-meeting-minutes",
            "version": 1,
            "meetings": [{
                "id": "m-form-1",
                "title": "جلسه تولید",
                "date": "1405/09/28",
                "startTime": "08:30",
                "endTime": "09:30",
                "location": "سالن تولید",
                "secretary": "خانم الف",
                "status": "held",
                "delayReason": "",
                "minutes": "مصوبات جلسه",
                "present": ["علی رضایی"],
                "absent": [],
                "excused": [],
                "late": []
            }],
            "items": [{
                "meetingId": "m-form-1",
                "id": "",
                "kind": "followup",
                "title": "خرید قطعات",
                "status": "open",
                "owner": "علی رضایی",
                "due": "1405/10/05",
                "progress": 0
            }]
        });
        let json = serde_json::to_string(&payload).unwrap().replace("</", "<\\/");
        let html = format!(
            "<!doctype html><html><body><script type=\"application/json\" id=\"resa-data\">{json}</script></body></html>"
        );
        let path =
            std::env::temp_dir().join(format!("resa-form-import-{}.html", std::process::id()));
        std::fs::write(&path, html.as_bytes()).unwrap();
        let preview = import_minutes(&mut connection, &path, false).unwrap();
        assert_eq!(preview.created_meetings, 1);
        assert_eq!(preview.created_items, 1);
        let summary = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(summary.created_meetings, 1);
        let saved = meetings::list(&connection).unwrap();
        let created = saved
            .iter()
            .find(|meeting| meeting.title == "جلسه تولید")
            .expect("new meeting created");
        assert_eq!(created.location, "سالن تولید");
        assert_eq!(created.starts_at, "2026-12-19T08:30");
        assert_eq!(created.status, "held");
        assert_eq!(created.minutes, "مصوبات جلسه");
        assert!(created
            .attendees
            .iter()
            .any(|attendee| attendee.contact_id == "c1" && attendee.attendance == "present"));
        assert!(created.items.iter().any(|item| item.title == "خرید قطعات"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn time_range_parsing_handles_persian_digits() {
        assert_eq!(parse_time_range("06:30 تا 07:30"), ("06:30".into(), "07:30".into()));
        assert_eq!(parse_time_range("۰۸:۳۰"), ("08:30".into(), String::new()));
        assert_eq!(parse_time_range(""), (String::new(), String::new()));
        assert_eq!(add_one_hour("08:30"), "09:30");
        assert_eq!(add_one_hour("23:45"), "00:45");
    }
}
