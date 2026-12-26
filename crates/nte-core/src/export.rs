use itoa::Buffer;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use atomic_write_file::AtomicWriteFile;
use serde::{Serialize, Serializer, ser::SerializeMap};

use crate::public_json::{PUBLIC_JSON_SCHEMA, PUBLIC_JSON_SCHEMA_VERSION};
use crate::{
    DisplayRecord, GuiError, InternalRecord, PoolKind, ProfileData, SharedRecord, UserData,
    is_valid_lottery_id,
};
use crate::{MapData, display_records};

const CSV_FIELDS: [&str; 23] = [
    "time",
    "global_pull_no",
    "pool_group",
    "pool_name",
    "item_name",
    "count",
    "roll_label",
    "secondary_item_name",
    "secondary_count",
    "lottery_id",
    "banner_id",
    "banner_name",
    "pull_no",
    "pool_pull_no",
    "pity_5_before",
    "ten_pull_progress",
    "hit_rarity",
    "rate_up_result",
    "pity_badge",
    "guarantee_5_before",
    "guarantee_5_after",
    "roll_points",
    "origin",
];

// Captures have no manual records or edits, so both formats use the same timeline.
pub fn export_capture(
    json: &Path,
    csv: &Path,
    records: Vec<InternalRecord>,
    locale: &str,
    today: &str,
) -> Result<usize, GuiError> {
    let map = crate::bundled_map(locale)?;
    let document = crate::PublicDocument::from_capture(records, map)?;
    map.validate_record_pools(&document.records)?;
    let user = UserData::default();
    let display = display_records(
        ProfileData {
            records: &document.records,
            user: &user,
            today,
        },
        map,
    )?;
    write_public_json(json, &display, &user, locale)?;
    write_csv(csv, &display, map)?;
    Ok(display.len())
}

pub fn export_public_json(
    path: &Path,
    data: ProfileData<'_>,
    map: &MapData,
    locale: &str,
) -> Result<(), GuiError> {
    let records = display_records(
        ProfileData {
            user: &UserData::default(),
            ..data
        },
        map,
    )?;
    write_public_json(path, &records, data.user, locale)
}

fn write_public_json(
    path: &Path,
    records: &[SharedRecord],
    user: &UserData,
    locale: &str,
) -> Result<(), GuiError> {
    let invalid_lottery_ids = records
        .iter()
        .rev()
        .filter(|record| {
            record.record_type == "monopoly"
                && match record.lottery_id.as_deref() {
                    Some(id) => !is_valid_lottery_id(id),
                    None => record.pool_kind != PoolKind::MonopolyLimited,
                }
        })
        .map(|record| record.record_id.as_str())
        .collect::<Vec<_>>();
    if !invalid_lottery_ids.is_empty() {
        return Err(GuiError::InvalidDocument(format!(
            "cannot export {PUBLIC_JSON_SCHEMA_VERSION}: monopoly records missing or invalid lottery_id: {}",
            invalid_lottery_ids.join(",")
        )));
    }
    let document = Export {
        info: ExportInfo {
            schema: PUBLIC_JSON_SCHEMA,
            schema_version: PUBLIC_JSON_SCHEMA_VERSION,
            export_app: "nte-gacha-exporter",
            export_app_version: env!("CARGO_PKG_VERSION"),
            export_timestamp: now_stamp(),
            locale,
            name_source: "localization_map",
            time_source: "decoded_dotnet_ticks",
            privacy: "sanitized",
        },
        nte: ExportData {
            list: records,
            user: (*user != UserData::default()).then_some(user),
        },
    };
    write_file(path, |out| {
        Ok(serde_json::to_writer_pretty(out, &document)?)
    })
}

#[derive(Serialize)]
struct Export<'a> {
    info: ExportInfo<'a>,
    nte: ExportData<'a>,
}

#[derive(Serialize)]
struct ExportInfo<'a> {
    schema: &'static str,
    schema_version: &'static str,
    export_app: &'static str,
    export_app_version: &'static str,
    export_timestamp: u64,
    locale: &'a str,
    name_source: &'static str,
    time_source: &'static str,
    privacy: &'static str,
}

#[derive(Serialize)]
struct ExportData<'a> {
    #[serde(serialize_with = "serialize_records")]
    list: &'a [SharedRecord],
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<&'a UserData>,
}

fn serialize_records<S: Serializer>(
    list: &[SharedRecord],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(list.iter().rev().map(|record| PublicRecord(record)))
}

struct PublicRecord<'a>(&'a DisplayRecord);

impl Serialize for PublicRecord<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let record = self.0;
        let mut fields = serializer.serialize_map(None)?;
        fields.serialize_entry("record_id", &record.record_id)?;
        fields.serialize_entry("source_order", &record.source_order)?;
        fields.serialize_entry("record_type", &record.record_type)?;
        if let Some(time) = &record.time {
            fields.serialize_entry("time", time)?;
        }
        fields.serialize_entry("pool_id", &record.pool_id)?;
        if record.record_type == "monopoly" {
            fields.serialize_entry("lottery_id", &record.lottery_id)?;
        }
        fields.serialize_entry("pool_name", &record.pool_label)?;
        if record.banner_source.resolution_issue.is_none()
            && let Some(id) = &record.derived.banner_source_id
        {
            fields.serialize_entry("banner_id", id)?;
        }
        fields.serialize_entry("item_id", &record.reward.item_id)?;
        fields.serialize_entry("item_name", &record.reward.item_name)?;
        if let Some(rarity) = &record.reward.rarity {
            fields.serialize_entry("rarity", rarity)?;
        }
        if let Some(count) = &record.reward.count {
            fields.serialize_entry("count", count)?;
        }
        if let Some(points) = &record.reward.roll_points {
            fields.serialize_entry("roll_points", points)?;
        }
        if let Some(id) = &record.reward.roll_label_id {
            fields.serialize_entry("roll_label_id", id)?;
        }
        if let Some(label) = &record.reward.roll_label {
            fields.serialize_entry("roll_label", label)?;
        }
        if let Some(id) = &record.reward.secondary_item_id {
            fields.serialize_entry("secondary_item_id", id)?;
        }
        if let Some(name) = &record.reward.secondary_item_name {
            fields.serialize_entry("secondary_item_name", name)?;
        }
        if let Some(count) = &record.reward.secondary_count {
            fields.serialize_entry("secondary_count", count)?;
        }
        fields.end()
    }
}

pub fn export_csv(path: &Path, data: ProfileData<'_>, map: &MapData) -> Result<(), GuiError> {
    write_csv(path, &display_records(data, map)?, map)
}

pub(crate) fn write_csv(
    path: &Path,
    records: &[SharedRecord],
    map: &MapData,
) -> Result<(), GuiError> {
    write_file(path, |out| {
        let mut text = String::new();
        write_row(&mut text, CSV_FIELDS.map(|key| csv_header(map, key)));
        out.write_all(text.as_bytes())?;
        for record in records.iter().rev() {
            text.clear();
            let derived = &record.derived;
            let banner = record
                .banner_source
                .title
                .as_deref()
                .filter(|_| record.banner_source.resolution_issue.is_none());
            write_row(
                &mut text,
                [
                    record.time.as_deref().unwrap_or_default(),
                    number(derived.global_pull_no, &mut Buffer::new()),
                    map.pool_kind_label(record.pool_kind),
                    &record.pool_label,
                    &record.reward.item_name,
                    number(record.reward.count, &mut Buffer::new()),
                    record.reward.roll_label.as_deref().unwrap_or_default(),
                    record
                        .reward
                        .secondary_item_name
                        .as_deref()
                        .unwrap_or_default(),
                    number(record.reward.secondary_count, &mut Buffer::new()),
                    record.lottery_id.as_deref().unwrap_or_default(),
                    derived.banner_source_id.as_deref().unwrap_or_default(),
                    banner.unwrap_or_default(),
                    number(
                        derived
                            .pull_no_in_banner_source
                            .or(derived.pull_no_in_pool_kind),
                        &mut Buffer::new(),
                    ),
                    number(derived.pull_no_in_pool_kind, &mut Buffer::new()),
                    Buffer::new().format(derived.pity_5_before),
                    number(derived.ten_pull_progress_before, &mut Buffer::new()),
                    number(derived.hit_rarity, &mut Buffer::new()),
                    &json_label(derived.rate_up_result)?,
                    &json_label(&derived.pity_badge)?,
                    flag(derived.guarantee_5_before),
                    flag(derived.guarantee_5_after),
                    number(record.reward.roll_points, &mut Buffer::new()),
                    &json_label(record.origin)?,
                ],
            );
            out.write_all(text.as_bytes())?;
        }
        Ok(())
    })
}

fn number(value: Option<impl itoa::Integer>, buf: &mut Buffer) -> &str {
    value.map_or("", |n| buf.format(n))
}

fn flag(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "true",
        Some(false) => "false",
        None => "",
    }
}

fn json_label(value: impl Serialize) -> Result<String, GuiError> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(label) => Ok(label),
        _ => Ok(String::new()),
    }
}

fn write_row(text: &mut String, cells: [&str; CSV_FIELDS.len()]) {
    for (i, value) in cells.into_iter().enumerate() {
        if i != 0 {
            text.push(',');
        }
        if value
            .bytes()
            .any(|byte| matches!(byte, b',' | b'"' | b'\n' | b'\r'))
        {
            text.push('"');
            text.push_str(&value.replace('"', "\"\""));
            text.push('"');
        } else {
            text.push_str(value);
        }
    }
    text.push('\n');
}

fn csv_header<'a>(map: &'a MapData, field: &'a str) -> &'a str {
    map.csv_headers
        .get(field)
        .map(String::as_str)
        .unwrap_or(field)
}

pub const PROFILE_FILES: [&str; 4] = ["profile.json", "records.json", "last-run.json", "user.json"];

pub fn prepare_export_path(path: &Path) -> Result<(), GuiError> {
    let absolute = std::path::absolute(path)?;
    let Some(parent) = absolute.parent() else {
        return Ok(());
    };
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .trim_end_matches([' ', '.'])
            .to_ascii_lowercase()
    };
    // An existing file may have been given by its short name, such as `RECORD~1.JSO`.
    let file = name(&absolute.canonicalize().unwrap_or_else(|_| absolute.clone()));
    let dir = match parent.canonicalize() {
        Ok(dir) => dir,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => parent.to_owned(),
        Err(e) => return Err(e.into()),
    };
    let profile = dir.parent().is_some_and(|p| {
        name(p) == "profiles" && p.parent().is_some_and(|root| name(root) == "data")
    });
    if (profile && PROFILE_FILES.contains(&file.as_str()))
        || (name(&dir) == "data"
            && matches!(file.as_str(), "settings.json" | ".pending.json")
            && dir.join("profiles").is_dir())
    {
        return Err(GuiError::InvalidDocument(format!(
            "cannot overwrite application data: {}",
            path.display()
        )));
    }
    std::fs::create_dir_all(parent)?;
    Ok(())
}

fn write_file(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<AtomicWriteFile>) -> Result<(), GuiError>,
) -> Result<(), GuiError> {
    prepare_export_path(path)?;
    let mut out = BufWriter::new(AtomicWriteFile::open(path)?);
    write(&mut out)?;
    out.into_inner().map_err(|e| e.into_error())?.commit()?;
    Ok(())
}

fn now_stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_keeps_empty_columns_and_escapes_localized_text() {
        let mut cells = [""; CSV_FIELDS.len()];
        cells[1] = "道具,名稱";
        cells[2] = "A\"B";
        cells[3] = "第一行\r\n第二行";
        cells[22] = "manual";
        let mut text = String::new();
        write_row(&mut text, cells);
        assert!(text.starts_with(",\"道具,名稱\",\"A\"\"B\",\"第一行\r\n第二行\","));
        assert!(text.ends_with(",manual\n"));
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(text.as_bytes());
        let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(rows, [csv::StringRecord::from(cells.to_vec())]);
    }
}
