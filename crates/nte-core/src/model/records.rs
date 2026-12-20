use arcstr::ArcStr;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PityBadge {
    #[serde(rename = "fork_up_guarantee")]
    ForkUpGuarantee,
    #[serde(rename = "fork_5star_guarantee", alias = "fork_five_star_guarantee")]
    ForkFiveStarGuarantee,
    #[serde(rename = "fork_4star_guarantee", alias = "fork_four_star_guarantee")]
    ForkFourStarGuarantee,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ForkResultMark {
    Win,
    Guaranteed,
    Lose,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordDerived {
    pub record_id: ArcStr,
    pub banner_source_id: Option<ArcStr>,
    pub banner_occurrence_id: Option<ArcStr>,
    pub banner_occurrence_version: Option<ArcStr>,
    pub counts_as_pull: bool,
    pub global_pull_no: Option<u64>,
    pub pull_no_in_pool_kind: Option<u64>,
    pub pull_no_in_banner_source: Option<u64>,
    pub pull_no_in_banner_occurrence: Option<u64>,
    pub pity_5_before: u64,
    pub pity_5_after: u64,
    pub ten_pull_progress_before: Option<u8>,
    pub ten_pull_progress_after: Option<u8>,
    pub hit_rarity: Option<u8>,
    pub rate_up_result: RateUpResult,
    pub pity_badge: Option<PityBadge>,
    pub guarantee_5_before: Option<bool>,
    pub guarantee_5_after: Option<bool>,
    pub fork_up_pity_before: Option<u64>,
    pub fork_up_pity_after: Option<u64>,
    pub fork_forced_up: Option<bool>,
    pub pity_5_state: PityState,
    pub rule: Arc<GachaRuleView>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RecordOrigin {
    Game,
    Manual,
    Edited,
    Hidden,
}

#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum PityState {
    #[default]
    Exact,
    AtLeast,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OriginalRecord {
    pub item_id: String,
    pub item_name: String,
    pub time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DisplayReward {
    pub item_id: ArcStr,
    pub item_name: ArcStr,
    pub item_asset_refs: AssetRefs,
    pub item_kind: ItemKind,
    pub rarity: Option<u8>,
    pub count: Option<i64>,
    pub roll_points: Option<i64>,
    pub roll_label_id: Option<ArcStr>,
    pub roll_label: Option<ArcStr>,
    pub roll_bucket: RollBucket,
    pub fork_result_mark: Option<ForkResultMark>,
    pub secondary_item_id: Option<ArcStr>,
    pub secondary_item_name: Option<ArcStr>,
    pub secondary_item_asset_refs: AssetRefs,
    pub secondary_count: Option<i64>,
}

pub type SharedRecord = Arc<DisplayRecord>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DisplayRecord {
    pub record_id: ArcStr,
    pub source_order: u64,
    pub record_type: ArcStr,
    pub time: Option<ArcStr>,
    pub pool_kind: PoolKind,
    pub pool_id: ArcStr,
    pub lottery_id: Option<ArcStr>,
    pub pool_label: ArcStr,
    pub banner_source: Arc<ResolvedBannerSource>,
    pub banner_occurrence: Arc<ResolvedBannerOccurrence>,
    #[serde(flatten)]
    pub reward: Arc<DisplayReward>,
    pub origin: RecordOrigin,
    pub original: Option<Box<OriginalRecord>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_manual_id: Option<ArcStr>,
    pub pulls_set_by_user: bool,
    pub detail: bool,
    pub derived: RecordDerived,
}

impl DisplayRecord {
    pub(crate) fn represents(&self, id: &str) -> bool {
        self.record_id == id || self.matched_manual_id.as_deref() == Some(id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct RecordFilter {
    pub pool_kind: Option<PoolKind>,
    #[serde(default)]
    pub banner_occurrence_ids: Vec<String>,
    #[serde(default)]
    pub rarities: Vec<u8>,
    #[serde(default)]
    pub focused_rarities: Vec<u8>,
    #[serde(default)]
    pub rate_up_results: Vec<RateUpResult>,
    #[serde(default)]
    pub roll_buckets: Vec<RollBucket>,
    #[serde(default)]
    pub item_kinds: Vec<ItemKind>,
    #[serde(default)]
    pub fork_result_marks: Vec<ForkResultMark>,
    #[serde(default)]
    pub fork_pity_badges: Vec<PityBadge>,
    #[serde(default)]
    pub origins: Vec<RecordOrigin>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub search: Option<String>,
    pub sort_direction: Option<SortDirection>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordList {
    pub total: u64,
    pub rows: Vec<RecordRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordRow {
    Record { record: SharedRecord },
    NoDetail(Box<NoDetailRow>),
    CurrentPity(CurrentPityRow),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoDetailRow {
    pub id: String,
    pub pool_kind: PoolKind,
    pub pulls: u64,
    pub pull_no_from: u64,
    pub pull_no_to: u64,
    pub banner_occurrence: Arc<ResolvedBannerOccurrence>,
    pub banner_source: Arc<ResolvedBannerSource>,
    pub time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CurrentPityRow {
    pub id: String,
    pub pool_kind: PoolKind,
    pub five: u64,
    pub hard_pity: u64,
    pub ten_pull_size: u64,
    pub four: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordFilterOptions {
    pub banner_occurrences: Vec<RecordBannerOption>,
    pub roll_buckets: Vec<RecordRollBucketOption>,
    pub item_kinds: Vec<RecordItemKindOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordBannerOption {
    pub occurrence_id: String,
    pub source_id: String,
    pub resolution_source: BannerOccurrenceResolution,
    pub pool_kind: PoolKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution_issue: Option<BannerResolutionIssue>,
    pub title: String,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordRollBucketOption {
    pub bucket: RollBucket,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecordItemKindOption {
    pub item_kind: ItemKind,
    pub label: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapLocaleList {
    pub locales: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetsPackManifest {
    pub schema: String,
    pub schema_version: u32,
    pub app_version: String,
    pub source_repo: String,
    pub source_commit: String,
    pub format: String,
    pub quality: u8,
    pub file_count: u64,
    pub assets: Vec<AssetsPackAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetsPackAsset {
    pub asset_ref: String,
    pub kind: String,
    pub source_path: String,
    pub pack_path: String,
    pub width: u32,
    pub height: u32,
}

pub const ASSETS_PACK_SCHEMA: &str = "nte-gacha-exporter-assets-pack";
pub const ASSETS_PACK_SCHEMA_VERSION: u32 = 2;

pub fn validate_assets_pack_manifest(manifest: &AssetsPackManifest) -> Result<(), GuiError> {
    if manifest.schema != ASSETS_PACK_SCHEMA
        || manifest.schema_version != ASSETS_PACK_SCHEMA_VERSION
    {
        return Err(GuiError::InvalidAssetsPack(format!(
            "assets pack manifest schema must be {ASSETS_PACK_SCHEMA} v{ASSETS_PACK_SCHEMA_VERSION}"
        )));
    }
    if manifest.format != "webp" {
        return Err(GuiError::InvalidAssetsPack(
            "assets pack format must be webp".to_string(),
        ));
    }
    if manifest.file_count != manifest.assets.len() as u64 {
        return Err(GuiError::InvalidAssetsPack(
            "assets pack file_count mismatch".to_string(),
        ));
    }
    for asset in &manifest.assets {
        if asset.asset_ref.trim().is_empty()
            || asset.kind.trim().is_empty()
            || asset.source_path.trim().is_empty()
            || asset.pack_path.trim().is_empty()
        {
            return Err(GuiError::InvalidAssetsPack(
                "assets pack asset fields must be non-empty".to_string(),
            ));
        }
        if !asset.pack_path.starts_with("assets/")
            || !asset.pack_path.ends_with(".webp")
            || asset.pack_path.contains('\\')
            || asset.pack_path.contains("..")
        {
            return Err(GuiError::InvalidAssetsPack(format!(
                "assets pack contains invalid asset path: {}",
                asset.pack_path
            )));
        }
    }
    Ok(())
}
