mod derive;
mod display;
mod entries;
mod plan;

use std::collections::{BTreeMap, HashMap};

use crate::{
    CurrentPity, CurrentPityRow, DisplayRecord, GuiError, InternalRecord, MapData, NoDetailRow,
    PoolKind, UserData, fallback_rule_for,
};

pub(crate) use entries::{UserOccurrence, game_from, user_occurrences};
pub(crate) use plan::HitPlan;

pub(crate) const POOL_KINDS: [PoolKind; 3] = [
    PoolKind::MonopolyLimited,
    PoolKind::MonopolyStandard,
    PoolKind::ForkLottery,
];
/// Rolls that are not pulls: the collect-points gift and sleep land.
pub(crate) const NON_PULL_ROLLS: [(&str, i64); 2] = [
    ("BPUI_LotteryResult_jidianzengli", 0),
    ("BPUI_LotteryResult_chenmiandi", 4_294_967_295),
];
const GIFT_LABEL_ID: &str = NON_PULL_ROLLS[0].0;

#[derive(Debug, Clone, Copy)]
pub struct ProfileData<'a> {
    pub records: &'a [InternalRecord],
    pub user: &'a UserData,
    pub today: &'a str,
}

#[derive(Debug, Clone)]
pub(crate) struct TimelineGap {
    pub before: usize,
    pub row: NoDetailRow,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AutoFour {
    monopoly: bool,
    gift: Option<u64>,
    open: bool,
    known: u64,
    fork_four: u64,
    last_detail: bool,
}

impl AutoFour {
    fn four(&self, five: u64) -> Option<u64> {
        let more = five.max(self.known) - self.known;
        if self.monopoly {
            return self
                .gift
                .map(|gift| (gift + if self.open { 0 } else { more }) % 10);
        }
        (more == 0 && self.last_detail).then_some(self.fork_four.min(9))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct PoolState {
    pub pool_kind: PoolKind,
    pub hard_pity: u64,
    pub known: u64,
    pub five: u64,
    pub four: Option<u64>,
    pub set: Option<CurrentPity>,
    pub total_pulls: u64,
    pub no_detail_pulls: u64,
    pub has_game: bool,
    auto: AutoFour,
}

impl PoolState {
    pub(crate) fn auto_four(&self, five: u64) -> Option<u64> {
        self.auto.four(five)
    }

    pub(crate) fn current_row(&self) -> CurrentPityRow {
        CurrentPityRow {
            id: current_row_id(self.pool_kind),
            pool_kind: self.pool_kind,
            five: self.five,
            hard_pity: self.hard_pity,
            four: self.four,
        }
    }
}

pub(crate) fn current_row_id(pool_kind: PoolKind) -> String {
    format!("current:{}", pool_kind.as_str())
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Timeline {
    pub records: Vec<DisplayRecord>,
    pub gaps: Vec<TimelineGap>,
    pub pools: BTreeMap<PoolKind, PoolState>,
    pub hits: HashMap<String, HitPlan>,
}

impl Timeline {
    pub(crate) fn pool(&self, kind: PoolKind) -> &PoolState {
        &self.pools[&kind]
    }
}

pub(crate) fn build_timeline(data: ProfileData<'_>, map: &MapData) -> Result<Timeline, GuiError> {
    let occurrences = user_occurrences(map);
    let entries = entries::build_entries(data, map, &occurrences)?;
    let plans = POOL_KINDS
        .into_iter()
        .map(|kind| {
            let current = data.user.current_pity.get(&kind).copied();
            (
                kind,
                plan::plan_pool(&entries.entries, &entries.orders[&kind], current),
            )
        })
        .collect();
    derive::derive_timeline(&entries, plans, &data.user.current_pity, map)
}

pub fn display_records(
    data: ProfileData<'_>,
    map: &MapData,
) -> Result<Vec<DisplayRecord>, GuiError> {
    Ok(build_timeline(data, map)?.records)
}

pub(crate) fn pool_hard_pity(map: &MapData, kind: PoolKind) -> u64 {
    map.gacha_rules
        .values()
        .find(|rule| rule.pool_kind == kind.as_str())
        .and_then(|rule| rule.hard_pity_5)
        .or(fallback_rule_for(kind).hard_pity_5)
        .unwrap_or_default()
}

fn counts_as_pull(record: &InternalRecord) -> bool {
    !is_non_pull_label(record.roll_label_id.as_deref())
}

pub(crate) fn is_non_pull_label(roll_label_id: Option<&str>) -> bool {
    roll_label_id.is_some_and(|label_id| NON_PULL_ROLLS.iter().any(|(id, _)| *id == label_id))
}

pub(crate) fn hit_rarity_for_pity(map: &MapData, item_id: &str, pool_kind: PoolKind) -> Option<u8> {
    let (_, item) = map.item(item_id)?;
    if !matches!(item.rarity, 3..=5) {
        return None;
    }
    if item.rarity == 3 {
        return Some(3);
    }
    let expected_domain = match pool_kind {
        PoolKind::ForkLottery => "fork",
        PoolKind::MonopolyLimited | PoolKind::MonopolyStandard => "character",
    };
    let matches_domain = item.category.as_deref() == Some(expected_domain)
        || item.subtype.as_deref() == Some(expected_domain);
    matches_domain.then_some(item.rarity)
}

#[cfg(test)]
mod tests;
