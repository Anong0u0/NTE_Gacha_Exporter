use serde::Deserialize;
use serde_json::{Value, value::RawValue};
use sha2::{Digest, Sha256};

use crate::{
    GuiError, InternalRecord, MapData, PoolKind, UserData, canonicalize_items, classify_pool_id,
};

pub const PUBLIC_JSON_SCHEMA: &str = "nte-gacha-export";
pub const PUBLIC_JSON_SCHEMA_VERSION: &str = "2.2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicDocument {
    pub records: Vec<InternalRecord>,
    pub user: Option<UserData>,
}

pub fn is_valid_lottery_id(value: &str) -> bool {
    value.strip_prefix("Lottery_").is_some_and(|tail| {
        !tail.is_empty()
            && tail
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

pub fn public_record_id_from_material(material: &[&str]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(material.join("\x1f").as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn parse_public_document(
    document_text: &str,
    map: &MapData,
) -> Result<PublicDocument, GuiError> {
    #[derive(Deserialize)]
    struct Envelope<'a> {
        info: Value,
        #[serde(borrow)]
        nte: Body<'a>,
    }

    #[derive(Deserialize)]
    struct Body<'a> {
        #[serde(borrow)]
        list: Vec<&'a RawValue>,
        #[serde(flatten)]
        other: serde_json::Map<String, Value>,
    }

    // Borrow the array entries so only one record's JSON object is live at a time.
    // Malformed envelopes still get the same schema errors as in-memory documents.
    let Ok(input) = serde_json::from_str::<Envelope<'_>>(document_text) else {
        return parse_public_value(serde_json::from_str(document_text)?, map);
    };
    let version = schema_version(Some(&input.info))?;
    let mut records = Vec::with_capacity(input.nte.list.len());
    for raw in input.nte.list {
        // Project current records directly. Legacy banner resolution and the
        // distinction between a missing lottery_id and explicit null need the JSON.
        if version != "2.0"
            && raw.get().starts_with('{')
            && let Ok(mut record) = serde_json::from_str::<InternalRecord>(raw.get())
            && (record.lottery_id.is_some() || record.record_type == "fork")
        {
            require_text(&record.record_id, "record_id")?;
            normalize_record(&mut record)?;
            records.push(record);
        } else {
            let record = serde_json::from_str(raw.get())?;
            records.push(parse_record(&record, version, map)?);
        }
    }
    finish_document(records, version, input.nte.other.get("user"), map)
}

fn schema_version(info: Option<&Value>) -> Result<&str, GuiError> {
    let info = info
        .and_then(Value::as_object)
        .ok_or_else(|| GuiError::InvalidDocument("expected info object".to_string()))?;
    if info.get("schema").and_then(Value::as_str) != Some(PUBLIC_JSON_SCHEMA) {
        return Err(GuiError::InvalidDocument(format!(
            "info.schema must be {PUBLIC_JSON_SCHEMA}"
        )));
    }
    let schema_version = info
        .get("schema_version")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            GuiError::InvalidDocument("info.schema_version must be a string".to_string())
        })?;
    if !matches!(schema_version, "2.0" | "2.1" | PUBLIC_JSON_SCHEMA_VERSION) {
        return Err(GuiError::InvalidDocument(format!(
            "unsupported schema_version: {schema_version}"
        )));
    }
    Ok(schema_version)
}

fn parse_public_value(document: Value, map: &MapData) -> Result<PublicDocument, GuiError> {
    let schema_version = schema_version(document.get("info"))?;
    let records = document
        .get("nte")
        .and_then(|nte| nte.get("list"))
        .and_then(Value::as_array)
        .ok_or_else(|| GuiError::InvalidDocument("expected nte.list array".to_string()))?;

    let mut result = Vec::with_capacity(records.len());
    for record in records {
        result.push(parse_record(record, schema_version, map)?);
    }
    let user = document.get("nte").and_then(|nte| nte.get("user"));
    finish_document(result, schema_version, user, map)
}

fn finish_document(
    mut records: Vec<InternalRecord>,
    schema_version: &str,
    user: Option<&Value>,
    map: &MapData,
) -> Result<PublicDocument, GuiError> {
    let mut user = match user {
        Some(user) if schema_version == PUBLIC_JSON_SCHEMA_VERSION => {
            Some(UserData::deserialize(user)?)
        }
        _ => None,
    };
    canonicalize_items(&mut records, map);
    records.sort_by(crate::compare_records_chronological);
    crate::assign_record_ids(&mut records, user.as_mut())?;
    Ok(PublicDocument { records, user })
}

fn validate_record_type(
    record_type: &str,
    pool_id: &str,
    pool_kind: PoolKind,
) -> Result<(), GuiError> {
    let expected_record_type = match pool_kind {
        PoolKind::MonopolyLimited | PoolKind::MonopolyStandard => "monopoly",
        PoolKind::ForkLottery => "fork",
    };
    if record_type != expected_record_type {
        return Err(GuiError::InvalidDocument(format!(
            "record_type {record_type} does not match pool_id {pool_id}"
        )));
    }
    Ok(())
}

impl PublicDocument {
    pub fn from_capture(mut records: Vec<InternalRecord>, map: &MapData) -> Result<Self, GuiError> {
        for record in &mut records {
            normalize_record(record)?;
        }
        canonicalize_items(&mut records, map);
        crate::assign_record_ids(&mut records, None)?;
        Ok(Self {
            records,
            user: None,
        })
    }
}

fn normalize_record(record: &mut InternalRecord) -> Result<(), GuiError> {
    require_text(&record.pool_id, "pool_id")?;
    let kind = classify_pool_id(&record.pool_id)?;
    require_text(&record.record_type, "record_type")?;
    validate_record_type(&record.record_type, &record.pool_id, kind)?;
    match (kind, record.lottery_id.as_deref()) {
        (PoolKind::ForkLottery, _) => record.lottery_id = None,
        (PoolKind::MonopolyLimited, None) => {}
        (_, id) => validate_lottery(id.unwrap_or_default())?,
    }
    require_text(&record.item_id, "item_id")?;
    let (points, label) = crate::split_roll_points(record.roll_points);
    record.roll_points = points;
    if record.roll_label_id.is_none() {
        record.roll_label_id = label.map(str::to_owned);
    }
    Ok(())
}

fn validate_lottery(id: &str) -> Result<(), GuiError> {
    require_text(id, "lottery_id")?;
    if !is_valid_lottery_id(id) {
        return Err(GuiError::InvalidDocument(format!(
            "invalid lottery_id: {id}"
        )));
    }
    Ok(())
}

fn parse_record(
    value: &Value,
    schema_version: &str,
    map: &MapData,
) -> Result<InternalRecord, GuiError> {
    value
        .as_object()
        .ok_or_else(|| GuiError::InvalidDocument("record must be an object".to_string()))?;
    let record_id = required_text(value, "record_id")?;
    let pool_id = required_text(value, "pool_id")?;
    let pool_kind = classify_pool_id(&pool_id)?;
    let record_type = required_text(value, "record_type")?;
    validate_record_type(&record_type, &pool_id, pool_kind)?;
    let time = optional_text(value, "time");
    let lottery_id = match (schema_version, pool_kind) {
        ("2.0", _) => map.resolve_legacy_lottery_id(
            &pool_id,
            time.as_deref(),
            optional_text(value, "banner_id").as_deref(),
        )?,
        (_, PoolKind::ForkLottery) => None,
        ("2.2", PoolKind::MonopolyLimited) if value.get("lottery_id") == Some(&Value::Null) => None,
        _ => {
            let lottery_id = optional_text(value, "lottery_id").unwrap_or_default();
            validate_lottery(&lottery_id)?;
            Some(lottery_id)
        }
    };
    let item_id = required_text(value, "item_id")?;
    let count = optional_i64(value, "count");
    let (roll_points, label) = crate::split_roll_points(optional_i64(value, "roll_points"));
    let roll_label_id = optional_text(value, "roll_label_id").or_else(|| label.map(str::to_owned));
    let secondary_item_id = optional_text(value, "secondary_item_id");
    let secondary_count = optional_i64(value, "secondary_count");
    Ok(InternalRecord {
        record_id,
        source_order: required_u64(value, "source_order")?,
        record_type,
        time,
        pool_id,
        lottery_id,
        item_id,
        count,
        roll_points,
        roll_label_id,
        secondary_item_id,
        secondary_count,
    })
}

fn required_text(value: &Value, key: &str) -> Result<String, GuiError> {
    let text = optional_text(value, key).unwrap_or_default();
    require_text(&text, key)?;
    Ok(text)
}

fn require_text(text: &str, key: &str) -> Result<(), GuiError> {
    if text.trim().is_empty() {
        return Err(GuiError::InvalidDocument(format!(
            "record missing string field: {key}"
        )));
    }
    Ok(())
}

fn optional_text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn optional_i64(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64)
}

fn optional_u64(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

fn required_u64(value: &Value, key: &str) -> Result<u64, GuiError> {
    optional_u64(value, key)
        .ok_or_else(|| GuiError::InvalidDocument(format!("record missing u64 field: {key}")))
}
