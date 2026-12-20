use std::collections::{HashMap, hash_map::Entry};

use crate::{InternalRecord, MapData, public_record_id_from_material};

#[derive(Debug, Clone, Copy)]
pub struct RecordIdentityInput<'a> {
    pub record_type: &'a str,
    pub time: Option<&'a str>,
    pub pool_id: &'a str,
    pub item_id: &'a str,
    pub count: Option<i64>,
    pub roll_points: Option<i64>,
    pub roll_label_id: Option<&'a str>,
    pub secondary_item_id: Option<&'a str>,
    pub secondary_count: Option<i64>,
}

pub fn record_semantic_key(record: &InternalRecord) -> String {
    record_semantic_key_from_parts(RecordIdentityInput {
        record_type: &record.record_type,
        time: record.time.as_deref(),
        pool_id: &record.pool_id,
        item_id: &record.item_id,
        count: record.count,
        roll_points: record.roll_points,
        roll_label_id: record.roll_label_id.as_deref(),
        secondary_item_id: record.secondary_item_id.as_deref(),
        secondary_count: record.secondary_count,
    })
}

pub fn record_semantic_key_from_parts(input: RecordIdentityInput<'_>) -> String {
    fn number(value: Option<i64>, buf: &mut itoa::Buffer) -> &str {
        value.map_or("", |number| buf.format(number))
    }

    public_record_id_from_material(&[
        "semantic_v1",
        input.record_type,
        input.time.unwrap_or_default(),
        input.pool_id,
        input.item_id,
        number(input.count, &mut itoa::Buffer::new()),
        number(input.roll_points, &mut itoa::Buffer::new()),
        input.roll_label_id.unwrap_or_default(),
        input.secondary_item_id.unwrap_or_default(),
        number(input.secondary_count, &mut itoa::Buffer::new()),
    ])
}

pub fn stable_record_id_from_key(base_key: &str, occurrence: u64) -> String {
    if occurrence == 0 {
        return base_key.to_string();
    }
    public_record_id_from_material(&[
        base_key,
        "duplicate_occurrence",
        itoa::Buffer::new().format(occurrence),
    ])
}

pub fn canonicalize_records(records: &mut [InternalRecord], map: &MapData) {
    for record in &mut *records {
        let ids = std::iter::once(&mut record.item_id).chain(&mut record.secondary_item_id);
        for id in ids {
            let canonical = map.canonical_item_id(id);
            if canonical != id {
                *id = canonical.to_owned();
            }
        }
    }
    assign_record_ids(records);
}

pub fn assign_record_ids(records: &mut [InternalRecord]) {
    let mut seen = HashMap::<String, u64>::with_capacity(records.len());
    for record in records {
        match seen.entry(record_semantic_key(record)) {
            Entry::Vacant(first) => {
                if &record.record_id != first.key() {
                    record.record_id.clone_from(first.key());
                }
                first.insert(1);
            }
            Entry::Occupied(mut group) => {
                record.record_id = stable_record_id_from_key(group.key(), *group.get());
                *group.get_mut() += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(record_id: &str, time: &str, item_id: &str) -> InternalRecord {
        InternalRecord {
            record_id: record_id.to_string(),
            source_order: 0,
            record_type: "monopoly".to_string(),
            time: Some(time.to_string()),
            pool_id: "CardPool_NewRole".to_string(),
            lottery_id: Some("Lottery_Permanent".to_string()),
            item_id: item_id.to_string(),
            count: Some(1),
            roll_points: Some(6),
            roll_label_id: None,
            secondary_item_id: None,
            secondary_count: None,
        }
    }

    #[test]
    fn semantic_key_ignores_record_id_and_source_order() {
        let mut first = record("old", "2026-06-10 08:11:12", "fork_dustbin");
        let mut second = record("new", "2026-06-10 08:11:12", "fork_dustbin");
        first.source_order = 263;
        second.source_order = 643;
        second.lottery_id = Some("Lottery_Canhong".to_string());

        assert_eq!(record_semantic_key(&first), record_semantic_key(&second));
    }

    #[test]
    fn stable_record_ids_keep_true_duplicate_occurrences_distinct() {
        let mut records = vec![
            record("a", "2026-06-10 08:11:12", "fork_dustbin"),
            record("b", "2026-06-10 08:11:12", "fork_dustbin"),
        ];

        canonicalize_records(&mut records, crate::bundled_map("en").unwrap());

        assert_ne!(records[0].record_id, records[1].record_id);
        assert_eq!(records[0].record_id, record_semantic_key(&records[0]));
    }
}
