use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

pub type AssetRefs = Arc<BTreeMap<String, serde_json::Value>>;

// The serialized map holds shared fields. Translations fills the skipped fields in ID order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapData {
    #[serde(skip)]
    pub csv_headers: BTreeMap<String, String>,
    #[serde(skip)]
    pub labels: BTreeMap<String, String>,
    pub items: BTreeMap<String, MapItem>,
    pub item_aliases: BTreeMap<String, String>,
    pub pools: BTreeMap<String, MapPool>,
    pub banner_sources: BTreeMap<String, MapBannerSource>,
    pub banner_occurrences: Vec<MapBannerOccurrence>,
    pub gacha_rules: BTreeMap<String, MapGachaRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapItem {
    #[serde(skip)]
    pub name: String,
    pub rarity: u8,
    pub category: Option<String>,
    pub subtype: Option<String>,
    #[serde(default)]
    pub asset_refs: AssetRefs,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPool {
    #[serde(skip)]
    pub name: String,
    #[serde(skip)]
    pub group_label: Option<String>,
    #[serde(skip)]
    pub title: Option<String>,
    pub pickup_item_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapBannerSource {
    pub source_id: String,
    pub pool_id: String,
    pub pool_kind: String,
    pub banner_type: String,
    #[serde(skip)]
    pub title: String,
    #[serde(skip)]
    pub short_title: Option<String>,
    #[serde(default)]
    pub rate_up_5: Vec<String>,
    #[serde(default)]
    pub rate_up_4: Vec<String>,
    pub rule_id: String,
    #[serde(default)]
    pub asset_refs: AssetRefs,
    pub color: Option<String>,
    pub currency_id: Option<String>,
    pub currency_count: Option<u64>,
    pub roll_unit: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MapBannerOccurrence {
    pub occurrence_id: String,
    pub source_id: String,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapGachaRule {
    pub rule_id: String,
    pub pool_kind: String,
    pub hard_pity_5: Option<u64>,
    pub hard_up_pity_5: Option<u64>,
    pub pickup_win_rate_5: Option<u8>,
    pub has_guarantee_5: Option<bool>,
    pub guarantee_scope: Option<String>,
    pub carry_scope: Option<String>,
    #[serde(default)]
    pub rule_text_refs: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
pub struct Translations {
    pub csv_headers: BTreeMap<String, String>,
    pub labels: BTreeMap<String, String>,
    pub items: Vec<String>,
    pub pools: Vec<(String, Option<String>, Option<String>)>,
    pub sources: Vec<(String, Option<String>)>,
}
