use std::collections::HashMap;
use std::sync::Arc;

use crate::timeline::{PitySnapshot, Timeline};
use crate::{
    DisplayRecord, GuiError, MapData, PityState, PityView, PoolKind, PreviewEffect, PreviewNumber,
    PreviewRole, PreviewTimelineRow, ProfileData, RecordOrigin, RecordRow, UserChange, UserPreview,
    UserProblemCode, UserProblemField, classify_pool_id,
};

use super::change::Session;
use super::problems::normalize_time;

const PREVIEW_ID: &str = "preview";

struct Focus {
    id: String,
    item_id: String,
    time: Option<String>,
    occurrence_id: Option<String>,
    period: Option<(String, String)>,
}

pub fn user_preview(
    data: ProfileData<'_>,
    map: &MapData,
    change: &UserChange,
    last_id: Option<&str>,
) -> Result<UserPreview, GuiError> {
    let mut session = Session::new(data, map);
    let new_id = session.next_id();
    let pools = affected_pools(&session, change)?;
    let pool_kind = pools.first().copied().unwrap_or(PoolKind::MonopolyLimited);
    let before = session
        .entries()?
        .snapshot(pool_kind, &pools, &data.user.current_pity);
    session.apply(change)?;
    let problems = std::mem::take(&mut session.problems);
    let focus = problems
        .iter()
        .all(|problem| problem.field != UserProblemField::Item)
        .then(|| focus_of(&session, change, &new_id))
        .flatten();
    let suggested_occurrence_id = match change {
        UserChange::PutManual { .. } => problems
            .iter()
            .find(|problem| {
                problem.field == UserProblemField::Time
                    && problem.code == UserProblemCode::Occurrence
            })
            .and_then(|problem| problem.occurrences.as_ref())
            .and_then(|periods| {
                let time = focus.as_ref()?.time.as_deref()?;
                session
                    .limits
                    .occurrences
                    .iter()
                    .find(|occurrence| {
                        periods.contains(&occurrence.occurrence_id) && occurrence.contains(time)
                    })
                    .map(|occurrence| occurrence.occurrence_id.clone())
            }),
        _ => None,
    };
    let after = session.timeline()?;
    let pool_after = after.pool(pool_kind);
    let effects = effects(&before, after, pool_kind, focus.as_ref());
    let sets_pity = matches!(change, UserChange::SetCurrentPity { .. });
    let warn = effects
        .iter()
        .any(|effect| effect.from_game && effect.before.state != PityState::AtLeast)
        || (!sets_pity && before.five != pool_after.five && before.has_game);
    Ok(UserPreview {
        suggested_occurrence_id,
        ready: problems.is_empty(),
        problems,
        pool_kind,
        timeline: preview_rows(
            &before,
            after,
            pool_kind,
            focus.as_ref(),
            sets_pity,
            &new_id,
            last_id,
        ),
        effects,
        current_pity: PreviewNumber {
            before: before.five,
            after: pool_after.five,
        },
        total_pulls: PreviewNumber {
            before: before.total_pulls,
            after: pools.iter().map(|&kind| after.pool(kind).total_pulls).sum(),
        },
        warn,
    })
}

pub(super) fn affected_pools(
    session: &Session<'_>,
    change: &UserChange,
) -> Result<Vec<PoolKind>, GuiError> {
    let mut pools = Vec::new();
    collect_pools(session, change, &mut pools)?;
    Ok(pools)
}

fn collect_pools(
    session: &Session<'_>,
    change: &UserChange,
    pools: &mut Vec<PoolKind>,
) -> Result<(), GuiError> {
    let pool_kind = match change {
        UserChange::PutManual { record } => Some(record.pool_kind),
        UserChange::DeleteManual { id } => session
            .user
            .manual
            .iter()
            .find(|record| record.id == *id)
            .map(|record| record.pool_kind),
        UserChange::EditGame { record_id, .. } | UserChange::SetHidden { record_id, .. } => {
            Some(classify_pool_id(&session.game_record(record_id)?.pool_id)?)
        }
        UserChange::SetCurrentPity { pool_kind, .. } => Some(*pool_kind),
        UserChange::Batch { changes } => {
            for change in changes {
                collect_pools(session, change, pools)?;
            }
            None
        }
    };
    pools.extend(pool_kind.filter(|kind| !pools.contains(kind)));
    Ok(())
}

fn focus_of(session: &Session<'_>, change: &UserChange, new_id: &str) -> Option<Focus> {
    match change {
        UserChange::PutManual { record } => Some(Focus {
            id: record.id.clone().unwrap_or_else(|| new_id.to_string()),
            item_id: session.map.canonical_item_id(&record.item_id).to_string(),
            time: record.time.as_deref().and_then(normalize_time),
            occurrence_id: record.occurrence_id.clone(),
            period: record.occurrence_id.as_deref().and_then(|id| {
                let occurrence = session
                    .limits
                    .occurrences
                    .iter()
                    .find(|occurrence| occurrence.occurrence_id == id)?;
                Some((
                    occurrence.active_from.as_deref()?[..10].to_string(),
                    occurrence.active_until.as_deref()?[..10].to_string(),
                ))
            }),
        }),
        UserChange::EditGame { record_id, .. } => {
            let record = session.game_record(record_id).ok()?;
            let edit = session.user.edits.get(record_id);
            Some(Focus {
                id: record_id.clone(),
                item_id: edit
                    .and_then(|edit| edit.item_id.clone())
                    .unwrap_or_else(|| record.item_id.clone()),
                time: edit
                    .and_then(|edit| edit.time.clone())
                    .or_else(|| record.time.clone()),
                occurrence_id: None,
                period: None,
            })
        }
        _ => None,
    }
}

fn pity_view(record: &DisplayRecord) -> PityView {
    PityView {
        value: if record.derived.counts_as_pull {
            record.derived.pity_5_before + 1
        } else {
            0
        },
        state: record.derived.pity_5_state,
    }
}

fn changed_view(before: &HashMap<String, PityView>, id: &str, after: PityView) -> Option<PityView> {
    before.get(id).copied().filter(|view| *view != after)
}

fn is_same(focus: &Focus, record: &DisplayRecord) -> bool {
    if record.represents(&focus.id) || record.reward.item_id != focus.item_id {
        return false;
    }
    let other = record.time.as_deref().unwrap_or_default();
    match focus.time.as_deref() {
        Some(time) => {
            other.starts_with(&time[..10])
                && (time.len() < 11 || other.len() < 11 || other.get(11..16) == time.get(11..16))
        }
        None => {
            focus.occurrence_id.is_some()
                && (record.derived.banner_occurrence_id.as_deref()
                    == focus.occurrence_id.as_deref()
                    || focus.period.as_ref().is_some_and(|(from, until)| {
                        let date = other.get(..10).unwrap_or_default();
                        !date.is_empty() && date >= from.as_str() && date <= until.as_str()
                    }))
        }
    }
}

fn preview_rows(
    before: &PitySnapshot,
    after: &Timeline,
    pool_kind: PoolKind,
    focus: Option<&Focus>,
    sets_pity: bool,
    new_id: &str,
    last_id: Option<&str>,
) -> Vec<PreviewTimelineRow> {
    let pool_after = after.pool(pool_kind);
    let mut rows = vec![PreviewTimelineRow {
        row: RecordRow::CurrentPity(pool_after.current_row()),
        role: if sets_pity {
            PreviewRole::Focus
        } else {
            PreviewRole::Other
        },
        before: (before.five != pool_after.five).then_some(PityView {
            value: before.five,
            state: PityState::Exact,
        }),
    }];
    let mut gaps = after.gaps.iter().rev().peekable();
    for (index, record) in after.records.iter().enumerate().rev() {
        if record.pool_kind == pool_kind && record.origin != RecordOrigin::Hidden {
            let is_focus = focus.is_some_and(|focus| record.represents(&focus.id));
            let is_last = last_id.is_some_and(|id| record.represents(id));
            let role = if is_focus {
                Some(PreviewRole::Focus)
            } else if !record.derived.counts_as_pull && !is_last {
                None
            } else if focus.is_some_and(|focus| is_same(focus, record)) {
                Some(PreviewRole::Same)
            } else if is_last {
                Some(PreviewRole::Last)
            } else {
                (record.derived.hit_rarity == Some(5)).then_some(PreviewRole::Five)
            };
            if let Some(role) = role {
                let mut shown = record.clone();
                if is_focus && shown.record_id == new_id {
                    Arc::make_mut(&mut shown).record_id = PREVIEW_ID.into();
                }
                rows.push(PreviewTimelineRow {
                    before: changed_view(&before.views, &record.record_id, pity_view(record)),
                    row: RecordRow::Record { record: shown },
                    role,
                });
            }
        }
        while let Some(gap) = gaps.next_if(|gap| gap.before == index) {
            if gap.row.pool_kind != pool_kind {
                continue;
            }
            rows.push(PreviewTimelineRow {
                before: before
                    .gaps
                    .get(gap.row.id.as_str())
                    .filter(|pulls| **pulls != gap.row.pulls)
                    .map(|pulls| PityView {
                        value: *pulls,
                        state: PityState::Exact,
                    }),
                row: RecordRow::NoDetail(Box::new(gap.row.clone())),
                role: PreviewRole::Other,
            });
        }
    }
    rows
}

fn effects(
    before: &PitySnapshot,
    after: &Timeline,
    pool_kind: PoolKind,
    focus: Option<&Focus>,
) -> Vec<PreviewEffect> {
    after
        .records
        .iter()
        .rev()
        .filter(|record| {
            record.pool_kind == pool_kind
                && record.derived.hit_rarity == Some(5)
                && focus.is_none_or(|focus| !record.represents(&focus.id))
        })
        .filter_map(|record| {
            let after_view = pity_view(record);
            let before_view = changed_view(&before.views, &record.record_id, after_view)?;
            Some(PreviewEffect {
                record_id: record.record_id.to_string(),
                item_id: record.reward.item_id.to_string(),
                item_name: record.reward.item_name.to_string(),
                before: before_view,
                after: after_view,
                from_game: record.origin != RecordOrigin::Manual,
            })
        })
        .collect()
}
