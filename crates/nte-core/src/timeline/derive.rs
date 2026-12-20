use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::rules::{TEN_PULL_SIZE, update_five_guarantee};
use crate::{
    BannerResolveInput, CurrentPity, GuiError, MapData, NoDetailRow, PityBadge, PityState,
    PoolKind, RateUpResult, RecordDerived, ResolvedBannerOccurrence, ResolvedBannerSource,
    rate_up_result, rule_for_resolved_banner,
};

use arcstr::ArcStr;

use super::display::{DisplayCatalog, display_record};
use super::entries::{Entries, Entry};
use super::plan::{PoolPlan, Step, gap_id};
use super::{AutoFour, PoolState, Timeline, TimelineGap, pool_hard_pity};

pub(super) fn derive_timeline(
    entries: &Entries<'_>,
    plans: Vec<(PoolKind, PoolPlan)>,
    current: &BTreeMap<PoolKind, CurrentPity>,
    map: &MapData,
) -> Result<Timeline, GuiError> {
    let mut counters = Counters::default();
    for (kind, plan) in &plans {
        counters.gift.insert(*kind, plan.sure.then_some(0));
    }
    let occurrences = entries.resolve_occurrences(map)?;
    let mut ordered = Vec::with_capacity(entries.entries.len());
    for (kind, plan) in &plans {
        for (position, step) in plan.steps.iter().enumerate() {
            let key = plan.steps[position..]
                .iter()
                .find_map(|step| match step {
                    Step::Entry { index, .. } => Some(entries.entries[*index].key()),
                    Step::Gap { .. } => None,
                })
                .unwrap_or_default();
            ordered.push((key, *kind, *step));
        }
    }
    ordered.sort_by(|left, right| left.0.cmp(right.0));

    let plans = plans.into_iter().collect::<HashMap<_, _>>();
    let mut timeline = Timeline {
        records: Vec::with_capacity(entries.entries.len()),
        ..Timeline::default()
    };
    let mut pending = Vec::new();
    let mut banners = HashMap::new();
    for (_, kind, step) in ordered {
        match step {
            Step::Entry { index, pity_before } => {
                let entry = &entries.entries[index];
                let hit = plans[&kind].hits.get(&index).copied();
                let key = BannerResolveInput {
                    pool_id: &entry.record.pool_id,
                    lottery_id: entry.record.lottery_id.as_deref(),
                };
                let banner = match banners.entry(key) {
                    std::collections::hash_map::Entry::Occupied(slot) => slot.into_mut(),
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert(BannerContext::new(entry, map)?)
                    }
                };
                let derived = counters.record(
                    entry,
                    banner,
                    &occurrences[index],
                    map,
                    pity_before,
                    hit.map(|hit| hit.state),
                );
                let position = timeline.records.len();
                if let Some(hit) = hit {
                    timeline.hits.insert(entry.record.record_id.clone(), hit);
                }
                timeline.records.push(Arc::new(display_record(
                    &mut counters.catalog,
                    entry,
                    map,
                    derived,
                    Arc::clone(&banner.source),
                    Arc::clone(&occurrences[index]),
                    position as u64,
                )));
                timeline
                    .gaps
                    .extend(pending.drain(..).map(|row| TimelineGap {
                        before: position,
                        row,
                    }));
            }
            Step::Gap { pulls, hit } => {
                let occurrence = hit.map(|index| &occurrences[index]);
                let hit = hit.map(|index| &entries.entries[index]);
                let source = hit.map(|hit| banner_source(hit, map));
                let from = counters.gap(kind, pulls, occurrence.map(Arc::as_ref), source.as_ref());
                if let (Some(hit), Some(source), Some(occurrence)) = (hit, source, occurrence) {
                    pending.push(NoDetailRow {
                        id: gap_id(hit),
                        pool_kind: kind,
                        pulls,
                        pull_no_from: from,
                        pull_no_to: from + pulls - 1,
                        banner_occurrence: Arc::clone(occurrence),
                        banner_source: Arc::new(source),
                        time: hit.record.time.clone(),
                    });
                }
            }
        }
    }
    for (kind, plan) in plans {
        let auto = AutoFour {
            monopoly: kind != PoolKind::ForkLottery,
            gift: counters.gift.get(&kind).copied().flatten(),
            open: plan.open,
            known: plan.known,
            fork_four: counters.fork_4,
            last_detail: plan.last_detail,
        };
        let set = current.get(&kind).copied();
        timeline.pools.insert(
            kind,
            PoolState {
                pool_kind: kind,
                hard_pity: pool_hard_pity(map, kind),
                known: plan.known,
                five: plan.five,
                four: set.map_or_else(|| auto.four(0), |set| set.four.or(auto.four(set.five))),
                set,
                total_pulls: plan.total,
                no_detail_pulls: plan.total - plan.counted,
                auto,
            },
        );
    }
    Ok(timeline)
}

fn banner_source(entry: &Entry<'_>, map: &MapData) -> ResolvedBannerSource {
    map.resolve_banner_source(BannerResolveInput {
        pool_id: &entry.record.pool_id,
        lottery_id: entry.record.lottery_id.as_deref(),
    })
}

struct BannerContext {
    source: Arc<ResolvedBannerSource>,
    rule: crate::RuleResolution,
    view: Arc<crate::GachaRuleView>,
}

impl BannerContext {
    fn new(entry: &Entry<'_>, map: &MapData) -> Result<Self, GuiError> {
        let source = Arc::new(banner_source(entry, map));
        let rule = rule_for_resolved_banner(map, &entry.record, &source)?;
        Ok(Self {
            source,
            view: Arc::new(rule.view()),
            rule,
        })
    }
}

#[derive(Default)]
struct Counters<'a> {
    catalog: DisplayCatalog<'a>,
    global: u64,
    pool: HashMap<PoolKind, u64>,
    source: HashMap<ArcStr, u64>,
    occurrence: HashMap<ArcStr, u64>,
    gift: HashMap<PoolKind, Option<u64>>,
    fork_4: u64,
    fork_up: u64,
    guarantee: HashMap<&'a str, bool>,
}

impl<'a> Counters<'a> {
    fn gap(
        &mut self,
        kind: PoolKind,
        pulls: u64,
        occurrence: Option<&ResolvedBannerOccurrence>,
        source: Option<&ResolvedBannerSource>,
    ) -> u64 {
        self.global += pulls;
        let pool = self.pool.entry(kind).or_default();
        let from = *pool + 1;
        *pool += pulls;
        if let Some(source_id) = source.and_then(|source| source.source_id.clone()) {
            *self.source.entry(source_id.into()).or_default() += pulls;
        }
        if let Some(occurrence_id) =
            occurrence.and_then(|occurrence| occurrence.occurrence_id.clone())
        {
            *self.occurrence.entry(occurrence_id.into()).or_default() += pulls;
        }
        if kind == PoolKind::ForkLottery {
            self.fork_up += pulls;
            self.fork_4 = 0;
        } else if let Some(Some(gift)) = self.gift.get_mut(&kind) {
            *gift += pulls;
        }
        from
    }

    fn record(
        &mut self,
        entry: &Entry<'_>,
        banner: &BannerContext,
        banner_occurrence: &'a ResolvedBannerOccurrence,
        map: &MapData,
        pity_5_before: u64,
        hit_state: Option<PityState>,
    ) -> RecordDerived {
        let record = &entry.record;
        let pool_kind = entry.pool_kind;
        let fork = pool_kind == PoolKind::ForkLottery;
        let banner_source = &banner.source;
        let rule = &banner.rule;
        let counts = entry.counts;
        let rarity = map.item_rarity(&record.item_id);
        let hit_rarity = entry.hit;
        let banner_source_id = self.catalog.optional(&banner_source.source_id);
        let banner_occurrence_id = self.catalog.optional(&banner_occurrence.occurrence_id);

        let (global_pull_no, pull_no_in_pool_kind, pull_no_in_banner_source, occurrence_no) =
            if counts {
                self.global += 1;
                (
                    Some(self.global),
                    Some(next_counter(&mut self.pool, pool_kind)),
                    banner_source_id
                        .clone()
                        .map(|id| next_counter(&mut self.source, id)),
                    banner_occurrence_id
                        .clone()
                        .map(|id| next_counter(&mut self.occurrence, id)),
                )
            } else {
                (None, None, None, None)
            };

        let rate_up = rarity
            .filter(|rarity| counts && matches!(rarity, 4 | 5))
            .map_or(RateUpResult::Unknown, |rarity| {
                rate_up_result(map, record, rarity, banner_source)
            });
        let (guarantee_5_before, guarantee_5_after) = if counts {
            update_five_guarantee(
                &mut self.guarantee,
                &rule.rule,
                banner_occurrence,
                (hit_rarity == Some(5)).then_some(rate_up),
            )
        } else {
            (None, None)
        };

        let fork_up_pity_before = (counts && fork).then_some(self.fork_up);
        let fork_4_pity_before = (counts && fork).then_some(self.fork_4);
        let fork_forced_up = fork_up_pity_before.and_then(|before| match (hit_rarity, rate_up) {
            (Some(5), RateUpResult::Up) => Some(
                rule.rule
                    .hard_up_pity_5
                    .is_some_and(|hard_up_pity| before + 1 >= hard_up_pity),
            ),
            (Some(5), RateUpResult::OffRate) => Some(false),
            _ => None,
        });

        let pity_5_after = pity_5_before + u64::from(counts);
        let pity_badge = pity_badge_for(PityBadgeContext {
            counts_as_pull: counts,
            pool_kind,
            hit_rarity,
            rate_up,
            pity_5_before,
            fork_4_pity_before,
            fork_up_pity_before,
            hard_pity_5: rule.rule.hard_pity_5,
            hard_up_pity_5: rule.rule.hard_up_pity_5,
        });
        let (ten_pull_progress_before, ten_pull_progress_after) =
            self.ten_pull_progress(entry, hit_rarity);
        let fork_up_pity_after = (counts && fork).then(|| {
            let after = self.fork_up + 1;
            self.fork_up = if hit_rarity == Some(5) && rate_up == RateUpResult::Up {
                0
            } else {
                after
            };
            after
        });

        RecordDerived {
            record_id: ArcStr::from(record.record_id.as_str()),
            banner_source_id,
            banner_occurrence_id,
            banner_occurrence_version: self.catalog.optional(&banner_occurrence.version),
            counts_as_pull: counts,
            global_pull_no,
            pull_no_in_pool_kind,
            pull_no_in_banner_source,
            pull_no_in_banner_occurrence: occurrence_no,
            pity_5_before,
            pity_5_after,
            ten_pull_progress_before,
            ten_pull_progress_after,
            hit_rarity,
            rate_up_result: rate_up,
            pity_badge,
            guarantee_5_before,
            guarantee_5_after,
            fork_up_pity_before,
            fork_up_pity_after,
            fork_forced_up,
            pity_5_state: hit_state.unwrap_or_default(),
            rule: Arc::clone(&banner.view),
        }
    }

    fn ten_pull_progress(
        &mut self,
        entry: &Entry<'_>,
        hit_rarity: Option<u8>,
    ) -> (Option<u8>, Option<u8>) {
        if entry.pool_kind != PoolKind::ForkLottery {
            let gift = self.gift.entry(entry.pool_kind).or_default();
            if entry.gift && !entry.hidden {
                *gift = Some(0);
            }
            if !entry.counts {
                return (None, None);
            }
            let before = *gift;
            *gift = before.map(|value| value + 1);
            return (
                before.map(|value| (value % TEN_PULL_SIZE) as u8 + 1),
                before.map(|value| ((value + 1) % TEN_PULL_SIZE) as u8),
            );
        }
        if !entry.counts {
            return (None, None);
        }
        if !entry.detail {
            self.fork_4 = 0;
            return (None, None);
        }
        let before = (self.fork_4 + 1).min(TEN_PULL_SIZE) as u8;
        if matches!(hit_rarity, Some(4 | 5)) {
            self.fork_4 = 0;
            (Some(before), Some(0))
        } else {
            self.fork_4 = (self.fork_4 + 1).min(TEN_PULL_SIZE - 1);
            (Some(before), Some(self.fork_4 as u8))
        }
    }
}

struct PityBadgeContext {
    counts_as_pull: bool,
    pool_kind: PoolKind,
    hit_rarity: Option<u8>,
    rate_up: RateUpResult,
    pity_5_before: u64,
    fork_4_pity_before: Option<u64>,
    fork_up_pity_before: Option<u64>,
    hard_pity_5: Option<u64>,
    hard_up_pity_5: Option<u64>,
}

fn pity_badge_for(context: PityBadgeContext) -> Option<PityBadge> {
    if !context.counts_as_pull || context.pool_kind != PoolKind::ForkLottery {
        return None;
    }
    if context.hit_rarity == Some(5)
        && context.rate_up == RateUpResult::Up
        && context
            .fork_up_pity_before
            .zip(context.hard_up_pity_5)
            .is_some_and(|(before, hard)| before + 1 >= hard)
    {
        return Some(PityBadge::ForkUpGuarantee);
    }
    if context.hit_rarity == Some(5)
        && context
            .hard_pity_5
            .is_some_and(|hard_pity| context.pity_5_before + 1 >= hard_pity)
    {
        return Some(PityBadge::ForkFiveStarGuarantee);
    }
    if matches!(context.hit_rarity, Some(4 | 5))
        && context
            .fork_4_pity_before
            .is_some_and(|before| before + 1 >= TEN_PULL_SIZE)
    {
        return Some(PityBadge::ForkFourStarGuarantee);
    }
    None
}

fn next_counter<K>(counters: &mut HashMap<K, u64>, key: K) -> u64
where
    K: Eq + std::hash::Hash,
{
    let value = counters.entry(key).or_default();
    *value += 1;
    *value
}
