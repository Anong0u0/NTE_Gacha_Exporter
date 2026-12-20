use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::ops::AddAssign;

use crate::{InternalRecord, ManualRecord, PoolKind, UserData, classify_pool_id};

use super::change::{next_manual_number, now_micros};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UserMergeCounts {
    pub manual_added: u64,
    pub entries_added: u64,
}

impl AddAssign for UserMergeCounts {
    fn add_assign(&mut self, other: Self) {
        self.manual_added += other.manual_added;
        self.entries_added += other.entries_added;
    }
}

pub fn merge_imported_user_data(local: &mut UserData, incoming: UserData) -> UserMergeCounts {
    let mut counts = UserMergeCounts::default();
    let mut unmatched = local.manual.clone();
    for mut record in incoming.manual {
        if let Some(index) = unmatched
            .iter()
            .position(|existing| same_content(existing, &record))
        {
            unmatched.swap_remove(index);
            continue;
        }
        if local.manual.iter().any(|existing| existing.id == record.id) {
            record.id = format!("m{}", next_manual_number(local, now_micros()));
        }
        local.manual.push(record);
        counts.manual_added += 1;
    }
    counts.entries_added += keep_local(&mut local.edits, incoming.edits);
    counts.entries_added += keep_local(&mut local.five_pulls, incoming.five_pulls);
    counts.entries_added += keep_local(&mut local.current_pity, incoming.current_pity);
    for record_id in incoming.hidden {
        counts.entries_added += u64::from(local.hidden.insert(record_id));
    }
    counts
}

pub fn restore_user_data(local: &mut UserData, backup: UserData) -> UserMergeCounts {
    let mut counts = UserMergeCounts::default();
    for record in backup.manual {
        match local
            .manual
            .iter_mut()
            .find(|existing| existing.id == record.id)
        {
            Some(existing) => {
                counts.entries_added += u64::from(*existing != record);
                *existing = record;
            }
            None => {
                counts.manual_added += 1;
                local.manual.push(record);
            }
        }
    }
    counts.entries_added += take_backup(&mut local.edits, backup.edits);
    counts.entries_added += take_backup(&mut local.five_pulls, backup.five_pulls);
    counts.entries_added += take_backup(&mut local.current_pity, backup.current_pity);
    for record_id in backup.hidden {
        counts.entries_added += u64::from(local.hidden.insert(record_id));
    }
    counts
}

pub fn replace_manual_in_game_range(
    user: &mut UserData,
    records: &[InternalRecord],
) -> Vec<ManualRecord> {
    if user.manual.is_empty() {
        return Vec::new();
    }
    let mut ranges = BTreeMap::<PoolKind, (&str, &str)>::new();
    for record in records {
        let (Ok(pool_kind), Some(time)) =
            (classify_pool_id(&record.pool_id), record.time.as_deref())
        else {
            continue;
        };
        let range = ranges.entry(pool_kind).or_insert((time, time));
        range.0 = range.0.min(time);
        range.1 = range.1.max(time);
    }
    let (replaced, kept) = std::mem::take(&mut user.manual)
        .into_iter()
        .partition(|record| {
            let Some((from, to)) = ranges.get(&record.pool_kind) else {
                return false;
            };
            record.time.as_deref().is_some_and(|time| {
                let known = match time.len() {
                    ..=10 => 10,
                    // Entered without seconds
                    _ if time.ends_with(":00") => 16,
                    _ => from.len(),
                };
                time >= &from[..known] && time <= *to
            })
        });
    user.manual = kept;
    replaced
}

fn same_content(left: &ManualRecord, right: &ManualRecord) -> bool {
    *left
        == ManualRecord {
            id: left.id.clone(),
            ..right.clone()
        }
}

fn take_backup<K: Ord, V: PartialEq>(local: &mut BTreeMap<K, V>, backup: BTreeMap<K, V>) -> u64 {
    let mut changed = 0;
    for (key, value) in backup {
        changed += u64::from(local.get(&key) != Some(&value));
        local.insert(key, value);
    }
    changed
}

fn keep_local<K: Ord, V>(local: &mut BTreeMap<K, V>, incoming: BTreeMap<K, V>) -> u64 {
    let mut added = 0;
    for (key, value) in incoming {
        if let Entry::Vacant(entry) = local.entry(key) {
            entry.insert(value);
            added += 1;
        }
    }
    added
}
