use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use atomic_write_file::AtomicWriteFile;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::public_json::{PUBLIC_JSON_SCHEMA, PUBLIC_JSON_SCHEMA_VERSION};
use crate::{DisplayRecord, GuiError, PoolKind, ProfileData, UserData, is_valid_lottery_id};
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

pub fn export_public_json(
    path: &Path,
    data: ProfileData<'_>,
    map: &MapData,
    locale: &str,
) -> Result<(), GuiError> {
    let no_user = UserData::default();
    let mut display_records = display_records(
        ProfileData {
            user: &no_user,
            ..data
        },
        map,
    )?;
    display_records.reverse();
    let invalid_lottery_ids = display_records
        .iter()
        .filter(|record| {
            record.record_type == "monopoly"
                && match record.lottery_id.as_deref() {
                    Some(id) => !is_valid_lottery_id(id),
                    None => record.pool_kind != PoolKind::MonopolyLimited,
                }
        })
        .map(|record| record.record_id.clone())
        .collect::<Vec<_>>();
    if !invalid_lottery_ids.is_empty() {
        return Err(GuiError::InvalidDocument(format!(
            "cannot export {PUBLIC_JSON_SCHEMA_VERSION}: monopoly records missing or invalid lottery_id: {}",
            invalid_lottery_ids.join(",")
        )));
    }
    let public_records = display_records
        .iter()
        .map(public_record)
        .collect::<Vec<_>>();
    let mut document = json!({
        "info": {
            "schema": PUBLIC_JSON_SCHEMA,
            "schema_version": PUBLIC_JSON_SCHEMA_VERSION,
            "export_app": "nte-gacha-exporter",
            "export_app_version": env!("CARGO_PKG_VERSION"),
            "export_timestamp": now_stamp(),
            "locale": locale,
            "name_source": "localization_map",
            "time_source": "decoded_dotnet_ticks",
            "privacy": "sanitized"
        },
        "nte": {
            "list": public_records
        }
    });
    if *data.user != no_user {
        document["nte"]["user"] = serde_json::to_value(data.user)?;
    }
    write_bytes(path, &serde_json::to_vec_pretty(&document)?)
}

pub fn export_csv(path: &Path, data: ProfileData<'_>, map: &MapData) -> Result<(), GuiError> {
    let mut display_records = display_records(data, map)?;
    display_records.reverse();
    let mut lines = Vec::new();
    let headers = CSV_FIELDS
        .iter()
        .map(|field| csv_cell(csv_header(map, field)))
        .collect::<Vec<_>>()
        .join(",");
    lines.push(headers);

    for display in display_records {
        let row = csv_row(&display, map)?;
        lines.push(
            CSV_FIELDS
                .iter()
                .map(|field| csv_cell(row_value(&row, field)))
                .collect::<Vec<_>>()
                .join(","),
        );
    }

    let mut text = lines.join("\n");
    text.push('\n');
    write_bytes(path, text.as_bytes())
}

fn public_record(display: &DisplayRecord) -> Value {
    let mut object = Map::new();
    object.insert("record_id".to_string(), json!(display.record_id));
    object.insert("source_order".to_string(), json!(display.source_order));
    object.insert("record_type".to_string(), json!(display.record_type));
    if let Some(time) = display.time.as_ref() {
        object.insert("time".to_string(), json!(time));
    }
    object.insert("pool_id".to_string(), json!(display.pool_id));
    if display.record_type == "monopoly" {
        object.insert("lottery_id".to_string(), json!(display.lottery_id));
    }
    object.insert("pool_name".to_string(), json!(display.pool_label));
    if display.banner_source.resolution_issue.is_none()
        && let Some(source_id) = display.derived.banner_source_id.as_ref()
    {
        object.insert("banner_id".to_string(), json!(source_id));
    }
    object.insert("item_id".to_string(), json!(display.item_id));
    object.insert("item_name".to_string(), json!(display.item_name));
    if let Some(rarity) = display.rarity {
        object.insert("rarity".to_string(), json!(rarity));
    }
    if let Some(count) = display.count {
        object.insert("count".to_string(), json!(count));
    }
    if let Some(roll_points) = display.roll_points {
        object.insert("roll_points".to_string(), json!(roll_points));
    }
    if let Some(roll_label_id) = display.roll_label_id.as_ref() {
        object.insert("roll_label_id".to_string(), json!(roll_label_id));
    }
    if let Some(roll_label) = display.roll_label.as_ref() {
        object.insert("roll_label".to_string(), json!(roll_label));
    }
    if let Some(secondary_item_id) = display.secondary_item_id.as_ref() {
        object.insert("secondary_item_id".to_string(), json!(secondary_item_id));
    }
    if let Some(secondary_item_name) = display.secondary_item_name.as_ref() {
        object.insert(
            "secondary_item_name".to_string(),
            json!(secondary_item_name),
        );
    }
    if let Some(secondary_count) = display.secondary_count {
        object.insert("secondary_count".to_string(), json!(secondary_count));
    }
    Value::Object(object)
}

struct CsvRow {
    time: String,
    global_pull_no: String,
    pool_group: String,
    pool_name: String,
    item_name: String,
    count: String,
    roll_label: String,
    secondary_item_name: String,
    secondary_count: String,
    lottery_id: String,
    banner_id: String,
    banner_name: String,
    pull_no: String,
    pool_pull_no: String,
    pity_5_before: String,
    ten_pull_progress: String,
    hit_rarity: String,
    rate_up_result: String,
    pity_badge: String,
    guarantee_5_before: String,
    guarantee_5_after: String,
    roll_points: String,
    origin: String,
}

fn csv_row(record: &DisplayRecord, map: &MapData) -> Result<CsvRow, GuiError> {
    Ok(CsvRow {
        time: record.time.clone().unwrap_or_default(),
        global_pull_no: record
            .derived
            .global_pull_no
            .map(|value| value.to_string())
            .unwrap_or_default(),
        pool_group: map.pool_kind_label(record.pool_kind),
        pool_name: record.pool_label.clone(),
        item_name: record.item_name.clone(),
        count: record
            .count
            .map(|value| value.to_string())
            .unwrap_or_default(),
        roll_label: record.roll_label.clone().unwrap_or_default(),
        secondary_item_name: record.secondary_item_name.clone().unwrap_or_default(),
        secondary_count: record
            .secondary_count
            .map(|value| value.to_string())
            .unwrap_or_default(),
        lottery_id: record.lottery_id.clone().unwrap_or_default(),
        banner_id: record.derived.banner_source_id.clone().unwrap_or_default(),
        banner_name: if record.banner_source.resolution_issue.is_some() {
            String::new()
        } else {
            record.banner_source.title.clone().unwrap_or_default()
        },
        pull_no: record
            .derived
            .pull_no_in_banner_source
            .or(record.derived.pull_no_in_pool_kind)
            .map(|value| value.to_string())
            .unwrap_or_default(),
        pool_pull_no: record
            .derived
            .pull_no_in_pool_kind
            .map(|value| value.to_string())
            .unwrap_or_default(),
        pity_5_before: record.derived.pity_5_before.to_string(),
        ten_pull_progress: record
            .derived
            .ten_pull_progress_before
            .map(|value| value.to_string())
            .unwrap_or_default(),
        hit_rarity: record
            .derived
            .hit_rarity
            .map(|value| value.to_string())
            .unwrap_or_default(),
        rate_up_result: json_label(record.derived.rate_up_result)?,
        pity_badge: record
            .derived
            .pity_badge
            .as_ref()
            .map(json_label)
            .transpose()?
            .unwrap_or_default(),
        guarantee_5_before: bool_cell(record.derived.guarantee_5_before),
        guarantee_5_after: bool_cell(record.derived.guarantee_5_after),
        roll_points: record
            .roll_points
            .map(|value| value.to_string())
            .unwrap_or_default(),
        origin: json_label(record.origin)?,
    })
}

fn row_value<'a>(row: &'a CsvRow, field: &str) -> &'a str {
    match field {
        "time" => &row.time,
        "global_pull_no" => &row.global_pull_no,
        "pool_group" => &row.pool_group,
        "pool_name" => &row.pool_name,
        "item_name" => &row.item_name,
        "count" => &row.count,
        "roll_label" => &row.roll_label,
        "secondary_item_name" => &row.secondary_item_name,
        "secondary_count" => &row.secondary_count,
        "lottery_id" => &row.lottery_id,
        "banner_id" => &row.banner_id,
        "banner_name" => &row.banner_name,
        "pull_no" => &row.pull_no,
        "pool_pull_no" => &row.pool_pull_no,
        "pity_5_before" => &row.pity_5_before,
        "ten_pull_progress" => &row.ten_pull_progress,
        "hit_rarity" => &row.hit_rarity,
        "rate_up_result" => &row.rate_up_result,
        "pity_badge" => &row.pity_badge,
        "guarantee_5_before" => &row.guarantee_5_before,
        "guarantee_5_after" => &row.guarantee_5_after,
        "roll_points" => &row.roll_points,
        "origin" => &row.origin,
        _ => "",
    }
}

fn json_label<T: Serialize>(value: T) -> Result<String, GuiError> {
    Ok(serde_json::to_value(value)?
        .as_str()
        .unwrap_or_default()
        .to_string())
}

fn bool_cell(value: Option<bool>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

fn csv_header<'a>(map: &'a MapData, field: &'a str) -> &'a str {
    map.csv_headers
        .get(field)
        .map(String::as_str)
        .unwrap_or(field)
}

fn csv_cell(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), GuiError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = AtomicWriteFile::open(path)?;
    file.write_all(bytes)?;
    file.commit()?;
    Ok(())
}

fn now_stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or_default()
}
