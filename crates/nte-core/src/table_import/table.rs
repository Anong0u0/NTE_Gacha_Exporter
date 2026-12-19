use std::collections::BTreeMap;
use std::sync::LazyLock;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use regex::Regex;

use super::lexicon::{Field, Lexicon};
use crate::GuiError;

const INFER_ROWS: usize = 20;
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

static YMD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]{4})\s?[-/.年]\s?([0-9]{1,2})\s?[-/.月]\s?([0-9]{1,2})日?(.*)$")
        .expect("date pattern")
});
static MDY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^([a-z]{3})[a-z]*\.? ([0-9]{1,2}), ?([0-9]{4})(.*)$").expect("date pattern")
});
static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(上午|下午|午前|午後|[ap]m)?\s*([0-9:：]+)\s*([ap]m)?$")
        .expect("clock pattern")
});
static HMS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]{1,2}):?([0-9]{2})(?::?([0-9]{2}))?$").expect("clock pattern")
});
static DATE_LIKE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^[0-9]{4}\s?[-/.年]\s?[0-9]|^[a-z]{3,9}\.? [0-9]{1,2}, ?[0-9]{4}")
        .expect("date pattern")
});
static SMALL_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]{1,2}$").expect("number pattern"));

pub(super) struct Table {
    fields: BTreeMap<Field, usize>,
    pub rows: Vec<(u64, Vec<String>)>,
}

impl Table {
    pub(super) fn has(&self, field: Field) -> bool {
        self.fields.contains_key(&field)
    }

    pub(super) fn cell<'r>(&self, cells: &'r [String], field: Field) -> &'r str {
        self.fields
            .get(&field)
            .and_then(|index| cells.get(*index))
            .map_or("", String::as_str)
    }
}

pub(super) fn parse(text: &str, lexicon: &Lexicon<'_>) -> Result<Table, GuiError> {
    let text = text.trim_start_matches('\u{feff}');
    let mut first = None;
    let mut header = None;
    let mut offset = 0;
    for (index, line) in text.split('\n').enumerate() {
        if !line.trim().is_empty() {
            let found = (index as u64 + 1, offset, line.contains('\t'));
            if rough_cells(line).any(|cell| lexicon.field(cell) == Some(Field::Item)) {
                header = Some(found);
                break;
            }
            first.get_or_insert(found);
        }
        offset += line.len() + 1;
    }
    let has_header = header.is_some();
    let Some((first_line, first_offset, tabs)) = header.or(first) else {
        return Ok(Table {
            fields: BTreeMap::new(),
            rows: Vec::new(),
        });
    };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(if tabs { b'\t' } else { b',' })
        .has_headers(false)
        .flexible(true)
        .from_reader(&text.as_bytes()[first_offset..]);
    let mut rows = Vec::new();
    // The csv position stops at the end of the previous record (after \r with CRLF), so line
    // numbers are counted here after skipping the line break
    let (mut line, mut cursor) = (first_line, first_offset);
    for record in reader.records() {
        let record = record.map_err(|error| GuiError::InvalidDocument(error.to_string()))?;
        let start = first_offset
            + record
                .position()
                .map_or(0, |position| position.byte() as usize);
        let start = text.len() - text[start..].trim_start_matches(['\r', '\n']).len();
        line += text[cursor..start].matches('\n').count() as u64;
        cursor = start;
        let cells = record
            .iter()
            .map(|cell| cell.trim().to_string())
            .collect::<Vec<_>>();
        if !cells.iter().all(String::is_empty) {
            rows.push((line, cells));
        }
    }

    let mut fields = BTreeMap::new();
    if has_header {
        let (_, header) = rows.remove(0);
        for (index, cell) in header.iter().enumerate() {
            if let Some(field) = lexicon.field(cell) {
                fields.entry(field).or_insert(index);
            }
        }
    } else {
        let sample = &rows[..rows.len().min(INFER_ROWS)];
        let width = sample.first().map_or(0, |(_, cells)| cells.len());
        for index in 0..width {
            let values = sample
                .iter()
                .map(|(_, cells)| cells.get(index).map_or("", String::as_str))
                .collect::<Vec<_>>();
            let most = |test: &dyn Fn(&str) -> bool| {
                values.iter().filter(|value| test(value)).count() * 2 > values.len()
            };
            let has_gift = rows.iter().any(|(_, cells)| {
                cells
                    .get(index)
                    .is_some_and(|value| lexicon.gift(value).is_some())
            });
            let field = if most(&|value| DATE_LIKE.is_match(value)) {
                Field::Time
            } else if most(&|value| lexicon.pool_kind(value).is_some()) {
                Field::Kind
            } else if has_gift {
                Field::Roll
            } else if most(&|value| SMALL_NUMBER.is_match(value)) {
                Field::Pulls
            } else if most(&|value| lexicon.banner(value).is_some()) {
                Field::Banner
            } else {
                Field::Item
            };
            fields.entry(field).or_insert(index);
        }
        if !fields.contains_key(&Field::Item)
            && let Some(index) = fields.remove(&Field::Banner)
        {
            fields.insert(Field::Item, index);
        }
    }
    Ok(Table { fields, rows })
}

fn rough_cells(line: &str) -> impl Iterator<Item = &str> {
    let separator = if line.contains('\t') { '\t' } else { ',' };
    line.split(separator)
        .map(|cell| cell.trim().trim_matches('"'))
}

pub(super) fn stamp(text: &str) -> Option<String> {
    let text = text.trim();
    let (year, month, day, rest) = if let Some(caps) = YMD.captures(text) {
        (
            caps[1].parse().ok()?,
            caps[2].parse().ok()?,
            caps[3].parse().ok()?,
            caps.get(4).map_or("", |rest| rest.as_str()),
        )
    } else {
        let caps = MDY.captures(text)?;
        let month = MONTHS
            .iter()
            .position(|name| caps[1].eq_ignore_ascii_case(name))?;
        (
            caps[3].parse().ok()?,
            month as u32 + 1,
            caps[2].parse().ok()?,
            caps.get(4).map_or("", |rest| rest.as_str()),
        )
    };
    let date = NaiveDate::from_ymd_opt(year, month, day)?.format("%Y-%m-%d");
    let rest = rest.trim_start_matches(|ch: char| ch == 'T' || ch.is_whitespace());
    if rest.is_empty() {
        return Some(date.to_string());
    }
    let caps = CLOCK.captures(rest)?;
    let clock = caps[2].replace('：', ":");
    let hms = HMS.captures(&clock)?;
    let hour: u32 = hms[1].parse().ok()?;
    let minute: u32 = hms[2].parse().ok()?;
    let second = hms.get(3).map(|value| value.as_str());
    if hour >= 24 || minute >= 60 || second.is_some_and(|value| value >= "60") {
        return None;
    }
    let marker = caps
        .get(1)
        .or_else(|| caps.get(3))
        .map_or(String::new(), |value| value.as_str().to_lowercase());
    let hour = match marker.as_str() {
        "下午" | "午後" | "pm" if hour < 12 => hour + 12,
        "上午" | "午前" | "am" if hour == 12 => 0,
        _ => hour,
    };
    let second = second.map_or(String::new(), |value| format!(":{value}"));
    Some(format!("{date} {hour:02}:{minute:02}{second}"))
}

pub(super) fn shift_time(time: &str, hours: i64) -> String {
    let Ok(parsed) = NaiveDateTime::parse_from_str(&time[..16], "%Y-%m-%d %H:%M") else {
        return time.to_string();
    };
    format!(
        "{}{}",
        (parsed + Duration::hours(hours)).format("%Y-%m-%d %H:%M"),
        &time[16..]
    )
}
