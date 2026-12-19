use crate::{
    DisplayRecord, ForkResultMark, GuiError, MapData, NonPullRoll, OriginalRecord, PoolKind,
    RateUpResult, RecordDerived, RecordOrigin, ResolvedBannerOccurrence, ResolvedBannerSource,
    RollBucket,
};

use super::entries::Entry;

pub(super) fn display_record(
    entry: &Entry<'_>,
    map: &MapData,
    derived: RecordDerived,
    banner_source: ResolvedBannerSource,
    banner_occurrence: ResolvedBannerOccurrence,
    source_order: u64,
) -> Result<DisplayRecord, GuiError> {
    let record = &entry.record;
    let pool_kind = entry.pool_kind;
    let item_id = map.canonical_item_id(&record.item_id).to_string();
    let secondary_item_id = record
        .secondary_item_id
        .as_deref()
        .map(|value| map.canonical_item_id(value).to_string());
    let resolve_input = crate::BannerResolveInput {
        pool_id: &record.pool_id,
        lottery_id: record.lottery_id.as_deref(),
    };
    let pool_label = if entry.manual.is_some() && !map.has_pool_id(&record.pool_id) {
        map.pool_kind_label(pool_kind)
    } else {
        map.pool_label(resolve_input)
    };
    let asset_refs = |item_id: &str| {
        map.item(item_id)
            .map(|(_, item)| item.asset_refs.clone())
            .unwrap_or_default()
    };
    let original = entry
        .original
        .filter(|original| original.item_id != record.item_id || original.time != record.time)
        .map(|original| OriginalRecord {
            item_id: map.canonical_item_id(&original.item_id).to_string(),
            item_name: map.item_name(&original.item_id),
            time: original.time.clone(),
        });
    Ok(DisplayRecord {
        record_id: record.record_id.clone(),
        source_order: if entry.manual.is_some() {
            source_order
        } else {
            record.source_order
        },
        record_type: record.record_type.clone(),
        time: record.time.clone(),
        pool_kind,
        pool_id: record.pool_id.clone(),
        lottery_id: record.lottery_id.clone(),
        pool_label,
        banner_source,
        banner_occurrence,
        item_name: map.item_name(&item_id),
        item_asset_refs: asset_refs(&item_id),
        item_kind: map.item_kind(&item_id),
        rarity: map.item_rarity(&item_id),
        item_id,
        count: record.count,
        roll_points: record.roll_points,
        roll_label_id: record.roll_label_id.clone(),
        roll_label: record
            .roll_label_id
            .as_deref()
            .map(|label_id| map.label(label_id))
            .or_else(|| record.roll_points.map(|value| value.to_string())),
        roll_bucket: roll_bucket_from_fields(record.roll_label_id.as_deref(), record.roll_points),
        fork_result_mark: fork_result_mark_from_fields(pool_kind, &derived),
        secondary_item_name: secondary_item_id
            .as_deref()
            .map(|item_id| map.item_name(item_id)),
        secondary_item_asset_refs: secondary_item_id
            .as_deref()
            .map(asset_refs)
            .unwrap_or_default(),
        secondary_item_id,
        secondary_count: record.secondary_count,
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
        pulls_set_by_user: entry.five_pulls.is_some(),
        detail: entry.detail,
        derived,
    })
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
