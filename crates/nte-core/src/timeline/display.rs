use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use arcstr::ArcStr;

use crate::{
    AssetRefs, DisplayRecord, DisplayReward, ForkResultMark, InternalRecord, ItemKind, MapData,
    NonPullRoll, OriginalRecord, PoolKind, RateUpResult, RecordDerived, RecordOrigin,
    ResolvedBannerOccurrence, ResolvedBannerSource, RollBucket,
};

use super::entries::{EffectiveRecord, Entry};

static EMPTY_REFS: LazyLock<AssetRefs> = LazyLock::new(Default::default);

#[derive(Clone)]
struct DisplayItem {
    id: ArcStr,
    name: ArcStr,
    refs: AssetRefs,
    kind: ItemKind,
    rarity: Option<u8>,
}

#[derive(Default)]
pub(super) struct DisplayCatalog<'a> {
    rewards: HashMap<RewardKey<'a>, Arc<DisplayReward>>,
    text: HashSet<ArcStr>,
    items: HashMap<&'a str, DisplayItem>,
}

#[derive(PartialEq, Eq, Hash)]
struct RewardKey<'a> {
    item_id: &'a str,
    count: Option<i64>,
    roll_points: Option<i64>,
    roll_label_id: Option<&'a str>,
    secondary_item_id: Option<&'a str>,
    secondary_count: Option<i64>,
    fork_result_mark: Option<ForkResultMark>,
}

impl<'a> DisplayCatalog<'a> {
    fn reward(
        &mut self,
        map: &MapData,
        record: &'a InternalRecord,
        fork_result_mark: Option<ForkResultMark>,
    ) -> Arc<DisplayReward> {
        let key = RewardKey {
            item_id: &record.item_id,
            count: record.count,
            roll_points: record.roll_points,
            roll_label_id: record.roll_label_id.as_deref(),
            secondary_item_id: record.secondary_item_id.as_deref(),
            secondary_count: record.secondary_count,
            fork_result_mark,
        };
        if let Some(reward) = self.rewards.get(&key) {
            return Arc::clone(reward);
        }
        let item = self.item(map, &record.item_id);
        let secondary = record
            .secondary_item_id
            .as_deref()
            .map(|id| self.item(map, id));
        let reward = Arc::new(DisplayReward {
            item_name: item.name,
            item_asset_refs: item.refs,
            item_kind: item.kind,
            rarity: item.rarity,
            item_id: item.id,
            count: record.count,
            roll_points: record.roll_points,
            roll_label_id: self.optional(&record.roll_label_id),
            roll_label: record
                .roll_label_id
                .as_deref()
                .map(|label_id| self.shared(&map.label(label_id)))
                .or_else(|| {
                    record
                        .roll_points
                        .map(|value| self.shared(&value.to_string()))
                }),
            roll_bucket: roll_bucket_from_fields(
                record.roll_label_id.as_deref(),
                record.roll_points,
            ),
            fork_result_mark,
            secondary_item_name: secondary.as_ref().map(|item| item.name.clone()),
            secondary_item_id: secondary.as_ref().map(|item| item.id.clone()),
            secondary_item_asset_refs: secondary
                .map(|item| item.refs)
                .unwrap_or_else(|| Arc::clone(&EMPTY_REFS)),
            secondary_count: record.secondary_count,
        });
        self.rewards.insert(key, Arc::clone(&reward));
        reward
    }

    fn item(&mut self, map: &MapData, id: &'a str) -> DisplayItem {
        if let Some(item) = self.items.get(id) {
            return item.clone();
        }
        let item = match map.item(id) {
            Some((canonical, data)) => DisplayItem {
                id: ArcStr::from(canonical),
                name: ArcStr::from(data.name.as_str()),
                refs: Arc::clone(&data.asset_refs),
                kind: data.kind(),
                rarity: Some(data.rarity),
            },
            None => DisplayItem {
                id: ArcStr::from(id),
                name: ArcStr::from(id),
                refs: Arc::clone(&EMPTY_REFS),
                kind: ItemKind::Unknown,
                rarity: None,
            },
        };
        self.items.insert(id, item.clone());
        item
    }

    pub(super) fn shared(&mut self, value: &str) -> ArcStr {
        if let Some(text) = self.text.get(value) {
            return text.clone();
        }
        let text = ArcStr::from(value);
        self.text.insert(text.clone());
        text
    }

    pub(super) fn optional(&mut self, value: &Option<String>) -> Option<ArcStr> {
        value.as_deref().map(|text| self.shared(text))
    }
}

pub(super) fn display_record<'a>(
    catalog: &mut DisplayCatalog<'a>,
    entry: &'a Entry<'_>,
    map: &MapData,
    derived: RecordDerived,
    banner_source: Arc<ResolvedBannerSource>,
    banner_occurrence: Arc<ResolvedBannerOccurrence>,
    source_order: u64,
) -> DisplayRecord {
    let record = &entry.record;
    let pool_kind = entry.pool_kind;
    let pool_label = if entry.manual.is_some() && !map.has_pool_id(&record.pool_id) {
        catalog.shared(map.pool_kind_label(pool_kind))
    } else if let (None, Some(title)) = (&banner_source.resolution_issue, &banner_source.title) {
        catalog.shared(title)
    } else {
        catalog.shared(&map.pool_label(crate::BannerResolveInput {
            pool_id: &record.pool_id,
            lottery_id: record.lottery_id.as_deref(),
        }))
    };
    let original = match record {
        EffectiveRecord::Edited { original, .. }
            if original.item_id != record.item_id || original.time != record.time =>
        {
            Some(Box::new(OriginalRecord {
                item_id: map.canonical_item_id(&original.item_id).to_string(),
                item_name: map.item_name(&original.item_id),
                time: original.time.clone(),
            }))
        }
        _ => None,
    };
    DisplayRecord {
        record_id: derived.record_id.clone(),
        source_order: if entry.manual.is_some() {
            source_order
        } else {
            record.source_order
        },
        record_type: catalog.shared(&record.record_type),
        time: catalog.optional(&record.time),
        pool_kind,
        pool_id: catalog.shared(&record.pool_id),
        lottery_id: catalog.optional(&record.lottery_id),
        pool_label,
        banner_source,
        banner_occurrence,
        reward: catalog.reward(
            map,
            record,
            fork_result_mark_from_fields(pool_kind, &derived),
        ),
        origin: if entry.manual.is_some() {
            RecordOrigin::Manual
        } else if entry.hidden {
            RecordOrigin::Hidden
        } else if entry.edited {
            RecordOrigin::Edited
        } else {
            RecordOrigin::Game
        },
        original,
        matched_manual_id: entry.matched_manual.map(|m| ArcStr::from(m.id.as_str())),
        pulls_set_by_user: entry.five_pulls.is_some(),
        detail: entry.detail,
        derived,
    }
}

fn roll_bucket_from_fields(roll_label_id: Option<&str>, roll_points: Option<i64>) -> RollBucket {
    match roll_label_id.and_then(NonPullRoll::from_label_id) {
        Some(NonPullRoll::Gift) => return RollBucket::Gift,
        Some(NonPullRoll::Sleep) => return RollBucket::Sleep,
        None => {}
    }
    match roll_points {
        Some(1) => RollBucket::One,
        Some(2) => RollBucket::Two,
        Some(3) => RollBucket::Three,
        Some(4) => RollBucket::Four,
        Some(5) => RollBucket::Five,
        Some(6) => RollBucket::Six,
        _ => RollBucket::NotApplicable,
    }
}

fn fork_result_mark_from_fields(
    pool_kind: PoolKind,
    derived: &RecordDerived,
) -> Option<ForkResultMark> {
    if pool_kind != PoolKind::ForkLottery || derived.hit_rarity != Some(5) {
        return None;
    }
    let up_guarantee = derived
        .fork_up_pity_before
        .zip(derived.rule.hard_up_pity_5)
        .is_some_and(|(before, hard)| before + 1 == hard);
    match derived.rate_up_result {
        RateUpResult::Up if up_guarantee => Some(ForkResultMark::Guaranteed),
        RateUpResult::Up => Some(ForkResultMark::Win),
        RateUpResult::OffRate => Some(ForkResultMark::Lose),
        RateUpResult::NotApplicable | RateUpResult::Unknown => None,
    }
}
