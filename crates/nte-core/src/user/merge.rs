use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::ops::AddAssign;

use crate::{ManualRecord, MapData, ProfileData, UserData, classify_pool_id};

use super::change::{next_manual_number, now_micros};
use super::problems::is_canonical_time;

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

#[derive(Default)]
pub struct ManualMatches<'a> {
    pub by_game: HashMap<&'a str, &'a ManualRecord>,
    pub ambiguous: usize,
}

// A match is a property of the current view. A later capture may add another
// identical pull, so keep both sources and recompute the pairing from all rows.
pub fn manual_matches<'a>(data: ProfileData<'a>, map: &MapData) -> ManualMatches<'a> {
    let mut games = HashMap::<_, Vec<_>>::new();
    for manual in &data.user.manual {
        // Minute-only input is persisted with zero seconds.
        if let Some(time) = manual.time.as_deref()
            && !time.ends_with(":00")
            && is_canonical_time(time)
        {
            games.entry(time).or_default();
        }
    }
    if games.is_empty() || data.records.is_empty() {
        return ManualMatches::default();
    }
    for game in data.records {
        if let Some(rows) = game.time.as_deref().and_then(|time| games.get_mut(time))
            && !data.user.hidden.contains(&game.record_id)
            && !data.user.edits.contains_key(&game.record_id)
        {
            rows.push(game);
        }
    }
    let periods = data
        .user
        .manual
        .iter()
        .any(|m| m.occurrence_id.is_some())
        .then(|| map.resolve_banner_occurrences(data.records));
    let mut claims = HashMap::new();
    let mut matches = ManualMatches::default();
    for manual in &data.user.manual {
        let Some(rows) = manual.time.as_deref().and_then(|time| games.get(time)) else {
            continue;
        };
        let item = map.canonical_item_id(&manual.item_id);
        let (points, label) = crate::split_roll_points(manual.roll_points);
        let mut count = 0;
        let mut candidate = None;
        for game in rows {
            if game.item_id == item
                && classify_pool_id(&game.pool_id).ok() == Some(manual.pool_kind)
                && game.roll_label_id.as_deref() == label
                && (points.is_none() || points == game.roll_points)
                && (manual.count.is_none() || manual.count == game.count)
                && manual.occurrence_id.as_ref().is_none_or(|id| {
                    periods
                        .as_ref()
                        .and_then(|all| all.get(game.record_id.as_str()))
                        .and_then(|period| period.occurrence_id.as_ref())
                        == Some(id)
                })
            {
                let id = game.record_id.as_str();
                *claims.entry(id).or_insert(0usize) += 1;
                candidate = Some(id);
                count += 1;
            }
        }
        if let Some(id) = candidate {
            matches.ambiguous += 1;
            if count == 1 {
                matches.by_game.insert(id, manual);
            }
        }
    }
    // The game row must also have exactly one claimant.
    matches.by_game.retain(|id, _| claims[id] == 1);
    matches.ambiguous -= matches.by_game.len();
    matches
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
