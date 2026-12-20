mod changes;
mod lexicon;
mod matching;
mod table;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use arcstr::ArcStr;
use serde::{Deserialize, Serialize};

use lexicon::{Field, Lexicon};

use crate::user::{Limits, now_micros};
use crate::{
    GuiError, ManualRecordInput, MapData, OriginalRecord, PoolKind, PreviewNumber, RecordEdit,
    UserChange, UserProblem,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TableImportRequest {
    pub text: String,
    #[serde(default)]
    pub path: Option<String>,
    pub time_shift_hours: i64,
    pub odd_as_new: bool,
    pub fixes: BTreeMap<u64, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TableImportPreview {
    pub total_pulls: Option<PreviewNumber>,
    pub rows: Vec<TableImportRow>,
    pub counts: TableImportCounts,
    pub suggested_shift_hours: Option<i64>,
    pub changes: UserChange,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TableImportRow {
    pub line: u64,
    pub item_text: String,
    pub time_text: String,
    pub status: TableImportStatus,
    pub note: Option<TableImportNote>,
    pub item_id: Option<String>,
    pub suggestions: Vec<String>,
    pub record: Option<ManualRecordInput>,
    pub problem: Option<UserProblem>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TableImportStatus {
    New,
    Have,
    Check,
    Odd,
    Skip,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TableImportNote {
    Gift,
    Sleep,
    Hidden,
    Pulls,
    Replaces,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TableImportCounts {
    pub all: u64,
    pub new: u64,
    pub have: u64,
    pub check: u64,
    pub odd: u64,
    pub skip: u64,
}

#[derive(Clone)]
pub struct TableImporter<'a>(Arc<Lexicon<'a>>);

impl<'a> TableImporter<'a> {
    pub fn new(map: &'a MapData) -> Result<Self, GuiError> {
        let mut maps = vec![map];
        for locale in crate::available_locales() {
            let other = crate::bundled_map(&locale)?;
            if !std::ptr::eq(map, other) {
                maps.push(other);
            }
        }
        Ok(Self(Arc::new(Lexicon::new(&maps))))
    }

    pub fn map(&self) -> &'a MapData {
        self.0.map
    }
}

pub struct TableImportContext<'a> {
    pub importer: TableImporter<'a>,
    pub occurrences: Vec<TableImportOccurrence>,
    pub pools: Vec<TableImportPool>,
    pub today: String,
}

#[derive(Debug, Clone)]
pub struct TableImportOccurrence {
    pub occurrence_id: String,
    pub pool_kind: PoolKind,
    pub source_id: String,
    pub active_from: String,
    pub active_until: String,
}

#[derive(Debug, Clone)]
pub struct TableImportPool {
    pub pool_kind: PoolKind,
    pub game_from: Option<String>,
    pub game_until: Option<String>,
    pub records: Vec<TableImportExisting>,
}

#[derive(Debug, Clone)]
pub struct TableImportExisting {
    pub id: ArcStr,
    pub manual: bool,
    pub item_id: ArcStr,
    pub time: Option<ArcStr>,
    pub occurrence_id: Option<ArcStr>,
    pub gift: bool,
    pub five: Option<TableImportFive>,
    pub edit: Option<RecordEdit>,
    pub original: Option<OriginalRecord>,
}

#[derive(Debug, Clone, Copy)]
pub struct TableImportFive {
    pub pulls: u64,
    pub exact: bool,
}

pub(crate) fn parse_table_import(
    request: &TableImportRequest,
    ctx: &TableImportContext,
) -> Result<TableImportPreview, GuiError> {
    let lexicon = ctx.importer.0.as_ref();
    let table = table::parse(&request.text, lexicon)?;
    let options = matching::Options {
        shift_hours: request.time_shift_hours,
        fixes: &request.fixes,
    };
    let checks = Limits::new(lexicon.map, &ctx.today);
    let mut rows = matching::evaluate(&table, lexicon, ctx, &options, &checks);
    let suggested_shift_hours = if options.shift_hours == 0 {
        matching::shift_of(&rows, ctx)
    } else {
        let plain = matching::Options {
            shift_hours: 0,
            fixes: options.fixes,
        };
        matching::shift_of(
            &matching::evaluate(&table, lexicon, ctx, &plain, &checks),
            ctx,
        )
    };
    let detail = rows
        .iter()
        .filter_map(|row| row.item_id.as_deref())
        .any(|item_id| lexicon.rarity(item_id) == Some(3));
    for row in &mut rows {
        // Time zone suggestions use the original matches, even when the user accepts odd rows.
        if request.odd_as_new && row.status == TableImportStatus::Odd {
            row.status = TableImportStatus::New;
        }
        if row.status != TableImportStatus::New {
            continue;
        }
        let found = row
            .entry
            .as_ref()
            .and_then(|entry| checks.manual(&entry.record(detail)).into_iter().next());
        if found.is_some() {
            row.status = TableImportStatus::Check;
            row.problem = found;
        }
    }
    let batch = format!("b{}", now_micros());
    let changes = changes::build(&rows, detail, &batch);

    let mut counts = TableImportCounts::default();
    for row in &rows {
        counts.all += 1;
        *match row.status {
            TableImportStatus::New => &mut counts.new,
            TableImportStatus::Have => &mut counts.have,
            TableImportStatus::Check => &mut counts.check,
            TableImportStatus::Odd => &mut counts.odd,
            TableImportStatus::Skip => &mut counts.skip,
        } += 1;
    }
    let rows = rows
        .into_iter()
        .map(|row| TableImportRow {
            note: row.note(),
            record: row.entry.as_ref().map(|entry| entry.record(detail)),
            line: row.line,
            item_text: table.cell(row.cells, Field::Item).to_string(),
            time_text: table.cell(row.cells, Field::Time).to_string(),
            status: row.status,
            item_id: row.item_id,
            suggestions: row.suggestions,
            problem: row.problem,
        })
        .collect();
    Ok(TableImportPreview {
        total_pulls: None,
        rows,
        counts,
        suggested_shift_hours,
        changes,
    })
}
