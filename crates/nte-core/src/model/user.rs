#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct UserData {
    #[serde(default)]
    pub manual: Vec<ManualRecord>,
    #[serde(default)]
    pub edits: BTreeMap<String, RecordEdit>,
    #[serde(default)]
    pub hidden: BTreeSet<String>,
    #[serde(default)]
    pub five_pulls: BTreeMap<String, u64>,
    #[serde(default)]
    pub current_pity: BTreeMap<PoolKind, CurrentPity>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManualRecord {
    pub id: String,
    pub pool_kind: PoolKind,
    pub occurrence_id: Option<String>,
    pub item_id: String,
    pub time: Option<String>,
    pub pulls: Option<u64>,
    pub roll_points: Option<i64>,
    pub count: Option<i64>,
    #[serde(default)]
    pub detail: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManualRecordInput {
    pub id: Option<String>,
    pub pool_kind: PoolKind,
    pub occurrence_id: Option<String>,
    pub item_id: String,
    pub time: Option<String>,
    pub pulls: Option<u64>,
    pub roll_points: Option<i64>,
    pub count: Option<i64>,
    #[serde(default)]
    pub detail: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct RecordEdit {
    pub item_id: Option<String>,
    pub time: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct CurrentPity {
    pub five: u64,
    pub four: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UserChange {
    PutManual {
        record: ManualRecordInput,
    },
    DeleteManual {
        id: String,
    },
    EditGame {
        record_id: String,
        item_id: Option<String>,
        time: Option<String>,
        five_pulls: Option<u64>,
    },
    SetHidden {
        record_id: String,
        hidden: bool,
    },
    SetCurrentPity {
        pool_kind: PoolKind,
        value: Option<CurrentPity>,
    },
    Batch {
        changes: Vec<UserChange>,
    },
}
