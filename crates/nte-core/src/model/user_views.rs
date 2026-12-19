#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserCatalog {
    pub today: String,
    pub opened: String,
    pub pools: Vec<UserCatalogPool>,
    pub occurrences: Vec<UserCatalogOccurrence>,
    pub items: Vec<UserCatalogItem>,
    pub user: UserData,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserCatalogPool {
    pub pool_kind: PoolKind,
    pub hard_pity: u64,
    pub game_from: Option<String>,
    pub ten_pull_size: u64,
    pub accepts_roll_points: bool,
    pub five_star_items: Vec<String>,
    pub standard_five: Vec<String>,
    pub four_star_items: Vec<String>,
    pub three_star_items: Vec<String>,
    pub other_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserCatalogOccurrence {
    pub occurrence_id: String,
    pub pool_kind: PoolKind,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub rate_up_5: Vec<String>,
    pub asset_refs: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserCatalogItem {
    pub item_id: String,
    pub name: String,
    pub search: Vec<String>,
    pub rarity: Option<u8>,
    pub item_kind: ItemKind,
    pub asset_refs: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UserProblemField {
    Item,
    Time,
    Pulls,
    RollPoints,
    Five,
    Four,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UserProblemCode {
    Required,
    Format,
    Range,
    Occurrence,
    NeedsTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum UserProblemBound {
    Number(u64),
    Text(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserProblem {
    pub field: UserProblemField,
    pub code: UserProblemCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<UserProblemBound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<UserProblemBound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurrences: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct PityView {
    pub value: u64,
    pub state: PityState,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PreviewRole {
    Focus,
    Same,
    Five,
    Last,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreviewTimelineRow {
    pub row: RecordRow,
    pub role: PreviewRole,
    pub before: Option<PityView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreviewEffect {
    pub record_id: String,
    pub item_id: String,
    pub item_name: String,
    pub before: PityView,
    pub after: PityView,
    pub from_game: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreviewNumber {
    pub before: u64,
    pub after: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserPreview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_occurrence_id: Option<String>,
    pub problems: Vec<UserProblem>,
    pub ready: bool,
    pub pool_kind: PoolKind,
    pub timeline: Vec<PreviewTimelineRow>,
    pub effects: Vec<PreviewEffect>,
    pub current_pity: PreviewNumber,
    pub total_pulls: PreviewNumber,
    pub warn: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserApplyResult {
    pub undo: UserChange,
    pub focus: Option<String>,
}
