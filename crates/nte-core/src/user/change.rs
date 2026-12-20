use std::collections::BTreeMap;

use crate::rules::TEN_PULL_SIZE;
use crate::timeline::{
    Entries, POOL_KINDS, Timeline, build_entries, build_timeline, current_row_id, pool_hard_pity,
};
use crate::{
    CurrentPity, GuiError, InternalRecord, ManualRecord, ManualRecordInput, MapData, PoolKind,
    ProfileData, RecordEdit, UserChange, UserData, UserProblem, UserProblemField, classify_pool_id,
};

use super::problems::{Limits, normalize_time, range};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserApplied {
    pub user: UserData,
    pub undo: UserChange,
    pub focus: Option<String>,
}

pub fn apply_user_change(
    data: ProfileData<'_>,
    map: &MapData,
    change: &UserChange,
) -> Result<UserApplied, GuiError> {
    let mut session = Session::new(data, map);
    let old_pity = session.shown_pity()?;
    let (mut undo, focus) = session.apply(change)?;
    if !session.problems.is_empty() {
        return Err(GuiError::InvalidDocument(format!(
            "user change has problems: {}",
            serde_json::to_string(&session.problems)?
        )));
    }
    // The current pity is restored last, when all the records are back
    let changed_pity = POOL_KINDS
        .into_iter()
        .filter(|kind| old_pity.get(kind) != session.user.current_pity.get(kind))
        .map(|pool_kind| UserChange::SetCurrentPity {
            pool_kind,
            value: old_pity.get(&pool_kind).copied(),
        })
        .collect::<Vec<_>>();
    if !changed_pity.is_empty() {
        undo = UserChange::Batch {
            changes: std::iter::once(undo).chain(changed_pity).collect(),
        };
    }
    Ok(UserApplied {
        user: session.user,
        undo,
        focus,
    })
}

/// An ID is never reused, even when the clock goes back.
pub(super) fn next_manual_number(user: &UserData, now: u64) -> u64 {
    let last = user
        .manual
        .iter()
        .filter_map(|record| record.id.strip_prefix('m')?.parse::<u64>().ok())
        .max();
    last.map_or(now, |last| now.max(last + 1))
}

pub(crate) fn now_micros() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_micros() as u64)
}

fn noop() -> UserChange {
    UserChange::Batch {
        changes: Vec::new(),
    }
}

fn into_input(record: ManualRecord) -> ManualRecordInput {
    ManualRecordInput {
        id: Some(record.id),
        pool_kind: record.pool_kind,
        occurrence_id: record.occurrence_id,
        item_id: record.item_id,
        time: record.time,
        pulls: record.pulls,
        roll_points: record.roll_points,
        count: record.count,
        detail: record.detail,
        batch: record.batch,
    }
}

pub(super) struct Session<'a> {
    pub records: &'a [InternalRecord],
    pub user: UserData,
    pub today: &'a str,
    pub map: &'a MapData,
    pub limits: Limits<'a>,
    pub problems: Vec<UserProblem>,
    now: u64,
    next_manual: Option<u64>,
    timeline: Option<Timeline>,
}

impl<'a> Session<'a> {
    pub(super) fn new(data: ProfileData<'a>, map: &'a MapData) -> Self {
        Self {
            records: data.records,
            user: data.user.clone(),
            today: data.today,
            map,
            limits: Limits::new(map, data.today),
            problems: Vec::new(),
            now: now_micros(),
            next_manual: None,
            timeline: None,
        }
    }

    pub(super) fn next_id(&mut self) -> String {
        let number = self
            .next_manual
            .get_or_insert_with(|| next_manual_number(&self.user, self.now));
        format!("m{number}")
    }

    fn data(&self) -> ProfileData<'_> {
        ProfileData {
            records: self.records,
            user: &self.user,
            today: self.today,
        }
    }

    pub(super) fn entries(&self) -> Result<Entries<'_>, GuiError> {
        build_entries(self.data(), self.map, &self.limits.occurrences)
    }

    pub(super) fn timeline(&mut self) -> Result<&Timeline, GuiError> {
        if self.timeline.is_none() {
            self.timeline = Some(build_timeline(self.data(), self.map)?);
        }
        Ok(self.timeline.as_ref().expect("timeline was just built"))
    }

    fn shown_pity(&mut self) -> Result<BTreeMap<PoolKind, CurrentPity>, GuiError> {
        let mut shown = self.user.current_pity.clone();
        for (pool_kind, set) in &mut shown {
            set.five = self.timeline()?.pool(*pool_kind).five;
        }
        Ok(shown)
    }

    pub(super) fn changed(&mut self) {
        self.timeline = None;
    }

    pub(super) fn game_record(&self, record_id: &str) -> Result<&'a InternalRecord, GuiError> {
        self.records
            .iter()
            .find(|record| record.record_id == record_id)
            .ok_or_else(|| GuiError::InvalidDocument(format!("game record not found: {record_id}")))
    }

    pub(super) fn apply(
        &mut self,
        change: &UserChange,
    ) -> Result<(UserChange, Option<String>), GuiError> {
        match change {
            UserChange::PutManual { record } => self.put_manual(record),
            UserChange::DeleteManual { id } => self.delete_manual(id),
            UserChange::EditGame {
                record_id,
                item_id,
                time,
                five_pulls,
            } => self.edit_game(record_id, item_id.as_deref(), time.as_deref(), *five_pulls),
            UserChange::SetHidden { record_id, hidden } => {
                self.game_record(record_id)?;
                let was = if *hidden {
                    !self.user.hidden.insert(record_id.clone())
                } else {
                    self.user.hidden.remove(record_id)
                };
                self.changed();
                let undo = UserChange::SetHidden {
                    record_id: record_id.clone(),
                    hidden: was,
                };
                Ok((undo, Some(record_id.clone())))
            }
            UserChange::SetCurrentPity { pool_kind, value } => {
                self.set_current_pity(*pool_kind, *value)
            }
            UserChange::Batch { changes } => {
                let mut undos = Vec::with_capacity(changes.len());
                let mut focus = None;
                for change in changes {
                    let (undo, changed) = self.apply(change)?;
                    undos.push(undo);
                    focus = changed.or(focus);
                }
                undos.reverse();
                Ok((UserChange::Batch { changes: undos }, focus))
            }
        }
    }

    fn keep_problems(&mut self, problems: Vec<UserProblem>) -> bool {
        let blocked = problems
            .iter()
            .any(|problem| problem.field == UserProblemField::Item);
        self.problems.extend(problems);
        blocked
    }

    fn put_manual(
        &mut self,
        input: &ManualRecordInput,
    ) -> Result<(UserChange, Option<String>), GuiError> {
        if self.keep_problems(self.limits.manual(input)) {
            return Ok((noop(), None));
        }
        let record = ManualRecord {
            id: input.id.clone().unwrap_or_else(|| self.next_id()),
            pool_kind: input.pool_kind,
            occurrence_id: input.occurrence_id.clone(),
            item_id: self.map.canonical_item_id(&input.item_id).to_string(),
            time: input.time.as_deref().and_then(normalize_time),
            pulls: input.pulls,
            roll_points: input.roll_points,
            count: input.count,
            detail: input.detail,
            batch: input.batch.clone(),
        };
        let id = record.id.clone();
        let pool_kind = record.pool_kind;
        let five = self.limits.is_five(pool_kind, &record.item_id);
        self.changed();
        if input.id.is_some() {
            self.next_manual = None;
            if let Some(existing) = self.user.manual.iter_mut().find(|old| old.id == id) {
                let old = std::mem::replace(existing, record);
                let undo = UserChange::PutManual {
                    record: into_input(old),
                };
                return Ok((undo, Some(id)));
            }
        } else {
            // Consecutive inserts in a sheet have fresh, increasing IDs.
            self.next_manual = self.next_manual.and_then(|id| id.checked_add(1));
        }
        self.user.manual.push(record);
        let delete = UserChange::DeleteManual { id: id.clone() };
        if input.id.is_some() || !five || !self.user.current_pity.contains_key(&pool_kind) {
            return Ok((delete, Some(id)));
        }
        // The current pity counts from the latest 5★; a new latest 5★ makes it stale.
        if self.entries()?.is_latest_five(pool_kind, &id) {
            self.user.current_pity.remove(&pool_kind);
            self.changed();
        }
        Ok((delete, Some(id)))
    }

    fn delete_manual(&mut self, id: &str) -> Result<(UserChange, Option<String>), GuiError> {
        let index = self
            .user
            .manual
            .iter()
            .position(|record| record.id == id)
            .ok_or_else(|| GuiError::InvalidDocument(format!("manual record not found: {id}")))?;
        let old = self.user.manual.remove(index);
        self.next_manual = None;
        self.changed();
        Ok((
            UserChange::PutManual {
                record: into_input(old),
            },
            None,
        ))
    }

    fn edit_game(
        &mut self,
        record_id: &str,
        item_id: Option<&str>,
        time: Option<&str>,
        five_pulls: Option<u64>,
    ) -> Result<(UserChange, Option<String>), GuiError> {
        let original = self.game_record(record_id)?;
        let pool_kind = classify_pool_id(&original.pool_id)?;
        if self.keep_problems(self.limits.game_edit(pool_kind, original, item_id, time)) {
            return Ok((noop(), None));
        }
        let old_edit = self.user.edits.get(record_id).cloned();
        let old_pulls = self.user.five_pulls.get(record_id).copied();
        let edit = RecordEdit {
            item_id: item_id
                .map(|item_id| self.map.canonical_item_id(item_id).to_string())
                .filter(|item_id| *item_id != original.item_id),
            time: time
                .and_then(normalize_time)
                .filter(|time| Some(time) != original.time.as_ref()),
        };
        if edit == RecordEdit::default() {
            self.user.edits.remove(record_id);
        } else {
            self.user.edits.insert(record_id.to_string(), edit);
        }
        let keep = if let Some(pulls) = five_pulls
            && let Some(hit) = self.entries()?.hit(pool_kind, record_id)
        {
            let hard_pity = pool_hard_pity(self.map, pool_kind);
            if !(hit.known..=hard_pity).contains(&pulls) {
                self.problems
                    .push(range(UserProblemField::Pulls, hit.known, hard_pity));
            }
            (hit.edge || pulls > hit.known).then_some(pulls)
        } else {
            None
        };
        match keep {
            Some(pulls) => self.user.five_pulls.insert(record_id.to_string(), pulls),
            None => self.user.five_pulls.remove(record_id),
        };
        self.changed();
        let old_edit = old_edit.unwrap_or_default();
        let undo = UserChange::EditGame {
            record_id: record_id.to_string(),
            item_id: old_edit.item_id,
            time: old_edit.time,
            five_pulls: old_pulls,
        };
        Ok((undo, Some(record_id.to_string())))
    }

    fn set_current_pity(
        &mut self,
        pool_kind: PoolKind,
        value: Option<CurrentPity>,
    ) -> Result<(UserChange, Option<String>), GuiError> {
        let Some(value) = value else {
            self.user.current_pity.remove(&pool_kind);
            self.changed();
            return Ok((noop(), None));
        };
        let pool = self.timeline()?.pool(pool_kind);
        let (known, hard_pity) = (pool.known, pool.hard_pity);
        let five = value.five.max(known);
        let auto = pool.auto_four(five);
        if value.five != 0 && !(known..hard_pity.max(known + 1)).contains(&value.five) {
            self.problems.push(range(
                UserProblemField::Five,
                known,
                hard_pity.saturating_sub(1),
            ));
        }
        if value.four.is_some_and(|four| four >= TEN_PULL_SIZE) {
            self.problems
                .push(range(UserProblemField::Four, 0, TEN_PULL_SIZE - 1));
        }
        let focus = if five == known && value.four.or(auto) == auto {
            self.user.current_pity.remove(&pool_kind);
            None
        } else {
            let four = value.four;
            self.user
                .current_pity
                .insert(pool_kind, CurrentPity { five, four });
            Some(current_row_id(pool_kind))
        };
        self.changed();
        Ok((noop(), focus))
    }
}
