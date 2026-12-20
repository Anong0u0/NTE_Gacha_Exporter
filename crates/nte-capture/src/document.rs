use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::protocol::{ParsedRow, row_public_time};
use nte_core::{
    BannerResolveInput, GuiError, PUBLIC_JSON_SCHEMA, PUBLIC_JSON_SCHEMA_VERSION,
    RecordIdentityInput, compare_time_asc, is_valid_lottery_id, record_semantic_key_from_parts,
    stable_record_id_from_key,
};
use nte_core::{InternalRecord, MapData, RecordInput, bundled_map};

pub fn import_document<'a>(
    text: &'a str,
    locale: &str,
) -> anyhow::Result<Option<(RecordInput<'a>, &'static str)>> {
    #[derive(serde::Deserialize)]
    struct Header {
        info: Value,
    }
    #[derive(serde::Deserialize)]
    struct RawHeader {
        r#type: String,
    }

    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let trimmed = text.trim_start();
    // Probe just the headers. Even a single-line export can contain thousands of pulls.
    if serde_json::from_str::<Header>(trimmed)
        .is_ok_and(|header| header.info["schema"] == PUBLIC_JSON_SCHEMA)
    {
        return Ok(Some((RecordInput::PublicJson(text), "public_json")));
    }
    if let Some(first) = trimmed.lines().next()
        && serde_json::from_str::<RawHeader>(first)
            .is_ok_and(|header| header.r#type == "capture_start")
    {
        let rows = crate::parse_raw_capture(text.as_bytes())?;
        let capture = build_capture_import(&rows.rows, locale, 0)?;
        return Ok(Some((RecordInput::Capture(capture.records), "raw_jsonl")));
    }
    Ok(None)
}

pub struct CaptureRecordBuilder {
    map: &'static MapData,
    seen_record_ids: HashMap<String, u64>,
    next_source_order: u64,
}

struct CanonicalRow<'a> {
    source_index: usize,
    row: &'a ParsedRow,
    time: Option<String>,
    lottery_id: Option<String>,
    item_id: &'a str,
    secondary_item_id: Option<&'a str>,
}

impl CaptureRecordBuilder {
    pub fn new(locale: &str) -> Result<Self, GuiError> {
        Ok(Self {
            map: bundled_map(locale)?,
            seen_record_ids: HashMap::new(),
            next_source_order: 0,
        })
    }

    pub fn build_record(&mut self, row: &ParsedRow) -> Value {
        let canonical = canonical_row(0, row, self.map);
        let record_id = next_record_id(&mut self.seen_record_ids, &record_key(&canonical));
        let source_order = self.next_source_order;
        self.next_source_order += 1;
        public_record(self.map, &canonical, record_id, source_order)
    }

    pub fn record_key(&self, row: &ParsedRow) -> String {
        record_key(&canonical_row(0, row, self.map))
    }
}

fn next_record_id(seen: &mut HashMap<String, u64>, key: &str) -> String {
    let occurrence = seen.entry(key.to_owned()).or_default();
    let id = stable_record_id_from_key(key, *occurrence);
    *occurrence += 1;
    id
}

fn canonical_rows<'a>(
    rows: impl IntoIterator<Item = &'a ParsedRow>,
    map: &'a MapData,
) -> Result<Vec<CanonicalRow<'a>>, GuiError> {
    let mut canonical_rows = rows
        .into_iter()
        .enumerate()
        .map(|(source_index, row)| canonical_row(source_index, row, map))
        .collect::<Vec<_>>();
    let invalid_lottery_ids = canonical_rows
        .iter()
        .filter(|row| {
            row.row.record_type.as_str() == "monopoly"
                && match row.lottery_id.as_deref() {
                    Some(id) => !is_valid_lottery_id(id),
                    None => row.row.pool_id.as_deref() != Some("CardPool_Character"),
                }
        })
        .map(|row| row.source_index.to_string())
        .collect::<Vec<_>>();
    if !invalid_lottery_ids.is_empty() {
        return Err(GuiError::InvalidDocument(format!(
            "monopoly rows missing or invalid lottery_id after legacy fallback: {}",
            invalid_lottery_ids.join(",")
        )));
    }
    canonical_rows.sort_by(compare_canonical_rows_chronological);
    Ok(canonical_rows)
}

pub struct CaptureImport {
    pub records: Vec<InternalRecord>,
    pub latest: Vec<Value>,
}

pub fn build_capture_import<'a>(
    rows: impl IntoIterator<Item = &'a ParsedRow>,
    locale: &str,
    preview_limit: usize,
) -> Result<CaptureImport, GuiError> {
    let map = bundled_map(locale)?;
    let rows = canonical_rows(rows, map)?;
    let first_preview = rows.len().saturating_sub(preview_limit);
    let mut latest = Vec::with_capacity(rows.len().min(preview_limit));
    let mut seen = HashMap::with_capacity(rows.len());
    let mut records = Vec::with_capacity(rows.len());
    for (index, row) in rows.into_iter().enumerate() {
        let record_id = next_record_id(&mut seen, &record_key(&row));
        let source_order = index as u64;
        if index >= first_preview {
            latest.push(public_record(map, &row, record_id.clone(), source_order));
        }

        records.push(InternalRecord {
            record_id,
            source_order,
            record_type: row.row.record_type.as_str().to_owned(),
            time: row.time,
            pool_id: row.row.pool_id.clone().unwrap_or_default(),
            lottery_id: row.lottery_id,
            item_id: row.item_id.to_owned(),
            count: Some(i64::from(row.row.count)),
            roll_points: row.row.roll_points.map(i64::from),
            roll_label_id: row.row.roll_label_id.clone().filter(|id| !id.is_empty()),
            secondary_item_id: row
                .secondary_item_id
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
            secondary_count: row
                .secondary_item_id
                .and(row.row.secondary_count.map(i64::from)),
        });
    }
    latest.reverse();
    Ok(CaptureImport { records, latest })
}

pub fn build_capture_document(rows: &[ParsedRow], locale: &str) -> Result<Value, GuiError> {
    let map = bundled_map(locale)?;
    let canonical_rows = canonical_rows(rows, map)?;
    let records = canonical_rows
        .iter()
        .zip(record_ids(&canonical_rows))
        .enumerate()
        .map(|(source_order, (row, record_id))| {
            public_record(map, row, record_id, source_order as u64)
        })
        .collect::<Vec<_>>();
    let mut document = json!({
        "info": {
            "schema": PUBLIC_JSON_SCHEMA,
            "schema_version": PUBLIC_JSON_SCHEMA_VERSION,
            "export_app": "nte-gacha-exporter-desktop",
            "export_app_version": env!("CARGO_PKG_VERSION"),
            "export_timestamp": now_stamp(),
            "locale": locale,
            "name_source": "localization_map",
            "time_source": "decoded_dotnet_ticks",
            "privacy": "sanitized"
        },
        "nte": {}
    });
    document["nte"]["list"] = Value::Array(records);
    Ok(document)
}

fn canonical_row<'a>(
    source_index: usize,
    row: &'a ParsedRow,
    map: &'a MapData,
) -> CanonicalRow<'a> {
    let time = row_public_time(row);
    let lottery_id = row.lottery_id.clone().or_else(|| {
        let pool_id = row.pool_id.as_deref()?;
        map.resolve_legacy_lottery_id(pool_id, time.as_deref(), None)
            .ok()
            .flatten()
    });
    let item_id = map.canonical_item_id(&row.item_id);
    CanonicalRow {
        source_index,
        row,
        time,
        lottery_id,
        item_id,
        secondary_item_id: row
            .secondary_item_id
            .as_deref()
            .map(|value| map.canonical_item_id(value))
            .filter(|secondary| *secondary != item_id),
    }
}

fn public_record(
    map: &MapData,
    row: &CanonicalRow<'_>,
    record_id: String,
    source_order: u64,
) -> Value {
    let mut object = Map::new();
    insert_string(&mut object, "record_id", record_id);
    object.insert("source_order".to_string(), json!(source_order));
    insert_string(&mut object, "record_type", row.row.record_type.as_str());
    insert_opt_string(&mut object, "time", row.time.as_deref());
    insert_opt_string(&mut object, "pool_id", row.row.pool_id.as_deref());
    if row.row.record_type.as_str() == "monopoly" {
        object.insert("lottery_id".to_string(), json!(row.lottery_id));
    }
    if let Some(pool_id) = row.row.pool_id.as_deref()
        && let Ok(banner) = map.banner_source(BannerResolveInput {
            pool_id,
            lottery_id: row.lottery_id.as_deref(),
        })
    {
        insert_string(&mut object, "banner_id", &banner.source_id);
    }
    insert_string(&mut object, "item_id", row.item_id);
    if let Some(rarity) = map.item_rarity(row.item_id) {
        object.insert("rarity".to_string(), json!(rarity));
    }
    object.insert("count".to_string(), json!(row.row.count));
    if let Some(roll_points) = row.row.roll_points {
        object.insert("roll_points".to_string(), json!(roll_points));
    }
    insert_opt_string(
        &mut object,
        "roll_label_id",
        row.row.roll_label_id.as_deref(),
    );
    if let Some(secondary_item_id) = row.secondary_item_id {
        insert_string(&mut object, "secondary_item_id", secondary_item_id);
        if let Some(secondary_count) = row.row.secondary_count {
            object.insert("secondary_count".to_string(), json!(secondary_count));
        }
    }
    Value::Object(object)
}

fn record_ids(rows: &[CanonicalRow<'_>]) -> impl Iterator<Item = String> {
    let mut seen = HashMap::with_capacity(rows.len());
    rows.iter()
        .map(move |row| next_record_id(&mut seen, &record_key(row)))
}

fn record_key(row: &CanonicalRow<'_>) -> String {
    let secondary_item_id = row.secondary_item_id;
    let secondary_count = secondary_item_id
        .as_ref()
        .and(row.row.secondary_count.map(i64::from));
    record_semantic_key_from_parts(RecordIdentityInput {
        record_type: row.row.record_type.as_str(),
        time: row.time.as_deref(),
        pool_id: row.row.pool_id.as_deref().unwrap_or_default(),
        item_id: row.item_id,
        count: Some(i64::from(row.row.count)),
        roll_points: row.row.roll_points.map(i64::from),
        roll_label_id: row.row.roll_label_id.as_deref(),
        secondary_item_id,
        secondary_count,
    })
}

fn compare_canonical_rows_chronological(
    left: &CanonicalRow<'_>,
    right: &CanonicalRow<'_>,
) -> std::cmp::Ordering {
    compare_time_asc(left.time.as_deref(), right.time.as_deref())
        .then_with(|| right.source_index.cmp(&left.source_index))
}

fn insert_string(object: &mut Map<String, Value>, key: &str, value: impl Into<String>) {
    let value = value.into();
    if !value.is_empty() {
        object.insert(key.to_string(), Value::String(value));
    }
}

fn insert_opt_string(object: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        object.insert(key.to_string(), Value::String(value.to_owned()));
    }
}

fn now_stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
