use crate::rules::TEN_PULL_SIZE;
use crate::{
    BannerPullSplit, FiveStarRecord, FiveStarWall, FiveStarWallGroup, FiveStarWallMode, PoolKind,
};

pub(super) fn five_star_wall(
    history: &[FiveStarRecord],
    pool_kind: PoolKind,
    banner: bool,
) -> FiveStarWall {
    let mode = |focused| {
        let mut actual = Vec::new();
        let mut cost = (pool_kind == PoolKind::ForkLottery).then(Vec::<FiveStarWallGroup>::new);
        let mut previous_boundary = None;
        // History is newest first. The first hit in a ten-pull is its terminal hit.
        for (index, hit) in history.iter().enumerate() {
            let (distance, state) = if focused {
                let Some(distance) = hit.focused_distance else {
                    continue;
                };
                (distance, hit.focused_state.unwrap_or(hit.pity_state))
            } else {
                (hit.five_star_distance, hit.pity_state)
            };
            actual.push(FiveStarWallGroup {
                hits: vec![index],
                distance,
                state,
                split: banner.then(|| split(hit, distance, false)).flatten(),
            });
            let Some(groups) = &mut cost else { continue };
            let pull = hit
                .record
                .derived
                .pull_no_in_pool_kind
                .expect("fork hit counts as a pull");
            let boundary = cost_boundary(pull);
            let charged = boundary - cost_boundary(pull.saturating_sub(distance));
            if previous_boundary == Some(boundary) {
                let group = groups.last_mut().expect("group at this boundary");
                group.hits.push(index);
                group.distance += charged;
                group.state = group.state.max(state);
            } else {
                groups.push(FiveStarWallGroup {
                    hits: vec![index],
                    distance: charged,
                    state,
                    split: None,
                });
                previous_boundary = Some(boundary);
            }
        }
        if banner && let Some(groups) = &mut cost {
            for group in groups {
                group.split = split(&history[group.hits[0]], group.distance, true);
            }
        }
        FiveStarWallMode { actual, cost }
    };
    FiveStarWall {
        all: mode(false),
        focused: mode(true),
    }
}

fn cost_boundary(pull: u64) -> u64 {
    pull.div_ceil(TEN_PULL_SIZE) * TEN_PULL_SIZE
}

fn split(hit: &FiveStarRecord, distance: u64, cost: bool) -> Option<BannerPullSplit> {
    let derived = &hit.record.derived;
    let pool = derived.pull_no_in_pool_kind?;
    let banner = derived.pull_no_in_banner_occurrence?;
    let current = if cost {
        cost_boundary(pool) - cost_boundary(pool.checked_sub(banner)?)
    } else {
        banner
    };
    (distance > current).then(|| BannerPullSplit {
        current,
        other: distance - current,
    })
}
