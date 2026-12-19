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
    self, Meeting, MeetingAttendee, MeetingDraft, MeetingExport, MeetingItemDraft, MAX_LATE_MINUTES,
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

const MEETING_STATUS_LABELS: &[&str] = &[
    "برنامه‌ریزی‌شده",
    "برگزارشده",
    "با تأخیر برگزار شد",
    "لغوشده",
];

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
    let mut days = 365 * gy
        + (gy2 + 3) / 4
        - (gy2 + 99) / 100
        + (gy2 + 399) / 400
        - 80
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
    let jd = 1 + if days < 186 { days % 31 } else { (days - 186) % 30 };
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
            '\u{06F0}'..='\u{06F9}' => char::from_u32(character as u32 - 0x06F0 + '0' as u32)
                .unwrap_or(character),
            '\u{0660}'..='\u{0669}' => char::from_u32(character as u32 - 0x0660 + '0' as u32)
                .unwrap_or(character),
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
            let mut parts = entry.splitn(2, |character: char| character == ':' || character == '：');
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
    let first_line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or("");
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
    let name_of = |id: &str| {
        contacts
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_owned())
    };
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
        let widths = [10.0, 32.0, 12.0, 14.0, 18.0, 20.0, 26.0, 60.0, 30.0, 24.0, 18.0, 22.0];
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

fn resolve_due(
    raw: &str,
    row_label: &str,
    warnings: &mut Vec<String>,
) -> Option<Option<String>> {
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

pub fn import_minutes(
    connection: &mut Connection,
    path: &Path,
    commit: bool,
) -> Result<MeetingImportSummary, CommandError> {
    let sheets = read_sheets(path)?;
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
                .map(|row| row.iter().map(|cell| normalize_key(cell)).collect::<Vec<_>>())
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

    let existing = meetings::list(connection)?;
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

    if let Some(rows) = meeting_rows {
        if let Some(header) = rows.first() {
            let map = header_map(header);
            let id_col = find_column(&map, &["شناسه", "شناسه جلسه", "meetingId", "id"]);
            let title_col = find_column(&map, &["موضوع جلسه", "عنوان جلسه", "جلسه", "meeting", "title"]);
            let date_col = find_column(&map, &["تاریخ", "تاریخ جلسه", "date"]);
            let status_col = find_column(&map, &["وضعیت جلسه", "وضعیت", "status"]);
            let delay_col = find_column(
                &map,
                &["دلیل تأخیر", "دلیل تاخیر", "دلیل جابه‌جایی", "دلیل", "rescheduleNote", "delayReason"],
            );
            let minutes_col = find_column(&map, &["صورت‌جلسه", "صورت جلسه", "متن صورت‌جلسه", "minutes"]);
            let present_col = find_column(&map, &["حاضران", "حاضر", "present"]);
            let absent_col = find_column(&map, &["غایبان", "غایب", "absent"]);
            let excused_col = find_column(&map, &["معذوران", "موجه", "معذور", "excused"]);
            let late_col = find_column(&map, &["تأخیر", "تاخیر", "با تأخیر", "late"]);

            for (offset, row) in rows.iter().skip(1).enumerate() {
                if row_is_empty(row) {
                    continue;
                }
                summary.read_meetings += 1;
                let row_label = format!("ردیف {}", offset + 2);
                let id = cell_at(row, id_col);
                let title = cell_at(row, title_col);
                let date = cell_at(row, date_col);
                let Some(meeting) = find_meeting(
                    &existing,
                    &by_id,
                    &by_title_date,
                    &by_date,
                    id,
                    title,
                    date,
                ) else {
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
            let item_title_col = find_column(&map, &["عنوان", "عنوان بند", "بند", "مصوبه", "title"]);
            let status_col = find_column(&map, &["وضعیت", "وضعیت بند", "نتیجه", "نتیجه بند", "status"]);
            let owner_col = find_column(&map, &["مسئول اقدام", "مسئول", "مالک", "owner"]);
            let due_col = find_column(&map, &["مهلت", "مهلت اقدام", "تاریخ اقدام", "due", "dueDate"]);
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
                                format!("{row_label}: وضعیت «{status_raw}» برای این بند معتبر نیست."),
                            ),
                        }
                    }
                    if let Some(owner) = resolve_owner(
                        owner_raw,
                        &contacts,
                        &row_label,
                        &mut summary.warnings,
                    ) {
                        if item.owner_contact_id != owner {
                            item.owner_contact_id = owner;
                            changed = true;
                        }
                    }
                    if let Some(due) =
                        resolve_due(due_raw, &row_label, &mut summary.warnings)
                    {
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
                    let owner = resolve_owner(
                        owner_raw,
                        &contacts,
                        &row_label,
                        &mut summary.warnings,
                    )
                    .flatten();
                    let due = resolve_due(due_raw, &row_label, &mut summary.warnings).flatten();
                    let progress = parse_progress(progress_raw).unwrap_or(0);
                    let progress = if progress == 0 && status == "done" { 100 } else { progress };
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
            match meetings::save(connection, Some(id), draft) {
                Ok(_) => summary.updated_meetings += 1,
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
        summary.updated_meetings = touched_ids.len() as i64;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::MeetingItem;

    fn memory_db() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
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
            let agenda = meeting.items.iter().find(|item| item.kind == "agenda").unwrap();
            let followup = meeting.items.iter().find(|item| item.kind == "followup").unwrap();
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
                    sheet.write_string((index + 1) as u32, column as u16, value).unwrap();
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
        let agenda = saved.items.iter().find(|item| item.kind == "agenda").unwrap();
        assert_eq!(agenda.status, "decided");
        let followup = saved.items.iter().find(|item| item.title == "تهیه گزارش").unwrap();
        assert_eq!(followup.status, "done");
        assert_eq!(followup.progress, 100);
        assert_eq!(followup.due_date.as_deref(), Some("2026-12-21"));
        let created = saved.items.iter().find(|item| item.title == "پیگیری خرید").unwrap();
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
        let path = std::env::temp_dir().join(format!("resa-import-owner-{}.csv", std::process::id()));
        let text = format!(
            "شناسه جلسه؛موضوع جلسه؛تاریخ؛نوع؛عنوان؛وضعیت؛مسئول اقدام؛مهلت؛درصد پیشرفت\n{}؛جلسه انبار؛1405/09/25؛مصوبه؛کار جدید؛باز؛نام ناشناس؛-؛0\n",
            meeting.id
        );
        std::fs::write(&path, text.as_bytes()).unwrap();
        let summary = import_minutes(&mut connection, &path, true).unwrap();
        assert_eq!(summary.created_items, 1);
        assert!(summary.warnings.iter().any(|warning| warning.contains("نام ناشناس")));
        let saved = meetings::list(&connection).unwrap().remove(0);
        let created = saved.items.iter().find(|item| item.title == "کار جدید").unwrap();
        assert!(created.owner_contact_id.is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reimporting_the_same_file_does_not_duplicate_items() {
        let mut connection = memory_db();
        let meeting = seed(&mut connection);
        let path = std::env::temp_dir().join(format!("resa-import-twice-{}.csv", std::process::id()));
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
            saved.items.iter().filter(|item| item.title == "کار تکراری").count(),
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
        assert_eq!(draft.items[0].carried_from_meeting_id.as_deref(), Some("prev"));
    }
}
