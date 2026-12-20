use std::collections::{BTreeMap, HashMap};

use crate::{CurrentPity, PityState, PityView, PoolKind};

use super::POOL_KINDS;
use super::entries::{Entries, Entry};

#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    Entry { index: usize, pity_before: u64 },
    Gap { pulls: u64, hit: Option<usize> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HitPlan {
    pub state: PityState,
    pub known: u64,
    pub edge: bool,
}

#[derive(Debug, Default)]
pub(super) struct PoolPlan {
    pub steps: Vec<Step>,
    pub hits: HashMap<usize, HitPlan>,
    pub known: u64,
    pub open: bool,
    pub sure: bool,
    pub five: u64,
    pub total: u64,
    pub counted: u64,
    pub last_detail: bool,
}

pub(crate) struct PitySnapshot {
    pub five: u64,
    pub has_game: bool,
    pub total_pulls: u64,
    pub views: HashMap<String, PityView>,
    pub gaps: HashMap<String, u64>,
}

impl Entries<'_> {
    pub(crate) fn is_latest_five(&self, kind: PoolKind, id: &str) -> bool {
        self.orders[&kind]
            .iter()
            .rev()
            .map(|&index| &self.entries[index])
            .find(|entry| entry.hit == Some(5))
            .is_some_and(|entry| entry.record.record_id == id)
    }

    pub(crate) fn hit(&self, kind: PoolKind, id: &str) -> Option<HitPlan> {
        let index = *self.orders[&kind]
            .iter()
            .find(|&&index| self.entries[index].record.record_id == id)?;
        self.plan(kind, None).hits.get(&index).copied()
    }

    pub(crate) fn total_pulls(
        &self,
        pools: &[PoolKind],
        current: &BTreeMap<PoolKind, CurrentPity>,
    ) -> u64 {
        pools
            .iter()
            .map(|&kind| self.plan(kind, current.get(&kind).copied()).total)
            .sum()
    }

    pub(crate) fn snapshot(
        &self,
        kind: PoolKind,
        pools: &[PoolKind],
        current: &BTreeMap<PoolKind, CurrentPity>,
    ) -> PitySnapshot {
        let mut snapshot = PitySnapshot {
            five: 0,
            has_game: self.game_from.contains_key(&kind),
            total_pulls: 0,
            views: HashMap::with_capacity(self.entries.len()),
            gaps: HashMap::new(),
        };
        for pool in POOL_KINDS {
            let plan = self.plan(pool, current.get(&pool).copied());
            if kind == pool {
                snapshot.five = plan.five;
            }
            if pools.contains(&pool) {
                snapshot.total_pulls += plan.total;
            }
            for step in plan.steps {
                match step {
                    Step::Entry { index, pity_before } => {
                        let entry = &self.entries[index];
                        let state = plan
                            .hits
                            .get(&index)
                            .map(|hit| hit.state)
                            .unwrap_or_default();
                        snapshot.views.insert(
                            entry.record.record_id.clone(),
                            PityView {
                                value: if entry.counts { pity_before + 1 } else { 0 },
                                state,
                            },
                        );
                    }
                    Step::Gap {
                        pulls,
                        hit: Some(index),
                    } => {
                        snapshot.gaps.insert(gap_id(&self.entries[index]), pulls);
                    }
                    Step::Gap { hit: None, .. } => {}
                }
            }
        }
        snapshot
    }

    pub(super) fn plan(&self, kind: PoolKind, current: Option<CurrentPity>) -> PoolPlan {
        let entries = &self.entries;
        let order = &self.orders[&kind];
        let mut planner = Planner {
            whole: true,
            ..Planner::default()
        };
        for &index in order {
            planner.buffer.push(index);
            let entry = &entries[index];
            if !entry.counts {
                continue;
            }
            if entry.manual.is_none() && !planner.seen {
                planner.seen = true;
                planner.edge = !(planner.whole && planner.last_detail == Some(true));
            }
            planner.count += 1;
            planner.plan.counted += 1;
            planner.whole &= entry.detail;
            planner.last_detail = Some(entry.detail);
            if entry.hit != Some(5) {
                continue;
            }
            // Borrow the manual total only where earlier game history is missing.
            let five_pulls = entry.five_pulls.or_else(|| {
                entry
                    .matched_manual?
                    .pulls
                    .filter(|&n| planner.edge && n > planner.count)
            });
            let state = match (entry.manual.is_some(), five_pulls) {
                (_, Some(_)) => PityState::Exact,
                (true, None) if !planner.whole => PityState::Unknown,
                (_, None) if planner.edge => PityState::AtLeast,
                (_, None) => PityState::Exact,
            };
            let pulls = five_pulls.unwrap_or(0).max(planner.count);
            planner.plan.hits.insert(
                index,
                HitPlan {
                    state,
                    known: planner.count,
                    edge: planner.edge,
                },
            );
            planner.close(entries, pulls, Some(index));
        }
        let known = planner.count;
        let open = planner.edge;
        let sure = !open
            && planner
                .plan
                .hits
                .values()
                .all(|hit| hit.state == PityState::Exact);
        let five = current.map_or(0, |current| current.five).max(known);
        let last_detail = planner.last_detail.unwrap_or(false);
        planner.close(entries, five, None);
        PoolPlan {
            known,
            open,
            sure,
            five,
            last_detail,
            total: planner.pulls,
            ..planner.plan
        }
    }
}

pub(super) fn gap_id(entry: &Entry<'_>) -> String {
    format!("gap:{}", entry.record.record_id)
}

#[derive(Default)]
struct Planner {
    plan: PoolPlan,
    buffer: Vec<usize>,
    count: u64,
    pulls: u64,
    whole: bool,
    edge: bool,
    seen: bool,
    last_detail: Option<bool>,
}

impl Planner {
    fn close(&mut self, entries: &[Entry<'_>], pulls: u64, hit: Option<usize>) {
        let gap = pulls - self.count;
        let mut pity_before = 0;
        if gap > 0 && (hit.is_some() || self.edge) {
            self.plan.steps.push(Step::Gap { pulls: gap, hit });
            pity_before = gap;
        }
        for index in self.buffer.drain(..) {
            self.plan.steps.push(Step::Entry { index, pity_before });
            pity_before += u64::from(entries[index].counts);
        }
        self.pulls += pulls;
        self.count = 0;
        self.whole = true;
        self.edge = false;
    }
}
