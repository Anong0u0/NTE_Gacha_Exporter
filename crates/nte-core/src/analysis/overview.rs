use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use crate::MapData;
use crate::RuleResolutionIssue;
use crate::rules::{CURRENCY_PER_PULL, TEN_PULL_SIZE};
use crate::timeline::{PoolState, Timeline, TimelineGap, build_timeline, current_row_id};
use crate::{
    BannerSummary, DashboardOverview, DashboardSelection, DashboardSelectionDetail,
    DisplayRecord, FiveStarRecord, FiveStarResult, GuiError, ImportReport,
    ItemKind, ItemRank, NoDetailRow, PityState, PoolKind, PoolKindDetail, PoolKindSummary,
    Profile, ProfileAnalysisView, ProfileData, PullRarityBucket, PullRarityBucketKey,
    RarityBucket, RateUpResult, RecordBannerOption, RecordFilter, RecordFilterOptions,
    RecordItemKindOption, RecordList, RecordOrigin, RecordRollBucketOption, RecordRow, RollBucket,
    SortDirection, TimeBucketSummary, TimeStats,
};
use crate::{fallback_rule_for, fallback_rule_resolution};

pub fn dashboard_overview(
    profile: Profile,
    last_run: Option<ImportReport>,
    data: ProfileData<'_>,
    map: &MapData,
) -> Result<DashboardOverview, GuiError> {
    Ok(AnalysisSnapshot::new(data, map)?.dashboard_overview(profile, last_run, None))
}

pub fn pool_kind_detail(
    data: ProfileData<'_>,
    map: &MapData,
    pool_kind: PoolKind,
) -> Result<PoolKindDetail, GuiError> {
    Ok(AnalysisSnapshot::new(data, map)?
        .pool_kind_detail(pool_kind)
        .into())
}

pub fn dashboard_selection_detail(
    data: ProfileData<'_>,
    map: &MapData,
    selection: &DashboardSelection,
) -> Result<DashboardSelectionDetail, GuiError> {
    Ok(AnalysisSnapshot::new(data, map)?.dashboard_selection_detail(selection))
}

pub fn profile_analysis_view(
    profile: Profile,
    last_run: Option<ImportReport>,
    data: ProfileData<'_>,
    map: &MapData,
    selection: &DashboardSelection,
    record_filter: &RecordFilter,
) -> Result<ProfileAnalysisView, GuiError> {
    Ok(AnalysisSnapshot::new(data, map)?
        .profile_analysis_view(profile, last_run, selection, record_filter))
}

struct AnalysisSnapshot<'a> {
    timeline: Timeline,
    map: &'a MapData,
}

impl<'a> AnalysisSnapshot<'a> {
    fn new(data: ProfileData<'_>, map: &'a MapData) -> Result<Self, GuiError> {
        Ok(Self {
            timeline: build_timeline(data, map)?,
            map,
        })
    }

    fn profile_analysis_view(
        &self,
        profile: Profile,
        last_run: Option<ImportReport>,
        selection: &DashboardSelection,
        record_filter: &RecordFilter,
    ) -> ProfileAnalysisView {
        let selected_detail = self.dashboard_selection_detail(selection);
        let pool_summary = matches!(selection, DashboardSelection::PoolKind { .. })
            .then_some(&selected_detail.summary);
        ProfileAnalysisView {
            overview: self.dashboard_overview(profile, last_run, pool_summary),
            selected_detail,
            record_filter_options: record_filter_options_from_display_records(
                &self.timeline.records,
                self.map,
            ),
            record_page: record_page_from_timeline(&self.timeline, record_filter),
        }
    }

    fn dashboard_overview(
        &self,
        profile: Profile,
        last_run: Option<ImportReport>,
        selected: Option<&PoolKindSummary>,
    ) -> DashboardOverview {
        let records = &self.timeline.records;
        DashboardOverview {
            profile,
            last_run,
            total_records: records.len() as u64,
            pool_kinds: crate::timeline::POOL_KINDS
                .into_iter()
                .map(|kind| {
                    if let Some(summary) = selected.filter(|summary| summary.pool_kind == kind) {
                        return summary.clone();
                    }
                    let pool_records = records
                        .iter()
                        .filter(|record| record.pool_kind == kind)
                        .collect::<Vec<_>>();
                    pool_summary(
                        &self.timeline,
                        kind,
                        self.map.pool_kind_label(kind),
                        None,
                        &pool_records,
                        self.timeline.pool(kind).no_detail_pulls,
                    )
                })
                .collect(),
            banner_occurrences: banner_summaries(records, &self.timeline.gaps),
            time_stats: time_stats(records),
            rarity_distribution: rarity_distribution_from_display_refs(records.iter()),
            item_ranking: item_ranking_from_display_refs(records.iter(), self.map),
        }
    }

    fn pool_kind_detail(&self, pool_kind: PoolKind) -> DashboardSelectionDetail {
        selection_detail(
            &self.timeline,
            self.map,
            pool_kind,
            self.map.pool_kind_label(pool_kind),
            None,
        )
    }

    fn dashboard_selection_detail(
        &self,
        selection: &DashboardSelection,
    ) -> DashboardSelectionDetail {
        match selection {
            DashboardSelection::PoolKind { pool_kind } => self.pool_kind_detail(*pool_kind),
            DashboardSelection::BannerOccurrence {
                pool_kind,
                occurrence_id,
            } => {
                let label = self
                    .timeline
                    .records
                    .iter()
                    .find(|record| {
                        record.derived.banner_occurrence_id.as_deref()
                            == Some(occurrence_id.as_str())
                    })
                    .map(banner_occurrence_title)
                    .unwrap_or_else(|| occurrence_id.clone());
                selection_detail(
                    &self.timeline,
                    self.map,
                    *pool_kind,
                    label,
                    Some(occurrence_id.as_str()),
                )
            }
        }
    }
}

impl From<DashboardSelectionDetail> for PoolKindDetail {
    fn from(value: DashboardSelectionDetail) -> Self {
        Self {
            summary: value.summary,
            five_star_history: value.five_star_history,
            five_star_wall_history: value.five_star_wall_history,
            five_star_wall: value.five_star_wall,
        }
    }
}

fn selection_detail(
    timeline: &Timeline,
    map: &MapData,
    pool_kind: PoolKind,
    label: String,
    occurrence_id: Option<&str>,
) -> DashboardSelectionDetail {
    let pool_kind_records = timeline
        .records
        .iter()
        .filter(|record| record.pool_kind == pool_kind)
        .collect::<Vec<_>>();
    let pool_records = pool_kind_records
        .iter()
        .copied()
        .filter(|record| {
            occurrence_id.is_none_or(|occurrence_id| {
                record.derived.banner_occurrence_id.as_deref() == Some(occurrence_id)
            })
        })
        .collect::<Vec<_>>();
    let no_detail_pulls = occurrence_id.map_or_else(
        || timeline.pool(pool_kind).no_detail_pulls,
        |id| no_detail_pulls_in(&timeline.gaps, id),
    );
    let five_star_distances = five_star_distances_by_record_id(&pool_kind_records, pool_kind);

    let mut five_star_records = pool_records
        .iter()
        .copied()
        .filter(|record| record.derived.hit_rarity == Some(5))
        .collect::<Vec<_>>();
    five_star_records.sort_by_key(|record| scoped_pull_no(record, occurrence_id));
    let five_star_history = five_star_records
        .into_iter()
        .map(|record| five_star_record(record, five_star_distances.get(&record.record_id).copied()))
        .collect::<Vec<_>>();
    let five_star_wall_history = pool_records
        .iter()
        .rev()
        .copied()
        .filter(|record| is_five_star_wall_record(record, pool_kind))
        .map(|record| five_star_record(record, five_star_distances.get(&record.record_id).copied()))
        .collect::<Vec<_>>();
    let five_star_wall =
        wall::five_star_wall(&five_star_wall_history, pool_kind, occurrence_id.is_some());
    DashboardSelectionDetail {
        summary: pool_summary(
            timeline,
            pool_kind,
            label,
            occurrence_id,
            &pool_records,
            no_detail_pulls,
        ),
        five_star_wall,
        five_star_history,
        five_star_wall_history,
        rarity_distribution: rarity_distribution_from_display_refs(pool_records.iter().copied()),
        hit_rarity_distribution: hit_rarity_distribution_from_display_refs(
            pool_records.iter().copied(),
        ),
        pull_rarity_distribution: pull_rarity_distribution_from_display_refs(
            pool_records.iter().copied(),
            pool_kind,
            no_detail_pulls,
        ),
        item_ranking: item_ranking_from_display_refs(pool_records.iter().copied(), map),
    }
}

fn pool_summary(
    timeline: &Timeline,
    pool_kind: PoolKind,
    label: String,
    occurrence_id: Option<&str>,
    pool_records: &[&DisplayRecord],
    no_detail_pulls: u64,
) -> PoolKindSummary {
    let pool = occurrence_id.is_none().then(|| timeline.pool(pool_kind));
    let total_pulls = count_pulls(pool_records) + no_detail_pulls;
    let pity_distances = pool_records
        .iter()
        .filter_map(|record| hit_pity_distance(record, 5))
        .collect::<Vec<_>>();
    let hit_count = count_hits(pool_records, 5);
    let five_star_item_count = count_items_by_rarity(pool_records, 5);
    let four_star_count = count_hits(pool_records, 4);
    let average_5star_pity = average_u64(&pity_distances);
    let average_4star_pity =
        average_4star_pity_from_display_refs(pool_records.iter().copied(), occurrence_id);
    let min_5star_pity = pity_distances.iter().min().copied();
    let max_5star_pity = pity_distances.iter().max().copied();

    let up_count = count_item_rate_up(pool_records, 5, RateUpResult::Up);
    let off_rate_count = count_item_rate_up(pool_records, 5, RateUpResult::OffRate);
    let not_applicable_rate_up_count =
        count_item_rate_up(pool_records, 5, RateUpResult::NotApplicable);
    let unknown_rate_up_count = count_item_rate_up(pool_records, 5, RateUpResult::Unknown);
    let rate_up_4_count = count_hit_rate_up(pool_records, 4, RateUpResult::Up);
    let off_rate_4_count = count_hit_rate_up(pool_records, 4, RateUpResult::OffRate);
    let not_applicable_rate_up_4_count =
        count_hit_rate_up(pool_records, 4, RateUpResult::NotApplicable);
    let unknown_rate_up_4_count = count_hit_rate_up(pool_records, 4, RateUpResult::Unknown);
    let summary_rule = pool_records
        .first()
        .map(|record| record.derived.rule.clone())
        .unwrap_or_else(|| {
            fallback_rule_resolution(
                pool_kind,
                RuleResolutionIssue::FallbackPoolKind,
                "pool has no records; using pool-kind fallback",
            )
            .view()
        });
    let hard_pity = summary_rule
        .hard_pity_5
        .or_else(|| fallback_rule_for(pool_kind).hard_pity_5)
        .unwrap_or_default();
    let early_hit_count = pity_distances
        .iter()
        .filter(|distance| **distance < hard_pity)
        .count() as u64;
    let rate_up_sample_count = up_count + off_rate_count;
    let observed_up_rate =
        (rate_up_sample_count > 0).then(|| up_count as f64 / rate_up_sample_count as f64);
    let fork_win_stats = fork_win_stats(pool_records.iter().copied());
    let latest_5star = pool_records
        .iter()
        .copied()
        .filter(|record| record.derived.hit_rarity == Some(5))
        .max_by_key(|record| scoped_pull_no(record, occurrence_id))
        .cloned();
    let latest_5star_any = pool_records
        .iter()
        .rev()
        .copied()
        .find(|record| is_five_star_wall_record(record, pool_kind))
        .cloned();
    let latest = latest_countable_record(pool_records, occurrence_id);
    let resource = resource_counters(pool_records.iter().copied());
    let roll_point_costs = roll_point_costs_to_5star(pool_records.iter().copied(), occurrence_id);

    PoolKindSummary {
        pool_kind,
        label,
        total_pulls,
        pull_currency: total_pulls * CURRENCY_PER_PULL,
        ten_pull_size: TEN_PULL_SIZE,
        roll_points_total: resource.total,
        known_roll_point_records: resource.known,
        missing_roll_point_records: resource.missing + no_detail_pulls,
        hit_count,
        five_star_item_count,
        current_pity: pool.map_or_else(
            || {
                latest
                    .map(current_5star_pity_after_record)
                    .unwrap_or_default()
            },
            |pool| pool.five,
        ),
        current_ten_pull_progress: pool.map_or_else(
            || latest.and_then(|record| record.derived.ten_pull_progress_after),
            |pool| pool.four.map(|four| four as u8),
        ),
        current_guarantee: latest
            .and_then(|record| record.derived.guarantee_5_after)
            .unwrap_or(false),
        hard_pity,
        average_5star_pity,
        average_4star_pity,
        min_5star_pity,
        max_5star_pity,
        early_hit_count,
        up_count,
        off_rate_count,
        not_applicable_rate_up_count,
        unknown_rate_up_count,
        observed_up_rate,
        fork_win_count: fork_win_stats.win_count,
        fork_loss_count: fork_win_stats.loss_count,
        fork_forced_up_count: fork_win_stats.forced_up_count,
        fork_observed_25_75_win_rate: fork_win_stats.observed_win_rate(),
        latest_5star,
        latest_5star_any,
        four_star_count,
        rate_up_4_count,
        off_rate_4_count,
        not_applicable_rate_up_4_count,
        unknown_rate_up_4_count,
        average_roll_points_to_5star: average_i64(&roll_point_costs),
        roll_point_cost_samples_5star: roll_point_costs.len() as u64,
    }
}

fn no_detail_pulls_in(gaps: &[TimelineGap], occurrence_id: &str) -> u64 {
    gaps.iter()
        .filter(|gap| gap.row.banner_occurrence.occurrence_id.as_deref() == Some(occurrence_id))
        .map(|gap| gap.row.pulls)
        .sum()
}

#[derive(Debug, Clone, Copy)]
struct FiveStarDistances {
    five_star_distance: u64,
    focused_distance: Option<u64>,
    focused_state: Option<PityState>,
}

fn five_star_record(record: &DisplayRecord, distances: Option<FiveStarDistances>) -> FiveStarRecord {
    let fallback_distance = record.derived.pity_5_before + 1;
    FiveStarRecord {
        record: record.clone(),
        pity_distance: fallback_distance,
        five_star_distance: distances
            .map(|distances| distances.five_star_distance)
            .unwrap_or(fallback_distance),
        focused_distance: distances.and_then(|distances| distances.focused_distance),
        focused_state: distances.and_then(|distances| distances.focused_state),
        result: five_star_result(record.derived.rate_up_result),
        pity_state: record.derived.pity_5_state,
        guarantee_before: record.derived.guarantee_5_before,
        guarantee_after: record.derived.guarantee_5_after,
    }
}

fn five_star_distances_by_record_id(
    pool_kind_records: &[&DisplayRecord],
    pool_kind: PoolKind,
) -> HashMap<String, FiveStarDistances> {
    let mut distances = HashMap::new();
    let records_with_pool_pull = records_with_effective_pull(pool_kind_records);
    let mut last_five_star_pull = None;
    let mut current_five_star_distance = None;

    for (record, effective_pull) in records_with_pool_pull.iter().copied() {
        if !is_five_star_wall_record(record, pool_kind) {
            continue;
        }

        let five_star_distance = if last_five_star_pull.is_some_and(|pull| effective_pull <= pull) {
            current_five_star_distance.unwrap_or(0)
        } else {
            let distance = effective_pull - last_five_star_pull.unwrap_or(0);
            last_five_star_pull = Some(effective_pull);
            current_five_star_distance = Some(distance);
            distance
        };

        distances.insert(
            record.record_id.clone(),
            FiveStarDistances {
                five_star_distance,
                focused_distance: None,
                focused_state: None,
            },
        );
    }

    let mut last_focused_pull = None;
    let mut current_focused = None;
    let mut spanned = PityState::Exact;

    for (record, effective_pull) in records_with_pool_pull {
        if record.derived.hit_rarity == Some(5) {
            spanned = spanned.max(record.derived.pity_5_state);
        }
        if !is_focused_five_star_wall_record(record) {
            continue;
        }

        let (focused_distance, focused_state) =
            if last_focused_pull.is_some_and(|pull| effective_pull <= pull) {
                current_focused.unwrap_or((0, PityState::Exact))
            } else {
                let focused = (effective_pull - last_focused_pull.unwrap_or(0), spanned);
                last_focused_pull = Some(effective_pull);
                current_focused = Some(focused);
                spanned = PityState::Exact;
                focused
            };

        distances.insert(
            record.record_id.clone(),
            FiveStarDistances {
                five_star_distance: distances
                    .get(&record.record_id)
                    .map(|distances| distances.five_star_distance)
                    .unwrap_or(record.derived.pity_5_before + 1),
                focused_distance: Some(focused_distance),
                focused_state: Some(focused_state),
            },
        );
    }
    distances
}

fn records_with_effective_pull<'a>(
    records: &[&'a DisplayRecord],
) -> Vec<(&'a DisplayRecord, u64)> {
    let mut fallback_pull = 0_u64;
    let mut current_pull = 0_u64;
    let mut records_with_effective_pull = Vec::with_capacity(records.len());
    for record in records.iter().copied() {
        if record.derived.counts_as_pull {
            fallback_pull += 1;
            current_pull = record
                .derived
                .pull_no_in_pool_kind
                .unwrap_or(fallback_pull);
        }
        let effective_pull = if current_pull > 0 {
            current_pull
        } else {
            record
                .derived
                .pull_no_in_pool_kind
                .unwrap_or(record.derived.pity_5_before + 1)
        };
        records_with_effective_pull.push((record, effective_pull.max(1)));
    }
    records_with_effective_pull.sort_by(|left, right| {
        left.1.cmp(&right.1).then_with(|| {
            right
                .0
                .derived
                .counts_as_pull
                .cmp(&left.0.derived.counts_as_pull)
        })
    });
    records_with_effective_pull
}

fn is_five_star_wall_record(record: &DisplayRecord, pool_kind: PoolKind) -> bool {
    record.origin != RecordOrigin::Hidden
        && match pool_kind {
        PoolKind::ForkLottery => record.derived.hit_rarity == Some(5),
        PoolKind::MonopolyLimited | PoolKind::MonopolyStandard => record.rarity == Some(5),
    }
}

fn five_star_result(result: RateUpResult) -> FiveStarResult {
    match result {
        RateUpResult::Up => FiveStarResult::Up,
        RateUpResult::OffRate => FiveStarResult::OffRate,
        RateUpResult::NotApplicable => FiveStarResult::NotApplicable,
        RateUpResult::Unknown => FiveStarResult::Unknown,
    }
}

#[derive(Default)]
struct ForkWinStats {
    win_count: u64,
    loss_count: u64,
    forced_up_count: u64,
}

impl ForkWinStats {
    fn observed_win_rate(&self) -> Option<f64> {
        let sample_count = self.win_count + self.loss_count;
        (sample_count > 0).then(|| self.win_count as f64 / sample_count as f64)
    }
}

fn fork_win_stats<'a>(records: impl IntoIterator<Item = &'a DisplayRecord>) -> ForkWinStats {
    let mut stats = ForkWinStats::default();
    for record in records {
        if record.pool_kind != PoolKind::ForkLottery || record.derived.hit_rarity != Some(5) {
            continue;
        }
        match record.derived.rate_up_result {
            RateUpResult::Up if record.derived.fork_forced_up == Some(true) => {
                stats.forced_up_count += 1;
            }
            RateUpResult::Up => stats.win_count += 1,
            RateUpResult::OffRate => stats.loss_count += 1,
            RateUpResult::NotApplicable | RateUpResult::Unknown => {}
        }
    }
    stats
}
