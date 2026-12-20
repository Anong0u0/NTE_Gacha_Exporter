use super::change::Session;
use super::preview::affected_pools;
use crate::table_import::{
    TableImportContext, TableImportExisting, TableImportFive, TableImportOccurrence,
    TableImportPool, parse_table_import,
};
use crate::timeline::{POOL_KINDS, build_timeline, is_non_pull_label, user_occurrences};
use crate::{
    GuiError, MapData, PityState, PoolKind, PreviewNumber, ProfileData, RecordOrigin, SharedRecord,
    TableImportPreview, TableImportRequest, TableImporter, classify_pool_id,
};

pub fn preview_table_import(
    data: ProfileData<'_>,
    map: &MapData,
    request: &TableImportRequest,
) -> Result<TableImportPreview, GuiError> {
    TableImporter::new(map)?.preview(data, request)
}

impl TableImporter<'_> {
    pub fn preview(
        &self,
        data: ProfileData<'_>,
        request: &TableImportRequest,
    ) -> Result<TableImportPreview, GuiError> {
        let map = self.map();
        let mut before = build_timeline(data, map)?;
        let context = self.context(data, std::mem::take(&mut before.records));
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

    fn context(&self, data: ProfileData<'_>, records: Vec<SharedRecord>) -> TableImportContext<'_> {
        let mut pools = POOL_KINDS.map(|pool_kind| {
            let times = data
                .records
                .iter()
                .filter(|record| classify_pool_id(&record.pool_id).ok() == Some(pool_kind))
                .filter_map(|record| record.time.as_ref());
            TableImportPool {
                pool_kind,
                game_from: times.clone().min().cloned(),
                game_until: times.max().cloned(),
                records: Vec::new(),
            }
        });
        for record in records {
            let pool = pools
                .iter_mut()
                .find(|pool| pool.pool_kind == record.pool_kind)
                .expect("pool kind has an import group");
            pool.records.push(TableImportExisting {
                edit: data.user.edits.get(record.record_id.as_str()).cloned(),
                id: record.record_id.clone(),
                manual: record.origin == RecordOrigin::Manual,
                item_id: record.reward.item_id.clone(),
                time: record.time.clone(),
                occurrence_id: record.derived.banner_occurrence_id.clone(),
                gift: is_non_pull_label(record.reward.roll_label_id.as_deref()),
                five: (record.derived.hit_rarity == Some(5)).then(|| TableImportFive {
                    pulls: record.derived.pity_5_before + 1,
                    exact: record.derived.pity_5_state == PityState::Exact,
                }),
                original: record.original.as_deref().cloned(),
            });
        }
        TableImportContext {
            importer: self.clone(),
            occurrences: user_occurrences(self.map())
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
            pools: pools.into(),
            today: data.today.to_string(),
        }
    }
}
