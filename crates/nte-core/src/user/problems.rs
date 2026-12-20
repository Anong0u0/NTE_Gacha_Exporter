use chrono::{NaiveDate, NaiveDateTime};

use crate::rules::{NonPullRoll, ROLL_POINTS, accepts_roll_points};
use crate::timeline::{UserOccurrence, hit_rarity_for_pity, pool_hard_pity, user_occurrences};
use crate::{
    InternalRecord, ItemKind, ManualRecordInput, MapData, PoolKind, UserProblem, UserProblemBound,
    UserProblemCode, UserProblemField,
};

pub(crate) struct Limits<'a> {
    pub map: &'a MapData,
    pub occurrences: Vec<UserOccurrence>,
    opened: String,
    today: &'a str,
}

pub(crate) fn opened_date(occurrences: &[UserOccurrence], today: &str) -> String {
    occurrences
        .iter()
        .filter_map(|occurrence| occurrence.active_from.as_deref())
        .min()
        .map_or_else(|| today.to_string(), |from| from[..10].to_string())
}

pub(crate) fn is_canonical_time(value: &str) -> bool {
    // Imported game timestamps need no rewriting. Sheet clocks exclude leap seconds.
    const SHAPE: &[u8] = b"0000-00-00 00:00:00";
    value.len() == SHAPE.len()
        && value.as_bytes()[17] < b'6'
        && value.bytes().zip(SHAPE).all(|(byte, &expected)| {
            if expected == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == expected
            }
        })
        && NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S").is_ok()
}

pub(super) fn normalize_time(value: &str) -> Option<String> {
    let value = value.trim();
    if is_canonical_time(value) {
        return Some(value.to_string());
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return Some(date.format("%Y-%m-%d").to_string());
    }
    ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"]
        .into_iter()
        .find_map(|format| NaiveDateTime::parse_from_str(value, format).ok())
        .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
}

pub(crate) fn problem(field: UserProblemField, code: UserProblemCode) -> UserProblem {
    UserProblem {
        field,
        code,
        min: None,
        max: None,
        occurrences: None,
    }
}

pub(super) fn range(field: UserProblemField, min: u64, max: u64) -> UserProblem {
    UserProblem {
        min: Some(UserProblemBound::Number(min)),
        max: Some(UserProblemBound::Number(max)),
        ..problem(field, UserProblemCode::Range)
    }
}

pub(super) fn accepts_item(pool: PoolKind, item: ItemKind) -> bool {
    pool != PoolKind::ForkLottery || item == ItemKind::Fork
}

impl<'a> Limits<'a> {
    pub(crate) fn new(map: &'a MapData, today: &'a str) -> Self {
        let occurrences = user_occurrences(map);
        Self {
            opened: opened_date(&occurrences, today),
            occurrences,
            map,
            today,
        }
    }

    pub(super) fn is_five(&self, pool_kind: PoolKind, item_id: &str) -> bool {
        hit_rarity_for_pity(self.map, item_id, pool_kind) == Some(5)
    }

    fn occurrence(&self, pool_kind: PoolKind, id: &str) -> Option<&UserOccurrence> {
        self.occurrences
            .iter()
            .find(|occurrence| occurrence.pool_kind == pool_kind && occurrence.occurrence_id == id)
    }

    fn item_periods(&self, pool_kind: PoolKind, item_id: &str) -> Vec<String> {
        let item_id = self.map.canonical_item_id(item_id);
        self.occurrences
            .iter()
            .filter(|occurrence| {
                occurrence.pool_kind == pool_kind
                    && self
                        .map
                        .banner_sources
                        .get(&occurrence.source_id)
                        .is_some_and(|source| source.rate_up_5.iter().any(|id| id == item_id))
            })
            .map(|occurrence| occurrence.occurrence_id.clone())
            .collect()
    }

    fn item_problems(&self, pool_kind: PoolKind, item_id: &str) -> Option<UserProblem> {
        if item_id.trim().is_empty() {
            return Some(problem(UserProblemField::Item, UserProblemCode::Required));
        }
        let fits = self.map.item(item_id).is_some()
            && accepts_item(pool_kind, self.map.item_kind(item_id));
        (!fits).then(|| problem(UserProblemField::Item, UserProblemCode::Format))
    }

    fn time_problem(&self, time: &str, full_time: bool) -> Result<String, UserProblem> {
        let Some(time) = normalize_time(time) else {
            return Err(problem(UserProblemField::Time, UserProblemCode::Format));
        };
        if full_time && time.len() == 10 {
            return Err(problem(UserProblemField::Time, UserProblemCode::NeedsTime));
        }
        let date = &time[..10];
        if date < self.opened.as_str() || date > self.today {
            return Err(self.date_range());
        }
        Ok(time)
    }

    pub(crate) fn date_range(&self) -> UserProblem {
        UserProblem {
            min: Some(UserProblemBound::Text(self.opened.clone())),
            max: Some(UserProblemBound::Text(self.today.to_string())),
            ..problem(UserProblemField::Time, UserProblemCode::Range)
        }
    }

    pub(crate) fn manual(&self, record: &ManualRecordInput) -> Vec<UserProblem> {
        let pool_kind = record.pool_kind;
        if let Some(found) = self.item_problems(pool_kind, &record.item_id) {
            return vec![found];
        }
        let mut problems = Vec::new();
        let five = self.is_five(pool_kind, &record.item_id);
        let periods = || Some(self.item_periods(pool_kind, &record.item_id));
        let occurrence_id = record.occurrence_id.as_deref();
        let occurrence = occurrence_id.and_then(|id| self.occurrence(pool_kind, id));
        if occurrence_id.is_some() && occurrence.is_none() {
            problems.push(UserProblem {
                occurrences: periods(),
                ..problem(UserProblemField::Item, UserProblemCode::Occurrence)
            });
        }
        let hard_pity = pool_hard_pity(self.map, pool_kind);
        if five
            && record
                .pulls
                .is_some_and(|pulls| !(1..=hard_pity).contains(&pulls))
        {
            problems.push(range(UserProblemField::Pulls, 1, hard_pity));
        }
        if accepts_roll_points(pool_kind)
            && record.roll_points.is_some_and(|points| {
                !ROLL_POINTS.contains(&points) && NonPullRoll::from_points(points).is_none()
            })
        {
            problems.push(range(
                UserProblemField::RollPoints,
                *ROLL_POINTS.start() as u64,
                *ROLL_POINTS.end() as u64,
            ));
        }
        match record.time.as_deref() {
            None if !five => {
                problems.push(problem(UserProblemField::Time, UserProblemCode::Required));
            }
            None => {}
            Some(time) => match self.time_problem(time, false) {
                Err(found) => problems.push(found),
                Ok(time) if occurrence.is_some_and(|occurrence| !occurrence.contains(&time)) => {
                    problems.push(UserProblem {
                        occurrences: periods(),
                        ..problem(UserProblemField::Time, UserProblemCode::Occurrence)
                    });
                }
                Ok(_) => {}
            },
        }
        problems
    }

    pub(super) fn game_edit(
        &self,
        pool_kind: PoolKind,
        original: &InternalRecord,
        item_id: Option<&str>,
        time: Option<&str>,
    ) -> Vec<UserProblem> {
        let item_id =
            item_id.filter(|item_id| self.map.canonical_item_id(item_id) != original.item_id);
        let time = time.filter(|time| normalize_time(time) != original.time);
        let mut problems = Vec::new();
        problems.extend(item_id.and_then(|item_id| self.item_problems(pool_kind, item_id)));
        if let Some(Err(found)) = time.map(|time| self.time_problem(time, true)) {
            problems.push(found);
        }
        problems
    }
}
