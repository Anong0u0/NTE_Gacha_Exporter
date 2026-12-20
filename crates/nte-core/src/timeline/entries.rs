use std::collections::{BTreeMap, HashSet};
use std::ops::Deref;
use std::sync::Arc;

use crate::{
    BannerOccurrenceResolution, GuiError, InternalRecord, ManualRecord, MapData, PoolKind,
    ResolvedBannerOccurrence, classify_pool_id, compare_records_for_analysis,
};

use super::{POOL_KINDS, ProfileData, counts_as_pull, hit_rarity_for_pity};

const UNKNOWN_FORK_POOL_ID: &str = "ForkLottery_";
const NO_TIME_KEY: &str = "\u{10FFFF}";

#[derive(Debug, Clone)]
pub(crate) struct UserOccurrence {
    pub occurrence_id: String,
    pub pool_kind: PoolKind,
    pub source_id: String,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub version: Option<String>,
}

impl UserOccurrence {
    pub(crate) fn resolved(&self) -> ResolvedBannerOccurrence {
        ResolvedBannerOccurrence {
            occurrence_id: Some(self.occurrence_id.clone()),
            source_id: Some(self.source_id.clone()),
            resolution_source: BannerOccurrenceResolution::Catalog,
            reason: None,
            version: self.version.clone(),
            active_from: self.active_from.clone(),
            active_until: self.active_until.clone(),
        }
    }

    pub(crate) fn contains(&self, time: &str) -> bool {
        let (Some(from), Some(until)) = (self.active_from.as_deref(), self.active_until.as_deref())
        else {
            return false;
        };
        if time.len() <= 10 {
            return time >= &from[..from.len().min(10)] && time <= &until[..until.len().min(10)];
        }
        from <= time && time < until
    }
}

pub(crate) fn user_occurrences(map: &MapData) -> Vec<UserOccurrence> {
    map.banner_occurrences
        .iter()
        .filter_map(|occurrence| {
            let source = map.banner_sources.get(&occurrence.source_id)?;
            Some(UserOccurrence {
                occurrence_id: occurrence.occurrence_id.clone(),
                pool_kind: classify_pool_id(&source.pool_id).ok()?,
                source_id: occurrence.source_id.clone(),
                active_from: occurrence.active_from.clone(),
                active_until: occurrence.active_until.clone(),
                version: occurrence.version.clone(),
            })
        })
        .collect()
}

// Keep the common game entry small even when a manual edit owns a full record.
pub(super) enum EffectiveRecord<'a> {
    Game(&'a InternalRecord),
    Edited {
        original: &'a InternalRecord,
        record: Box<InternalRecord>,
    },
    Manual(Box<InternalRecord>),
}

impl Deref for EffectiveRecord<'_> {
    type Target = InternalRecord;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Game(record) => record,
            Self::Edited { record, .. } | Self::Manual(record) => record,
        }
    }
}

pub(super) struct Entry<'a> {
    pub record: EffectiveRecord<'a>,
    pub pool_kind: PoolKind,
    manual_key: Option<String>,
    occurrence: Option<&'a UserOccurrence>,
    pub manual: Option<&'a ManualRecord>,
    pub matched_manual: Option<&'a ManualRecord>,
    pub edited: bool,
    pub hidden: bool,
    pub counts: bool,
    pub gift: bool,
    pub detail: bool,
    pub hit: Option<u8>,
    pub five_pulls: Option<u64>,
}

impl Entry<'_> {
    pub(super) fn key(&self) -> &str {
        self.manual_key
            .as_deref()
            .or(self.record.time.as_deref())
            .unwrap_or(NO_TIME_KEY)
    }
}

pub(crate) struct Entries<'a> {
    pub(super) entries: Vec<Entry<'a>>,
    pub(super) orders: BTreeMap<PoolKind, Vec<usize>>,
    pub(super) game_from: BTreeMap<PoolKind, String>,
}

pub(crate) fn build_entries<'a>(
    data: ProfileData<'a>,
    map: &MapData,
    occurrences: &'a [UserOccurrence],
) -> Result<Entries<'a>, GuiError> {
    let matches = crate::manual_matches(data, map);
    let paired = matches
        .by_game
        .values()
        .map(|m| m.id.as_str())
        .collect::<HashSet<_>>();
    let mut originals = data.records.iter().collect::<Vec<_>>();
    originals.sort_by(|left, right| compare_records_for_analysis(left, right));
    let mut entries = Vec::with_capacity(originals.len() + data.user.manual.len());
    let game_from = game_from(data)?;
    for original in originals {
        let record = effective_record(original, data);
        let pool_kind = classify_pool_id(&record.pool_id)?;
        let id = &record.record_id;
        let hidden = data.user.hidden.contains(id);
        let counts = !hidden && counts_as_pull(&record);
        entries.push(Entry {
            manual_key: None,
            occurrence: None,
            manual: None,
            matched_manual: matches.by_game.get(id.as_str()).copied(),
            edited: data.user.edits.contains_key(id) || data.user.five_pulls.contains_key(id),
            hidden,
            counts,
            gift: counts_as_gift(&record),
            detail: true,
            hit: counts
                .then(|| hit_rarity_for_pity(map, &record.item_id, pool_kind))
                .flatten(),
            five_pulls: data.user.five_pulls.get(id).copied(),
            pool_kind,
            record,
        });
    }
    for manual in &data.user.manual {
        if paired.contains(manual.id.as_str()) {
            continue;
        }
        let occurrence = manual_occurrence(manual, occurrences);
        let record = manual_record(manual, occurrence, map);
        let (counts, gift) = (counts_as_pull(&record), counts_as_gift(&record));
        let hit = counts
            .then(|| hit_rarity_for_pity(map, &record.item_id, manual.pool_kind))
            .flatten();
        let key = manual_key(
            manual,
            hit == Some(5),
            occurrence,
            game_from.get(&manual.pool_kind).map(String::as_str),
            data.today,
        );
        entries.push(Entry {
            record: EffectiveRecord::Manual(Box::new(record)),
            pool_kind: manual.pool_kind,
            manual_key: Some(key),
            occurrence,
            manual: Some(manual),
            matched_manual: None,
            edited: false,
            hidden: false,
            counts,
            gift,
            detail: manual.detail,
            hit,
            five_pulls: manual.pulls,
        });
    }
    let orders = POOL_KINDS
        .into_iter()
        .map(|kind| (kind, pool_order(&entries, kind)))
        .collect();
    Ok(Entries {
        entries,
        orders,
        game_from,
    })
}

pub(crate) fn game_from(data: ProfileData<'_>) -> Result<BTreeMap<PoolKind, String>, GuiError> {
    let mut starts = BTreeMap::<PoolKind, String>::new();
    for record in data.records {
        let time = data
            .user
            .edits
            .get(&record.record_id)
            .and_then(|edit| edit.time.as_deref())
            .or(record.time.as_deref());
        let Some(time) = time else {
            continue;
        };
        let first = starts
            .entry(classify_pool_id(&record.pool_id)?)
            .or_insert_with(|| time.to_string());
        if time < first.as_str() {
            *first = time.to_string();
        }
    }
    Ok(starts)
}

impl Entries<'_> {
    pub(super) fn resolve_occurrences(
        &self,
        map: &MapData,
    ) -> Result<Vec<Arc<ResolvedBannerOccurrence>>, GuiError> {
        let game = self.entries.iter().filter(|entry| entry.manual.is_none());
        let mut resolved = map.resolve_banner_occurrences(game.map(|entry| &*entry.record));
        self.entries
            .iter()
            .map(|entry| {
                if entry.manual.is_some() {
                    return Ok(Arc::new(entry.occurrence.map_or_else(
                        unresolved_manual_occurrence,
                        UserOccurrence::resolved,
                    )));
                }
                let id = &entry.record.record_id;
                resolved.remove(id.as_str()).ok_or_else(|| {
                    GuiError::InvalidDocument(format!("banner occurrence missing: {id}"))
                })
            })
            .collect()
    }
}

fn effective_record<'a>(
    original: &'a InternalRecord,
    data: ProfileData<'_>,
) -> EffectiveRecord<'a> {
    let Some(edit) = data.user.edits.get(&original.record_id) else {
        return EffectiveRecord::Game(original);
    };
    let mut record = Box::new(original.clone());
    if let Some(item_id) = &edit.item_id {
        record.item_id.clone_from(item_id);
    }
    if let Some(time) = &edit.time {
        record.time = Some(time.clone());
    }
    EffectiveRecord::Edited { original, record }
}

fn counts_as_gift(record: &InternalRecord) -> bool {
    record.roll_label_id.as_deref() == Some(crate::NonPullRoll::Gift.label_id())
}

fn pool_order(entries: &[Entry<'_>], kind: PoolKind) -> Vec<usize> {
    let mut manual = Vec::new();
    let mut game = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        match (entry.pool_kind == kind, entry.manual) {
            (true, Some(_)) => manual.push(index),
            (true, None) => game.push(index),
            _ => {}
        }
    }
    manual.sort_by(|&left, &right| {
        let (a, b) = (&entries[left], &entries[right]);
        let (a_timed, b_timed) = (a.record.time.is_some(), b.record.time.is_some());
        (a.key(), a_timed).cmp(&(b.key(), b_timed)).then_with(|| {
            let (a_seq, b_seq) = (manual_seq(a), manual_seq(b));
            if a_timed {
                a_seq.cmp(&b_seq)
            } else {
                b_seq.cmp(&a_seq)
            }
        })
    });
    manual.extend(game);
    manual.sort_by(|&left, &right| entries[left].key().cmp(entries[right].key()));
    manual
}

fn manual_seq<'a>(entry: &'a Entry<'_>) -> (u64, &'a str) {
    let id = entry.record.record_id.as_str();
    let number = id
        .strip_prefix('m')
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(u64::MAX);
    (number, id)
}

fn manual_occurrence<'o>(
    manual: &ManualRecord,
    occurrences: &'o [UserOccurrence],
) -> Option<&'o UserOccurrence> {
    let in_pool = || {
        occurrences
            .iter()
            .filter(|o| o.pool_kind == manual.pool_kind)
    };
    if manual.pool_kind == PoolKind::MonopolyStandard {
        return in_pool().next();
    }
    if let Some(id) = manual.occurrence_id.as_deref() {
        return in_pool().find(|o| o.occurrence_id == id);
    }
    let time = manual.time.as_deref()?;
    let mut matches = in_pool().filter(|o| o.contains(time));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn manual_record(
    manual: &ManualRecord,
    occurrence: Option<&UserOccurrence>,
    map: &MapData,
) -> InternalRecord {
    let source_id = occurrence.map(|o| o.source_id.clone());
    let (record_type, pool_id, lottery_id) = match manual.pool_kind {
        PoolKind::MonopolyLimited => ("monopoly", "CardPool_Character".to_string(), source_id),
        PoolKind::MonopolyStandard => (
            "monopoly",
            "CardPool_NewRole".to_string(),
            Some(source_id.unwrap_or_else(|| "Lottery_Permanent".to_string())),
        ),
        PoolKind::ForkLottery => (
            "fork",
            source_id.unwrap_or_else(|| UNKNOWN_FORK_POOL_ID.to_string()),
            None,
        ),
    };
    let (roll_points, label) = crate::split_roll_points(manual.roll_points);
    InternalRecord {
        record_id: manual.id.clone(),
        source_order: 0,
        record_type: record_type.to_string(),
        time: manual.time.clone(),
        pool_id,
        lottery_id,
        item_id: map.canonical_item_id(&manual.item_id).to_string(),
        count: manual.count,
        roll_points,
        roll_label_id: label.map(str::to_owned),
        secondary_item_id: None,
        secondary_count: None,
    }
}

fn unresolved_manual_occurrence() -> ResolvedBannerOccurrence {
    ResolvedBannerOccurrence {
        occurrence_id: None,
        source_id: None,
        resolution_source: BannerOccurrenceResolution::Unresolved,
        reason: Some("manual record has no banner period".to_string()),
        version: None,
        active_from: None,
        active_until: None,
    }
}

fn manual_key(
    manual: &ManualRecord,
    five: bool,
    occurrence: Option<&UserOccurrence>,
    game_from: Option<&str>,
    today: &str,
) -> String {
    if let Some(time) = manual.time.as_deref() {
        let late = if five && manual.batch.is_none() {
            "~"
        } else {
            ""
        };
        return match time.split_once(' ') {
            Some((date, clock)) => format!("{date} {}{late}", pad_clock(clock)),
            None if late.is_empty() => format!("{time} 00:00:00"),
            None => format!("{time}{late}"),
        };
    }
    let Some(occurrence) = occurrence.filter(|o| o.pool_kind != PoolKind::MonopolyStandard) else {
        return String::new();
    };
    let (Some(from), Some(until)) = (
        occurrence.active_from.as_deref(),
        occurrence.active_until.as_deref(),
    ) else {
        return String::new();
    };
    if let Some(cut) = game_from
        && from < cut
        && until > cut
    {
        return one_second_before(cut);
    }
    let now = format!("{today} 23:59:59");
    if until < now.as_str() {
        until.to_string()
    } else {
        now
    }
}

fn pad_clock(clock: &str) -> String {
    let mut padded = format!("{clock}:00");
    padded.truncate(8);
    padded
}

fn one_second_before(time: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(time.get(..19).unwrap_or(time), "%Y-%m-%d %H:%M:%S")
        .map(|value| {
            (value - chrono::Duration::seconds(1))
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|_| time.to_string())
}
