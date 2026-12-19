use std::collections::HashMap;

use crate::{CurrentPity, PityState};

use super::entries::Entry;

#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    Entry(usize),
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

pub(super) fn plan_pool(
    entries: &[Entry<'_>],
    order: &[usize],
    current: Option<CurrentPity>,
) -> PoolPlan {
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
        let state = match (entry.manual.is_some(), entry.five_pulls) {
            (_, Some(_)) => PityState::Exact,
            (true, None) if !planner.whole => PityState::Unknown,
            (_, None) if planner.edge => PityState::AtLeast,
            (_, None) => PityState::Exact,
        };
        let pulls = entry.five_pulls.unwrap_or(0).max(planner.count);
        planner.plan.hits.insert(
            index,
            HitPlan {
                state,
                known: planner.count,
                edge: planner.edge,
            },
        );
        planner.close(pulls, Some(index));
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
    planner.close(five, None);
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
    fn close(&mut self, pulls: u64, hit: Option<usize>) {
        let gap = pulls - self.count;
        if gap > 0 && (hit.is_some() || self.edge) {
            self.plan.steps.push(Step::Gap { pulls: gap, hit });
        }
        self.plan
            .steps
            .extend(self.buffer.drain(..).map(Step::Entry));
        self.pulls += pulls;
        self.count = 0;
        self.whole = true;
        self.edge = false;
    }
}
