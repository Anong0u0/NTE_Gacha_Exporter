use super::change::Session;
use crate::rules::TEN_PULL_SIZE;
use crate::timeline::{build_timeline, pool_hard_pity};
use crate::{
    CurrentPity, GuiError, ManualRecord, MapData, PoolKind, ProfileData, RecordOrigin, UserChange,
    UserData,
};

/// New game records take over the pulls the user entered: those of a replaced manual 5★, and a
/// set current pity grows with every newer pull.
pub fn carry_user_pulls(
    before: ProfileData<'_>,
    replaced: &[ManualRecord],
    after: ProfileData<'_>,
    map: &MapData,
) -> Result<UserData, GuiError> {
    let mut session = Session::new(after, map);
    let gone = |manual: &&ManualRecord| !after.user.manual.contains(*manual);
    for manual in replaced.iter().filter(gone) {
        let (Some(time), Some(pulls)) = (manual.time.as_deref(), manual.pulls) else {
            continue;
        };
        let time = time.get(..16).unwrap_or(time);
        let timeline = session.timeline()?;
        let hit = timeline
            .records
            .iter()
            .filter(|record| {
                record.origin != RecordOrigin::Manual
                    && record.pool_kind == manual.pool_kind
                    && record.reward.item_id == manual.item_id
                    && record
                        .time
                        .as_deref()
                        .is_some_and(|known| known.starts_with(time))
            })
            .find_map(|record| {
                Some((
                    record.record_id.to_string(),
                    timeline.hits.get(record.record_id.as_str())?,
                ))
            })
            .filter(|(_, hit)| hit.edge && pulls > hit.known);
        if let Some((record_id, _)) = hit {
            session.user.five_pulls.entry(record_id).or_insert(pulls);
            session.changed();
        }
    }
    if before.user.current_pity.is_empty() {
        return Ok(session.user);
    }
    let old = build_timeline(before, map)?;
    for (&pool_kind, set) in &before.user.current_pity {
        let hard_pity = pool_hard_pity(map, pool_kind);
        let last = old
            .records
            .iter()
            .filter_map(|record| Some((record.pool_kind == pool_kind, record.time.as_deref()?)))
            // Records of the pool come first; a date without a time covers its whole day
            .max()
            .map(|(_, time)| format!("{time}~"));
        let new_pulls = session
            .timeline()?
            .records
            .iter()
            .filter(|record| {
                record.pool_kind == pool_kind
                    && record.derived.counts_as_pull
                    && last
                        .as_deref()
                        .zip(record.time.as_deref())
                        .is_some_and(|(last, time)| time > last)
            })
            .map(|record| record.derived.clone())
            .collect::<Vec<_>>();
        if new_pulls.is_empty() {
            continue;
        }
        let known = session.timeline()?.pool(pool_kind).known;
        let CurrentPity { mut five, mut four } = *set;
        for pull in new_pulls {
            five += 1;
            four = four.map(|four| match (pool_kind, pull.hit_rarity) {
                (PoolKind::ForkLottery, Some(4 | 5)) => 0,
                (PoolKind::ForkLottery, _) => (four + 1).min(TEN_PULL_SIZE - 1),
                _ => pull
                    .ten_pull_progress_after
                    .map_or((four + 1) % TEN_PULL_SIZE, u64::from),
            });
            if pull.hit_rarity == Some(5) {
                let pulls = five.min(hard_pity);
                if pulls > session.timeline()?.hits[pull.record_id.as_str()].known {
                    session
                        .user
                        .five_pulls
                        .entry(pull.record_id.to_string())
                        .or_insert(pulls);
                    session.changed();
                }
                five = 0;
            }
        }
        session.apply(&UserChange::SetCurrentPity {
            pool_kind,
            value: Some(CurrentPity {
                five: five.min(hard_pity.saturating_sub(1)).max(known),
                four,
            }),
        })?;
    }
    Ok(session.user)
}
