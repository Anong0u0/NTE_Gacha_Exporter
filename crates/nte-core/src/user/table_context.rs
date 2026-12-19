use super::change::Session;
use super::preview::affected_pools;
use crate::table_import::{
    TableImportContext, TableImportExisting, TableImportFive, TableImportOccurrence,
    TableImportPool, parse_table_import,
};
use crate::timeline::{POOL_KINDS, Timeline, build_timeline, is_non_pull_label, user_occurrences};
use crate::{
    GuiError, MapData, PityState, PoolKind, PreviewNumber, ProfileData, RecordOrigin,
    TableImportPreview, TableImportRequest, available_locales, bundled_map, classify_pool_id,
};

pub fn preview_table_import(
    data: ProfileData<'_>,
    map: &MapData,
    request: &TableImportRequest,
) -> Result<TableImportPreview, GuiError> {
    let before = build_timeline(data, map)?;
    let context = table_import_context(data, map, &before)?;
    let mut preview = parse_table_import(request, &context)?;
    if preview.counts.new > 0 {
        let mut session = Session::new(data, map);
        let pools = affected_pools(&session, &preview.changes)?;
        session.apply(&preview.changes)?;
        let after = session.entries()?;
        preview.total_pulls = Some(PreviewNumber {
            before: pools
                .iter()
                .map(|&kind| before.pool(kind).total_pulls)
                .sum(),
            after: after.total_pulls(&pools, &session.user.current_pity),
        });
    }
    Ok(preview)
}

fn table_import_context<'a>(
    data: ProfileData<'_>,
    map: &'a MapData,
    timeline: &Timeline,
) -> Result<TableImportContext<'a>, GuiError> {
    let pools = POOL_KINDS
        .into_iter()
        .map(|pool_kind| {
            let times = data
                .records
                .iter()
                .filter(|record| classify_pool_id(&record.pool_id).ok() == Some(pool_kind))
                .filter_map(|record| record.time.clone());
            TableImportPool {
                pool_kind,
                game_from: times.clone().min(),
                game_until: times.max(),
                records: timeline
                    .records
                    .iter()
                    .filter(|record| record.pool_kind == pool_kind)
                    .map(|record| TableImportExisting {
                        id: record.record_id.clone(),
                        manual: record.origin == RecordOrigin::Manual,
                        item_id: record.item_id.clone(),
                        time: record.time.clone(),
                        occurrence_id: record.derived.banner_occurrence_id.clone(),
                        gift: is_non_pull_label(record.roll_label_id.as_deref()),
                        five: (record.derived.hit_rarity == Some(5)).then(|| TableImportFive {
                            pulls: record.derived.pity_5_before + 1,
                            exact: record.derived.pity_5_state == PityState::Exact,
                        }),
                        edit: data.user.edits.get(&record.record_id).cloned(),
                        original: record.original.clone(),
                    })
                    .collect(),
            }
        })
        .collect();
    let mut maps = vec![map];
    for locale in available_locales() {
        let other = bundled_map(&locale)?;
        if !std::ptr::eq(map, other) {
            maps.push(other);
        }
    }
    Ok(TableImportContext {
        maps,
        occurrences: user_occurrences(map)
            .into_iter()
            .filter(|occurrence| occurrence.pool_kind != PoolKind::MonopolyStandard)
            .filter_map(|occurrence| {
                Some(TableImportOccurrence {
                    active_from: occurrence.active_from?,
                    active_until: occurrence.active_until?,
                    occurrence_id: occurrence.occurrence_id,
                    pool_kind: occurrence.pool_kind,
                    source_id: occurrence.source_id,
                })
            })
            .collect(),
        pools,
        today: data.today.to_string(),
    })
}
