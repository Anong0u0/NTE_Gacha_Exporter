use std::collections::{BTreeMap, HashMap, HashSet};

use super::lexicon::{Field, Lexicon, pool_kind_from_lottery, source_key};
use super::table::{Table, shift_time, stamp};
use super::{
    TableImportContext, TableImportExisting, TableImportNote, TableImportOccurrence,
    TableImportPool, TableImportStatus,
};
use crate::rules::{ROLL_POINTS, accepts_roll_points};
use crate::user::{Limits, problem};
use crate::{
    ManualRecordInput, NonPullRoll, PoolKind, UserProblem, UserProblemCode, UserProblemField,
};

const SHIFT_LIMIT_HOURS: i64 = 14;

pub(super) struct Options<'o> {
    pub shift_hours: i64,
    pub fixes: &'o BTreeMap<u64, String>,
}

#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub pool: PoolKind,
    pub item_id: String,
    pub time: String,
    pub occurrence_id: Option<String>,
    pub gift: Option<NonPullRoll>,
    pub pulls: Option<u64>,
    pub roll_points: Option<i64>,
    pub count: Option<i64>,
}

impl Entry {
    pub(super) fn record(&self, detail: bool) -> ManualRecordInput {
        ManualRecordInput {
            id: None,
            pool_kind: self.pool,
            occurrence_id: self.occurrence_id.clone(),
            item_id: self.item_id.clone(),
            time: full_time(&self.time),
            pulls: self.pulls,
            roll_points: self.gift.map(NonPullRoll::roll_points).or(self.roll_points),
            count: self.count,
            detail,
            batch: None,
        }
    }
}

pub(super) fn full_time(time: &str) -> Option<String> {
    match time.len() {
        0 => None,
        16 => Some(format!("{time}:00")),
        _ => Some(time.to_string()),
    }
}

pub(super) struct Evaluated<'a> {
    pub line: u64,
    pub cells: &'a [String],
    pub status: TableImportStatus,
    pub item_id: Option<String>,
    pub suggestions: Vec<String>,
    pub entry: Option<Entry>,
    check_note: Option<TableImportNote>,
    pub replaces: Option<String>,
    pub fills: Option<&'a TableImportExisting>,
    pub problem: Option<UserProblem>,
}

impl Evaluated<'_> {
    pub(super) fn note(&self) -> Option<TableImportNote> {
        if let Some(gift) = self.entry.as_ref().and_then(|entry| entry.gift) {
            Some(match gift {
                NonPullRoll::Gift => TableImportNote::Gift,
                NonPullRoll::Sleep => TableImportNote::Sleep,
            })
        } else if self.fills.is_some() {
            Some(TableImportNote::Pulls)
        } else if self.replaces.is_some() {
            Some(TableImportNote::Replaces)
        } else {
            self.check_note
        }
    }

    fn open(&self) -> bool {
        self.status == TableImportStatus::New && self.replaces.is_none() && self.fills.is_none()
    }
}

pub(super) fn pool<'a>(
    ctx: &'a TableImportContext<'_>,
    kind: PoolKind,
) -> Option<&'a TableImportPool> {
    ctx.pools.iter().find(|pool| pool.pool_kind == kind)
}

pub(super) fn evaluate<'a>(
    table: &'a Table,
    lexicon: &Lexicon<'_>,
    ctx: &'a TableImportContext,
    options: &Options<'_>,
    checks: &Limits<'_>,
) -> Vec<Evaluated<'a>> {
    let mut rows = table
        .rows
        .iter()
        .map(|(line, cells)| read_row(*line, cells, table, lexicon, ctx, options, checks))
        .collect::<Vec<_>>();
    let mut existing = Existing::new(ctx);

    let same_pulls =
        |have: &TableImportExisting, entry: &Entry| have.five.map(|five| five.pulls) == entry.pulls;
    for (exact, any_pulls) in [(true, false), (true, true), (false, false), (false, true)] {
        for row in rows.iter_mut().filter(|row| row.open()) {
            let Some(entry) = row.entry.as_ref().filter(|entry| !entry.time.is_empty()) else {
                continue;
            };
            let time = entry.time.as_str();
            let found = existing
                .take(entry, |have, known| {
                    (any_pulls || same_pulls(have, entry))
                        && known.is_some_and(|known| {
                            known == time
                                || !exact && (known.starts_with(time) || time.starts_with(known))
                        })
                })
                .or_else(|| {
                    existing.take(entry, |have, known| {
                        !exact
                            && any_pulls
                            && known.is_none()
                            && (have.occurrence_id.is_none()
                                || have.occurrence_id.as_deref() == entry.occurrence_id.as_deref())
                    })
                });
            if let Some(have) = found {
                settle(row, have);
            }
        }
    }

    // Missing from the time the game records cover: a time zone, another account or a mistake, so
    // not added yet
    for row in rows.iter_mut().filter(|row| row.open()) {
        let Some(entry) = row.entry.as_ref().filter(|entry| !entry.time.is_empty()) else {
            continue;
        };
        let day = &entry.time[..10];
        let inside = pool(ctx, entry.pool).is_some_and(|pool| {
            matches!(
                (&pool.game_from, &pool.game_until),
                (Some(from), Some(until)) if day >= &from[..10] && day <= &until[..10]
            )
        });
        if inside {
            row.status = TableImportStatus::Odd;
        }
    }

    for any_pulls in [false, true] {
        for row in rows.iter_mut().filter(|row| row.open()) {
            let Some(entry) = row.entry.as_ref().filter(|entry| entry.time.is_empty()) else {
                continue;
            };
            let found = existing.take(entry, |have, _| any_pulls || same_pulls(have, entry));
            if let Some(have) = found {
                settle(row, have);
            }
        }
    }
    rows
}

fn settle<'a>(row: &mut Evaluated<'a>, have: &'a TableImportExisting) {
    let Some(entry) = row.entry.as_mut() else {
        return;
    };
    let fills_pulls = have
        .five
        .is_some_and(|five| !five.exact && entry.pulls.is_some_and(|pulls| pulls >= five.pulls));
    let coarser = have.time.as_deref().map_or(0, str::len) < entry.time.len();
    if have.manual && (coarser || fills_pulls) {
        row.replaces = Some(have.id.to_string());
        if entry.pulls.is_none() {
            entry.pulls = have.five.filter(|five| five.exact).map(|five| five.pulls);
        }
        if entry.occurrence_id.is_none() {
            entry.occurrence_id = have.occurrence_id.as_deref().map(str::to_owned);
        }
        if entry.time.is_empty() {
            entry.time = have.time.as_deref().unwrap_or_default().to_owned();
        }
    } else if !have.manual && fills_pulls {
        row.fills = Some(have);
    } else {
        row.status = TableImportStatus::Have;
    }
}

pub(super) fn shift_of(rows: &[Evaluated<'_>], ctx: &TableImportContext) -> Option<i64> {
    let entries_with = |status| {
        rows.iter()
            .filter(move |row| row.status == status)
            .filter_map(|row| row.entry.as_ref())
    };
    let odd = entries_with(TableImportStatus::Odd).collect::<Vec<_>>();
    if odd.is_empty() || odd.iter().any(|entry| entry.time.len() < 16) {
        return None;
    }
    let at = |entry: &Entry, time: &str| {
        pool(ctx, entry.pool).is_some_and(|pool| {
            pool.records.iter().any(|have| {
                !have.manual
                    && have.item_id == entry.item_id
                    && have.gift == entry.gift.is_some()
                    && have
                        .time
                        .as_deref()
                        .is_some_and(|known| known.starts_with(time))
            })
        })
    };
    if entries_with(TableImportStatus::Have)
        .any(|entry| entry.time.len() > 15 && at(entry, &entry.time))
    {
        return None;
    }
    (1..=SHIFT_LIMIT_HOURS)
        .flat_map(|hours| [hours, -hours])
        .find(|hours| {
            odd.iter()
                .all(|entry| at(entry, &shift_time(&entry.time, *hours)))
        })
}

fn read_row<'a>(
    line: u64,
    cells: &'a [String],
    table: &Table,
    lexicon: &Lexicon<'_>,
    ctx: &TableImportContext,
    options: &Options<'_>,
    checks: &Limits<'_>,
) -> Evaluated<'a> {
    let mut row = Evaluated {
        line,
        cells,
        status: TableImportStatus::Check,
        item_id: None,
        suggestions: Vec::new(),
        entry: None,
        check_note: None,
        replaces: None,
        fills: None,
        problem: None,
    };
    let cell = |field| table.cell(cells, field);
    let raw = cell(Field::Item);
    if raw.is_empty() {
        row.status = TableImportStatus::Skip;
        return row;
    }
    if cell(Field::Origin) == "hidden" {
        row.status = TableImportStatus::Skip;
        row.check_note = Some(TableImportNote::Hidden);
        return row;
    }
    let rarity = cell(Field::Rarity)
        .trim_end_matches(['★', '*', '☆'])
        .trim()
        .parse()
        .ok();
    let resolved = match options.fixes.get(&line).map(String::as_str) {
        Some("") => {
            row.status = TableImportStatus::Skip;
            return row;
        }
        Some(item_id) => Ok(item_id.to_string()),
        None => lexicon.resolve(raw, rarity),
    };
    let item_id = match resolved {
        Ok(item_id) => item_id,
        Err(suggestions) => {
            row.suggestions = suggestions;
            return row;
        }
    };
    row.item_id = Some(item_id.clone());

    let pool = lexicon
        .pool_kind(cell(Field::Kind))
        .or_else(|| lexicon.pool_kind(cell(Field::Banner)))
        .or_else(|| {
            let kinds = &lexicon.banner(cell(Field::Banner))?.kinds;
            kinds.first().copied().filter(|_| kinds.len() == 1)
        })
        .or_else(|| pool_kind_from_lottery(cell(Field::Lottery)))
        .unwrap_or_else(|| lexicon.default_pool(&item_id));
    let five = lexicon.is_five(pool, &item_id);
    let when = cell(Field::Time);
    let Some(time) = (if when.is_empty() {
        Some(String::new())
    } else {
        stamp(when)
    }) else {
        row.problem = Some(problem(UserProblemField::Time, UserProblemCode::Format));
        return row;
    };
    let time = if options.shift_hours != 0 && time.len() > 10 {
        shift_time(&time, options.shift_hours)
    } else {
        time
    };
    if time.is_empty() && !five {
        row.problem = Some(problem(UserProblemField::Time, UserProblemCode::Required));
        return row;
    }
    if !time.is_empty() && time[..10] > *ctx.today {
        row.problem = Some(checks.date_range());
        return row;
    }
    let occurrence_id = if pool == PoolKind::MonopolyStandard {
        None
    } else {
        occurrence(pool, &item_id, &time, table, cells, lexicon, ctx)
            .map(|o| o.occurrence_id.clone())
    };
    let roll = cell(Field::Roll);
    let gift = lexicon.gift(roll).or_else(|| {
        (table.has(Field::PullNo) && cell(Field::PullNo).is_empty()).then_some(NonPullRoll::Gift)
    });
    let roll_points = roll
        .parse::<i64>()
        .ok()
        .filter(|points| accepts_roll_points(pool) && ROLL_POINTS.contains(points));
    row.status = TableImportStatus::New;
    row.entry = Some(Entry {
        pool,
        item_id,
        time,
        occurrence_id,
        gift,
        pulls: cell(Field::Pulls)
            .parse()
            .ok()
            .filter(|_| five && gift.is_none()),
        roll_points,
        count: cell(Field::Count).parse().ok().filter(|count| *count > 0),
    });
    row
}

fn occurrence<'c>(
    pool_kind: PoolKind,
    item_id: &str,
    time: &str,
    table: &Table,
    cells: &[String],
    lexicon: &Lexicon<'_>,
    ctx: &'c TableImportContext,
) -> Option<&'c TableImportOccurrence> {
    let lottery = table.cell(cells, Field::Lottery);
    let banner = lexicon.banner(table.cell(cells, Field::Banner));
    let candidates = ctx
        .occurrences
        .iter()
        .filter(|o| o.pool_kind == pool_kind)
        .filter(|o| {
            if time.is_empty() {
                o.active_from[..10] <= *ctx.today
            } else {
                time >= &o.active_from[..time.len().min(o.active_from.len())]
                    && time <= o.active_until.as_str()
            }
        })
        .filter(|o| {
            let key = source_key(&o.source_id);
            if lottery.is_empty() {
                banner.is_some_and(|banner| banner.sources.contains(&key))
                    || lexicon.is_rate_up(&o.source_id, item_id)
            } else {
                source_key(lottery) == key
            }
        })
        .collect::<Vec<_>>();
    if let [only] = candidates.as_slice() {
        return Some(only);
    }
    let from = pool(ctx, pool_kind)?
        .game_from
        .as_deref()
        .filter(|_| time.is_empty())?;
    match candidates
        .into_iter()
        .filter(|o| o.active_from.as_str() < from)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [only] => Some(only),
        _ => None,
    }
}

struct Existing<'a> {
    groups: HashMap<&'a str, Vec<Candidate<'a>>>,
    taken: HashSet<&'a str>,
}

#[derive(Clone, Copy)]
struct Candidate<'a> {
    pool: PoolKind,
    have: &'a TableImportExisting,
    time: Option<&'a str>,
}

impl<'a> Existing<'a> {
    fn new(ctx: &'a TableImportContext) -> Self {
        let mut groups = HashMap::<_, Vec<_>>::new();
        for pool in &ctx.pools {
            for have in &pool.records {
                groups
                    .entry(have.item_id.as_str())
                    .or_default()
                    .push(Candidate {
                        pool: pool.pool_kind,
                        have,
                        time: have.time.as_deref(),
                    });
            }
            for have in &pool.records {
                if let Some(original) = &have.original {
                    groups
                        .entry(original.item_id.as_str())
                        .or_default()
                        .push(Candidate {
                            pool: pool.pool_kind,
                            have,
                            time: original.time.as_deref(),
                        });
                }
            }
        }
        Self {
            groups,
            taken: HashSet::new(),
        }
    }

    fn take(
        &mut self,
        entry: &Entry,
        test: impl Fn(&TableImportExisting, Option<&str>) -> bool,
    ) -> Option<&'a TableImportExisting> {
        let group = self.groups.get_mut(entry.item_id.as_str())?;
        let index = group.iter().position(|candidate| {
            candidate.pool == entry.pool
                && candidate.have.gift == entry.gift.is_some()
                && !self.taken.contains(candidate.have.id.as_str())
                && test(candidate.have, candidate.time)
        })?;
        let have = group.remove(index).have;
        self.taken.insert(have.id.as_str());
        Some(have)
    }
}
