use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::TableImportContext;
use crate::rules::pool_kind_from_str;
use crate::timeline::{NON_PULL_ROLLS, POOL_KINDS, hit_rarity_for_pity};
use crate::user::{normalize_full_item_name, normalize_item_name};
use crate::{MapData, PoolKind};

const MAX_SUGGESTIONS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Field {
    Time,
    Kind,
    Banner,
    Item,
    Pulls,
    Roll,
    Count,
    Lottery,
    PullNo,
    Rarity,
    Origin,
}

const HEADERS: &[(Field, &[&str], Option<&str>)] = &[
    (
        Field::Time,
        &["獲得時間", "時間", "日期", "时间", "time", "date"],
        Some("time"),
    ),
    (Field::Kind, &["卡池類型", "pool_group"], Some("pool_group")),
    (
        Field::Banner,
        &["卡池", "卡池名稱", "卡池名称", "pool_name", "banner_name"],
        Some("pool_name"),
    ),
    (
        Field::Item,
        &[
            "道具名稱",
            "道具",
            "名稱",
            "名称",
            "角色",
            "item_name",
            "item",
            "name",
        ],
        Some("item_name"),
    ),
    (
        Field::Pulls,
        &["抽數", "抽数", "花了幾抽", "花了几抽", "pulls", "pity"],
        None,
    ),
    (
        Field::Roll,
        &["投擲點數", "點數", "点数", "roll_points", "rolls"],
        Some("roll_label"),
    ),
    (Field::Count, &["數量", "count"], Some("count")),
    (Field::Lottery, &["lottery_id"], None),
    (Field::PullNo, &["pull_no"], None),
    (Field::Rarity, &["稀有度", "星級", "星级", "rarity"], None),
    (Field::Origin, &["來源", "来源", "origin"], Some("origin")),
];

const KIND_ALIASES: &[(&str, PoolKind)] = &[
    ("限定池", PoolKind::MonopolyLimited),
    ("常駐池", PoolKind::MonopolyStandard),
    ("常驻池", PoolKind::MonopolyStandard),
    ("武器池", PoolKind::ForkLottery),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gift {
    Points,
    Sleep,
}

impl Gift {
    fn roll(self) -> (&'static str, i64) {
        NON_PULL_ROLLS[match self {
            Self::Points => 0,
            Self::Sleep => 1,
        }]
    }

    pub(super) fn roll_points(self) -> i64 {
        self.roll().1
    }
}

pub(super) fn source_key(source_id: &str) -> String {
    let lower = source_id.trim().to_ascii_lowercase();
    match lower.strip_prefix("fork") {
        Some(rest) => rest.to_string(),
        None => lower,
    }
}

pub(super) fn pool_kind_from_lottery(lottery_id: &str) -> Option<PoolKind> {
    let lower = lottery_id.trim().to_ascii_lowercase();
    if lower.starts_with("forklottery_") {
        Some(PoolKind::ForkLottery)
    } else if lower == "lottery_permanent" {
        Some(PoolKind::MonopolyStandard)
    } else if lower.starts_with("lottery_") {
        Some(PoolKind::MonopolyLimited)
    } else {
        None
    }
}

#[derive(Debug, Default)]
pub(super) struct Banner {
    pub kinds: BTreeSet<PoolKind>,
    pub sources: BTreeSet<String>,
}

pub(super) struct Lexicon<'a> {
    map: &'a MapData,
    names: HashMap<String, BTreeSet<&'a str>>,
    full_names: HashMap<String, BTreeSet<&'a str>>,
    headers: HashMap<String, Field>,
    kinds: HashMap<String, PoolKind>,
    banners: HashMap<String, Banner>,
    rate_up: HashMap<String, BTreeSet<&'a str>>,
    limited_up: BTreeSet<&'a str>,
    gifts: HashMap<String, Gift>,
}

impl<'a> Lexicon<'a> {
    pub(super) fn new(ctx: &'a TableImportContext) -> Self {
        let map = &ctx.maps[0];
        let mut lexicon = Self {
            map,
            names: HashMap::new(),
            full_names: HashMap::new(),
            headers: HashMap::new(),
            kinds: KIND_ALIASES
                .iter()
                .map(|(label, kind)| (normalize_item_name(label), *kind))
                .collect(),
            banners: HashMap::new(),
            rate_up: HashMap::new(),
            limited_up: BTreeSet::new(),
            gifts: HashMap::new(),
        };
        for item_id in map.items.keys() {
            for name in ctx.maps.iter().filter_map(|other| other.items.get(item_id)) {
                for key in name_keys(&name.name) {
                    lexicon.names.entry(key).or_default().insert(item_id);
                }
                lexicon
                    .full_names
                    .entry(normalize_full_item_name(&name.name))
                    .or_default()
                    .insert(item_id);
            }
        }
        for (field, aliases, csv_key) in HEADERS {
            let localized = csv_key.iter().flat_map(|key| {
                ctx.maps
                    .iter()
                    .filter_map(|other| other.csv_headers.get(*key))
            });
            for header in aliases.iter().copied().chain(localized.map(String::as_str)) {
                lexicon
                    .headers
                    .entry(header.trim().to_lowercase())
                    .or_insert(*field);
            }
        }
        for (source_id, source) in &map.banner_sources {
            let key = source_key(source_id);
            let up = lexicon.rate_up.entry(key.clone()).or_default();
            up.extend(source.rate_up_5.iter().map(String::as_str));
            if source.pool_kind == "monopoly_limited" {
                lexicon
                    .limited_up
                    .extend(source.rate_up_5.iter().map(String::as_str));
            }
            for item_id in &source.rate_up_5 {
                for other in &ctx.maps {
                    for name in other
                        .items
                        .get(item_id)
                        .into_iter()
                        .flat_map(|item| name_keys(&item.name))
                    {
                        lexicon
                            .banners
                            .entry(name)
                            .or_default()
                            .sources
                            .insert(key.clone());
                    }
                }
            }
        }
        for other in &ctx.maps {
            for kind in POOL_KINDS {
                lexicon
                    .kinds
                    .entry(normalize_item_name(&other.pool_kind_label(kind)))
                    .or_insert(kind);
            }
            for (source_id, source) in &other.banner_sources {
                let titles = std::iter::once(&source.title).chain(source.short_title.as_ref());
                for title in titles {
                    let banner = lexicon
                        .banners
                        .entry(normalize_item_name(title))
                        .or_default();
                    banner.kinds.extend(pool_kind_from_str(&source.pool_kind));
                    banner.sources.insert(source_key(source_id));
                }
            }
            for gift in [Gift::Points, Gift::Sleep] {
                if let Some(text) = other.labels.get(gift.roll().0) {
                    lexicon.gifts.insert(normalize_item_name(text), gift);
                }
            }
        }
        lexicon
    }

    pub(super) fn rarity(&self, item_id: &str) -> Option<u8> {
        self.map.items.get(item_id).map(|item| item.rarity)
    }

    pub(super) fn field(&self, header: &str) -> Option<Field> {
        self.headers.get(&header.trim().to_lowercase()).copied()
    }

    pub(super) fn pool_kind(&self, text: &str) -> Option<PoolKind> {
        self.kinds.get(&normalize_item_name(text)).copied()
    }

    pub(super) fn banner(&self, text: &str) -> Option<&Banner> {
        self.banners.get(&normalize_item_name(text))
    }

    pub(super) fn gift(&self, text: &str) -> Option<Gift> {
        self.gifts.get(&normalize_item_name(text)).copied()
    }

    pub(super) fn is_rate_up(&self, source_id: &str, item_id: &str) -> bool {
        self.rate_up
            .get(&source_key(source_id))
            .is_some_and(|items| items.contains(item_id))
    }

    pub(super) fn is_five(&self, pool: PoolKind, item_id: &str) -> bool {
        hit_rarity_for_pity(self.map, item_id, pool) == Some(5)
    }

    pub(super) fn default_pool(&self, item_id: &str) -> PoolKind {
        if self.is_five(PoolKind::ForkLottery, item_id) {
            PoolKind::ForkLottery
        } else if self.is_five(PoolKind::MonopolyStandard, item_id)
            && !self.limited_up.contains(item_id)
        {
            PoolKind::MonopolyStandard
        } else {
            PoolKind::MonopolyLimited
        }
    }

    pub(super) fn resolve(&self, raw: &str, rarity: Option<u8>) -> Result<String, Vec<String>> {
        let key = normalize_item_name(raw);
        if let Some(ids) = self.names.get(&key) {
            let prefixed = self.full_names.get(&normalize_full_item_name(raw));
            let narrowed = ids
                .iter()
                .filter(|id| prefixed.is_none_or(|full| full.contains(**id)))
                .filter(|id| rarity.is_none_or(|value| self.rarity(id) == Some(value)))
                .collect::<Vec<_>>();
            let ids = if narrowed.is_empty() {
                ids.iter().collect()
            } else {
                narrowed
            };
            return match ids.as_slice() {
                [id] => Ok((**id).to_string()),
                _ => Err(ids.iter().map(|id| (**id).to_string()).collect()),
            };
        }
        Err(self.near(&key))
    }

    fn near(&self, key: &str) -> Vec<String> {
        let length = key.chars().count();
        let max = match length {
            0 | 1 => return Vec::new(),
            2..=4 => 1,
            _ => 2,
        };
        let mut best = BTreeMap::<&str, usize>::new();
        for (name, ids) in &self.names {
            if name.chars().count().abs_diff(length) > max {
                continue;
            }
            let distance = strsim::levenshtein(key, name);
            if distance > max {
                continue;
            }
            for id in ids {
                let slot = best.entry(id).or_insert(distance);
                *slot = (*slot).min(distance);
            }
        }
        let Some(min) = best.values().min().copied() else {
            return Vec::new();
        };
        best.into_iter()
            .filter(|(_, distance)| *distance == min)
            .take(MAX_SUGGESTIONS)
            .map(|(id, _)| id.to_string())
            .collect()
    }
}

fn name_keys(name: &str) -> BTreeSet<String> {
    let short = name.split_once('·').map_or(name, |(_, rest)| rest).trim();
    [normalize_item_name(name), normalize_item_name(short)]
        .into_iter()
        .filter(|key| !key.is_empty())
        .collect()
}
