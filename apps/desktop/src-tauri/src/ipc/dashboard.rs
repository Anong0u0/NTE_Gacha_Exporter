use std::sync::Arc;

use arcstr::ArcStr;
use nte_core::{
    AssetRefs, BannerResolutionIssue, BannerSummary, CurrentPityRow, DashboardOverview,
    DashboardSelectionDetail, DisplayRecord, DisplayReward, FiveStarRecord, FiveStarWall,
    ForkResultMark, ImportReport, ItemKind, ItemRank, NoDetailRow, OriginalRecord, PityBadge,
    PityState, PoolKind, PoolKindSummary, Profile, ProfileAnalysisView, PullRarityBucket,
    RateUpResult, RecordDerived, RecordFilterOptions, RecordList, RecordOrigin, RecordRow,
    ResolvedBannerOccurrence, ResolvedBannerSource, SharedRecord,
};
use serde::{Serialize, Serializer};

// Serialize the fields rendered by the webview directly from the shared analysis.
#[derive(Serialize)]
pub(super) struct ProfileScreen(#[serde(with = "ProfileFields")] pub ProfileAnalysisView);

#[derive(Serialize)]
pub(super) struct Selection(#[serde(with = "Detail")] pub DashboardSelectionDetail);

#[derive(Serialize)]
pub(super) struct Page(#[serde(with = "PageFields")] pub RecordList);

macro_rules! project_list {
    ($name:ident, $item:ty, $fields:literal) => {
        fn $name<S: Serializer>(items: &[$item], serializer: S) -> Result<S::Ok, S::Error> {
            #[derive(Serialize)]
            struct Row<'a>(#[serde(with = $fields)] &'a $item);

            serializer.collect_seq(items.iter().map(Row))
        }
    };
}

project_list!(pools, PoolKindSummary, "Pool");
project_list!(banners, BannerSummary, "Banner");
project_list!(history, FiveStarRecord, "WallHit");
project_list!(rows, RecordRow, "PageRow");

#[derive(Serialize)]
#[serde(remote = "ProfileAnalysisView")]
struct ProfileFields {
    #[serde(with = "Overview")]
    overview: DashboardOverview,
    #[serde(with = "Detail")]
    selected_detail: DashboardSelectionDetail,
    record_filter_options: RecordFilterOptions,
    #[serde(with = "PageFields")]
    record_page: RecordList,
}

#[derive(Serialize)]
#[serde(remote = "DashboardOverview")]
struct Overview {
    profile: Profile,
    last_run: Option<ImportReport>,
    total_records: u64,
    #[serde(serialize_with = "pools")]
    pool_kinds: Vec<PoolKindSummary>,
    #[serde(serialize_with = "banners")]
    banner_occurrences: Vec<BannerSummary>,
}

#[derive(Serialize)]
#[serde(remote = "BannerSummary")]
struct Banner {
    occurrence_id: String,
    source_id: String,
    pool_kind: PoolKind,
    banner_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolution_issue: Option<BannerResolutionIssue>,
    title: String,
    version: Option<String>,
    asset_refs: AssetRefs,
}

#[derive(Serialize)]
#[serde(remote = "PoolKindSummary")]
struct Pool {
    pool_kind: PoolKind,
    label: String,
    total_pulls: u64,
    pull_currency: u64,
    ten_pull_size: u64,
    current_pity: u64,
    current_ten_pull_progress: Option<u8>,
    hard_pity: u64,
    average_5star_pity: Option<f64>,
    average_4star_pity: Option<f64>,
    fork_observed_25_75_win_rate: Option<f64>,
    #[serde(serialize_with = "latest_item")]
    latest_5star: Option<SharedRecord>,
    #[serde(serialize_with = "latest_item")]
    latest_5star_any: Option<SharedRecord>,
}

fn latest_item<S: Serializer>(
    row: &Option<SharedRecord>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Item<'a> {
        item_name: &'a str,
        count: Option<i64>,
    }
    row.as_ref()
        .map(|r| Item {
            item_name: &r.reward.item_name,
            count: r.reward.count,
        })
        .serialize(serializer)
}

#[derive(Serialize)]
#[serde(remote = "DashboardSelectionDetail")]
struct Detail {
    #[serde(with = "Pool")]
    summary: PoolKindSummary,
    #[serde(serialize_with = "history")]
    five_star_wall_history: Vec<FiveStarRecord>,
    five_star_wall: FiveStarWall,
    pull_rarity_distribution: Vec<PullRarityBucket>,
    item_ranking: Vec<ItemRank>,
}

#[derive(Serialize)]
#[serde(remote = "FiveStarRecord")]
struct WallHit {
    #[serde(with = "WallRecord")]
    record: SharedRecord,
    pity_state: PityState,
}

#[derive(Serialize)]
#[serde(remote = "DisplayRecord")]
struct WallRecord {
    record_id: ArcStr,
    source_order: u64,
    time: Option<ArcStr>,
    pool_kind: PoolKind,
    pool_id: ArcStr,
    #[serde(flatten, with = "WallReward")]
    reward: Arc<DisplayReward>,
}

#[derive(Serialize)]
#[serde(remote = "DisplayReward")]
struct WallReward {
    item_id: ArcStr,
    item_name: ArcStr,
    item_asset_refs: AssetRefs,
    rarity: Option<u8>,
    count: Option<i64>,
}

#[derive(Serialize)]
#[serde(remote = "RecordList")]
struct PageFields {
    total: u64,
    #[serde(serialize_with = "rows")]
    rows: Vec<RecordRow>,
}

#[derive(Serialize)]
#[serde(remote = "RecordRow", tag = "kind", rename_all = "snake_case")]
enum PageRow {
    Record {
        #[serde(with = "Record")]
        record: SharedRecord,
    },
    NoDetail(Box<NoDetailRow>),
    CurrentPity(CurrentPityRow),
}

#[derive(Serialize)]
#[serde(remote = "DisplayRecord")]
struct Record {
    record_id: ArcStr,
    source_order: u64,
    record_type: ArcStr,
    time: Option<ArcStr>,
    pool_kind: PoolKind,
    pool_id: ArcStr,
    banner_source: Arc<ResolvedBannerSource>,
    banner_occurrence: Arc<ResolvedBannerOccurrence>,
    #[serde(flatten, with = "Reward")]
    reward: Arc<DisplayReward>,
    origin: RecordOrigin,
    original: Option<Box<OriginalRecord>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    matched_manual_id: Option<ArcStr>,
    pulls_set_by_user: bool,
    #[serde(with = "Derived")]
    derived: RecordDerived,
}

#[derive(Serialize)]
#[serde(remote = "DisplayReward")]
struct Reward {
    item_id: ArcStr,
    item_name: ArcStr,
    item_asset_refs: AssetRefs,
    item_kind: ItemKind,
    rarity: Option<u8>,
    count: Option<i64>,
    roll_points: Option<i64>,
    roll_label: Option<ArcStr>,
    fork_result_mark: Option<ForkResultMark>,
    secondary_item_name: Option<ArcStr>,
    secondary_count: Option<i64>,
}

#[derive(Serialize)]
#[serde(remote = "RecordDerived")]
struct Derived {
    counts_as_pull: bool,
    pull_no_in_pool_kind: Option<u64>,
    pull_no_in_banner_source: Option<u64>,
    pull_no_in_banner_occurrence: Option<u64>,
    pity_5_after: u64,
    ten_pull_progress_before: Option<u8>,
    hit_rarity: Option<u8>,
    rate_up_result: RateUpResult,
    pity_badge: Option<PityBadge>,
    pity_5_state: PityState,
}
