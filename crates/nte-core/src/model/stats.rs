#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InternalRecord {
    pub record_id: String,
    pub source_order: u64,
    pub record_type: String,
    pub time: Option<String>,
    pub pool_id: String,
    #[serde(default)]
    pub lottery_id: Option<String>,
    pub item_id: String,
    pub count: Option<i64>,
    pub roll_points: Option<i64>,
    #[serde(default)]
    pub roll_label_id: Option<String>,
    pub secondary_item_id: Option<String>,
    pub secondary_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DashboardOverview {
    pub profile: Profile,
    pub last_run: Option<ImportReport>,
    pub total_records: u64,
    pub pool_kinds: Vec<PoolKindSummary>,
    pub banner_occurrences: Vec<BannerSummary>,
    pub time_stats: TimeStats,
    pub rarity_distribution: Vec<RarityBucket>,
    pub item_ranking: Vec<ItemRank>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProfileAnalysisView {
    pub overview: DashboardOverview,
    pub selected_detail: DashboardSelectionDetail,
    pub record_filter_options: RecordFilterOptions,
    pub record_page: RecordList,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BannerSummary {
    pub occurrence_id: String,
    pub source_id: String,
    pub resolution_source: BannerOccurrenceResolution,
    pub pool_id: String,
    pub pool_kind: PoolKind,
    pub banner_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution_issue: Option<BannerResolutionIssue>,
    pub title: String,
    pub version: Option<String>,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub asset_refs: BTreeMap<String, serde_json::Value>,
    pub total_pulls: u64,
    pub roll_points_total: i64,
    pub known_roll_point_records: u64,
    pub missing_roll_point_records: u64,
    pub five_star_count: u64,
    pub four_star_count: u64,
    pub current_5star_pity: u64,
    pub average_5star_pity: Option<f64>,
    pub rate_up_5_count: u64,
    pub off_rate_5_count: u64,
    pub not_applicable_rate_up_5_count: u64,
    pub unknown_rate_up_5_count: u64,
    pub fork_win_count: u64,
    pub fork_loss_count: u64,
    pub fork_forced_up_count: u64,
    pub fork_observed_25_75_win_rate: Option<f64>,
    pub rate_up_4_count: u64,
    pub off_rate_4_count: u64,
    pub not_applicable_rate_up_4_count: u64,
    pub unknown_rate_up_4_count: u64,
    pub average_roll_points_to_5star: Option<f64>,
    pub roll_point_cost_samples_5star: u64,
    pub latest_hit: Option<DisplayRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimeStats {
    pub monthly: Vec<TimeBucketSummary>,
    pub daily: Vec<TimeBucketSummary>,
    pub missing_time_records: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimeBucketSummary {
    pub bucket: String,
    pub total_pulls: u64,
    pub five_star_count: u64,
    pub four_star_count: u64,
    pub roll_points_total: i64,
    pub known_roll_point_records: u64,
    pub missing_roll_point_records: u64,
    pub average_5star_pity: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    Asc,
    #[default]
    Desc,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PoolKindSummary {
    pub pull_currency: u64,
    pub ten_pull_size: u64,
    pub pool_kind: PoolKind,
    pub label: String,
    pub total_pulls: u64,
    pub roll_points_total: i64,
    pub known_roll_point_records: u64,
    pub missing_roll_point_records: u64,
    pub hit_count: u64,
    pub five_star_item_count: u64,
    pub current_pity: u64,
    pub current_ten_pull_progress: Option<u8>,
    pub current_guarantee: bool,
    pub hard_pity: u64,
    pub average_5star_pity: Option<f64>,
    pub average_4star_pity: Option<f64>,
    pub min_5star_pity: Option<u64>,
    pub max_5star_pity: Option<u64>,
    pub early_hit_count: u64,
    pub up_count: u64,
    pub off_rate_count: u64,
    pub not_applicable_rate_up_count: u64,
    pub unknown_rate_up_count: u64,
    pub observed_up_rate: Option<f64>,
    pub fork_win_count: u64,
    pub fork_loss_count: u64,
    pub fork_forced_up_count: u64,
    pub fork_observed_25_75_win_rate: Option<f64>,
    pub latest_5star: Option<DisplayRecord>,
    pub latest_5star_any: Option<DisplayRecord>,
    pub four_star_count: u64,
    pub rate_up_4_count: u64,
    pub off_rate_4_count: u64,
    pub not_applicable_rate_up_4_count: u64,
    pub unknown_rate_up_4_count: u64,
    pub average_roll_points_to_5star: Option<f64>,
    pub roll_point_cost_samples_5star: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PoolKindDetail {
    pub summary: PoolKindSummary,
    pub five_star_history: Vec<FiveStarRecord>,
    pub five_star_wall_history: Vec<FiveStarRecord>,
    pub five_star_wall: FiveStarWall,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DashboardSelection {
    PoolKind { pool_kind: PoolKind },
    BannerOccurrence {
        pool_kind: PoolKind,
        occurrence_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DashboardSelectionDetail {
    pub summary: PoolKindSummary,
    pub five_star_history: Vec<FiveStarRecord>,
    pub five_star_wall_history: Vec<FiveStarRecord>,
    pub five_star_wall: FiveStarWall,
    pub rarity_distribution: Vec<RarityBucket>,
    pub hit_rarity_distribution: Vec<RarityBucket>,
    pub pull_rarity_distribution: Vec<PullRarityBucket>,
    pub item_ranking: Vec<ItemRank>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FiveStarWall {
    pub all: FiveStarWallMode,
    pub focused: FiveStarWallMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FiveStarWallMode {
    pub actual: Vec<FiveStarWallGroup>,
    pub cost: Option<Vec<FiveStarWallGroup>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FiveStarWallGroup {
    /// Indices into five_star_wall_history, newest first.
    pub hits: Vec<usize>,
    pub distance: u64,
    pub state: PityState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split: Option<BannerPullSplit>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BannerPullSplit {
    pub current: u64,
    pub other: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FiveStarRecord {
    pub record: DisplayRecord,
    pub pity_distance: u64,
    pub five_star_distance: u64,
    pub focused_distance: Option<u64>,
    pub focused_state: Option<PityState>,
    pub result: FiveStarResult,
    pub pity_state: PityState,
    pub guarantee_before: Option<bool>,
    pub guarantee_after: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FiveStarResult {
    Up,
    OffRate,
    NotApplicable,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RarityBucket {
    pub rarity: u8,
    pub count: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum PullRarityBucketKey {
    FiveUp,
    FiveNonUp,
    FiveCharacter,
    FiveItem,
    FourCharacter,
    FourHit,
    FourItem,
    Three,
    Unknown,
    NoDetail,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PullRarityBucket {
    pub key: PullRarityBucketKey,
    pub rarity: Option<u8>,
    pub count: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemRank {
    pub item_id: String,
    pub item_name: String,
    pub item_asset_refs: BTreeMap<String, serde_json::Value>,
    pub rarity: Option<u8>,
    pub reward_count: i64,
    pub count: u64,
}
