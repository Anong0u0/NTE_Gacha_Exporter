use super::TableImportStatus;
use super::matching::Evaluated;
use crate::{ManualRecordInput, UserChange};

pub(super) fn build(rows: &[Evaluated<'_>], detail: bool, batch: &str) -> UserChange {
    let new_rows = || {
        rows.iter()
            .filter(|row| row.status == TableImportStatus::New)
    };
    let mut changes = new_rows()
        .filter_map(|row| row.replaces.clone())
        .map(|id| UserChange::DeleteManual { id })
        .collect::<Vec<_>>();
    for row in new_rows() {
        if let (Some(have), Some(entry)) = (row.fills, &row.entry) {
            let edit = have.edit.clone().unwrap_or_default();
            changes.push(UserChange::EditGame {
                record_id: have.id.to_string(),
                item_id: edit.item_id,
                time: edit.time,
                five_pulls: entry.pulls,
            });
        }
    }
    let mut added = new_rows()
        .filter(|row| row.fills.is_none())
        .filter_map(|row| row.entry.as_ref())
        .collect::<Vec<_>>();
    if let (Some(first), Some(last)) = (added.first(), added.last())
        && first.time > last.time
    {
        added.reverse();
    }
    changes.extend(added.into_iter().map(|entry| UserChange::PutManual {
        record: ManualRecordInput {
            batch: Some(batch.to_string()),
            ..entry.record(detail)
        },
    }));
    UserChange::Batch { changes }
}
