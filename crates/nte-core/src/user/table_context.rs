use crate::timeline::{POOL_KINDS, build_timeline, is_non_pull_label, user_occurrences};
use crate::{
    GuiError, MapData, PityState, PoolKind, ProfileData, RecordOrigin, TableImportContext,
    TableImportExisting, TableImportFive, TableImportOccurrence, TableImportPool,
    available_locales, classify_pool_id, load_map,
};

pub fn table_import_context(
    data: ProfileData<'_>,
    map: &MapData,
) -> Result<TableImportContext, GuiError> {
    let timeline = build_timeline(data, map)?;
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
    Ok(TableImportContext {
        maps: available_locales()
            .iter()
            .map(|locale| load_map(locale))
            .collect::<Result<_, _>>()?,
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
