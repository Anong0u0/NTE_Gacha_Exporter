use std::collections::{HashMap, HashSet};

use crate::{GuiError, InternalRecord, MapData, UserData, public_record_id_from_material};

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

pub fn canonicalize_items(records: &mut [InternalRecord], map: &MapData) {
    for record in &mut *records {
        let ids = std::iter::once(&mut record.item_id).chain(&mut record.secondary_item_id);
        for id in ids {
            let canonical = map.canonical_item_id(id);
            if canonical != id {
                *id = canonical.to_owned();
            }
        }
    }
}

impl UserData {
    pub fn remap_record_ids(&mut self, ids: &HashMap<String, String>) {
        if ids.is_empty() {
            return;
        }
        let mapped = |id: String| ids.get(&id).cloned().unwrap_or(id);
        self.edits = std::mem::take(&mut self.edits)
            .into_iter()
            .map(|(id, edit)| (mapped(id), edit))
            .collect();
        self.hidden = std::mem::take(&mut self.hidden)
            .into_iter()
            .map(mapped)
            .collect();
        self.five_pulls = std::mem::take(&mut self.five_pulls)
            .into_iter()
            .map(|(id, pulls)| (mapped(id), pulls))
            .collect();
    }
}

// Export order can differ from the order in which identical pulls were acquired.
// Keep valid occurrence IDs and use the remaining slots for old or noncanonical IDs.
pub fn assign_record_ids(
    records: &mut [InternalRecord],
    user: Option<&mut UserData>,
) -> Result<(), GuiError> {
    let mut groups = HashMap::<_, (usize, Vec<usize>)>::with_capacity(records.len());
    let mut referenced = HashSet::new();
    for (i, record) in records.iter().enumerate() {
        let id = &record.record_id;
        if user.as_ref().is_some_and(|u| {
            u.edits.contains_key(id) || u.hidden.contains(id) || u.five_pulls.contains_key(id)
        }) && !referenced.insert(id.clone())
        {
            return Err(GuiError::InvalidDocument(format!(
                "ambiguous record_id: {id}"
            )));
        }
        groups
            .entry(record_semantic_key(record))
            .and_modify(|(_, more)| more.push(i))
            .or_insert_with(|| (i, Vec::new()));
    }
    let mut changed = HashMap::new();
    let mut assign = |record: &mut InternalRecord, id: String| {
        let old = std::mem::replace(&mut record.record_id, id);
        if referenced.contains(&old) {
            changed.insert(old, record.record_id.clone());
        }
    };
    for (key, (first, more)) in groups {
        if more.is_empty() {
            if records[first].record_id != key {
                assign(&mut records[first], key);
            }
            continue;
        }
        let slots: Vec<_> = (0..=more.len())
            .map(|i| stable_record_id_from_key(&key, i as u64))
            .collect();
        let mut available: HashSet<_> = slots.iter().collect();
        let missing = std::iter::once(first)
            .chain(more)
            .filter(|&i| !available.remove(&records[i].record_id))
            .collect::<Vec<_>>();
        for (i, id) in missing
            .into_iter()
            .zip(slots.iter().filter(|id| available.contains(id)))
        {
            assign(&mut records[i], id.clone());
        }
    }
    if let Some(user) = user {
        user.remap_record_ids(&changed);
    }
    Ok(())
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

        canonicalize_items(&mut records, crate::bundled_map("en").unwrap());

        assign_record_ids(&mut records, None).unwrap();
        assert_ne!(records[0].record_id, records[1].record_id);
        assert_eq!(records[0].record_id, record_semantic_key(&records[0]));
    }

    #[test]
    fn rekeyed_import_transfers_all_references_and_rejects_ambiguous_ids() {
        let old = "legacy".to_string();
        let mut user = UserData {
            edits: [(old.clone(), crate::RecordEdit::default())].into(),
            hidden: [old.clone()].into(),
            five_pulls: [(old.clone(), 41)].into(),
            ..UserData::default()
        };
        let mut row = record(&old, "2026-05-01 10:00:00", "1010");
        assert!(assign_record_ids(&mut [row.clone(), row.clone()], Some(&mut user)).is_err());
        assign_record_ids(std::slice::from_mut(&mut row), Some(&mut user)).unwrap();
        assert_ne!(row.record_id, old);
        assert!(user.hidden.contains(&row.record_id));
        assert!(user.edits.contains_key(&row.record_id));
        assert_eq!(user.five_pulls[&row.record_id], 41);
    }
}
