use std::collections::BTreeSet;

use super::problems::{accepts_item, opened_date};
use crate::rules::{TEN_PULL_SIZE, accepts_roll_points};
use crate::timeline::{
    POOL_KINDS, game_from, hit_rarity_for_pity, pool_hard_pity, user_occurrences,
};
use crate::{
    GuiError, ItemKind, MapData, PoolKind, ProfileData, UserCatalog, UserCatalogItem,
    UserCatalogOccurrence, UserCatalogPool, bundled_map,
};

const SEARCH_LOCALES: [&str; 5] = ["zh-Hant", "zh-Hans", "zh-CN", "en", "ja"];
const IGNORED_NAME_CHARS: &str = "「」\"“”。，,.！!？?\u{feff}";

pub fn normalize_item_name(name: &str) -> String {
    let lower = name.to_lowercase();
    let rest = lower
        .char_indices()
        .take(11)
        .find(|(_, char)| matches!(char, '·' | '•'))
        .filter(|(index, _)| *index > 0)
        .map_or(lower.as_str(), |(index, char)| {
            &lower[index + char.len_utf8()..]
        });
    squash_name(rest)
}

pub(crate) fn normalize_full_item_name(name: &str) -> String {
    squash_name(&name.to_lowercase())
}

fn squash_name(text: &str) -> String {
    text.chars()
        .filter(|char| !char.is_whitespace() && !IGNORED_NAME_CHARS.contains(*char))
        .collect()
}

pub fn user_catalog(data: ProfileData<'_>, map: &MapData) -> Result<UserCatalog, GuiError> {
    let occurrences = user_occurrences(map);
    let starts = game_from(data)?;
    let opened = opened_date(&occurrences, data.today);
    let rate_up = map
        .banner_sources
        .values()
        .flat_map(|source| source.rate_up_5.iter().map(String::as_str))
        .collect::<BTreeSet<_>>();
    let search_maps = SEARCH_LOCALES
        .into_iter()
        .map(bundled_map)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(UserCatalog {
        today: data.today.to_string(),
        opened,
        pools: POOL_KINDS
            .into_iter()
            .map(|pool_kind| {
                catalog_pool(map, pool_kind, starts.get(&pool_kind).cloned(), &rate_up)
            })
            .collect(),
        occurrences: occurrences
            .iter()
            .filter(|occurrence| occurrence.pool_kind != PoolKind::MonopolyStandard)
            .filter_map(|occurrence| {
                let source = map.banner_sources.get(&occurrence.source_id)?;
                Some(UserCatalogOccurrence {
                    occurrence_id: occurrence.occurrence_id.clone(),
                    pool_kind: occurrence.pool_kind,
                    active_from: occurrence.active_from.clone(),
                    active_until: occurrence.active_until.clone(),
                    rate_up_5: source.rate_up_5.clone(),
                    asset_refs: source.asset_refs.clone(),
                })
            })
            .collect(),
        items: map
            .items
            .iter()
            .map(|(item_id, item)| UserCatalogItem {
                item_id: item_id.clone(),
                name: item.name.clone(),
                search: std::iter::once(map)
                    .chain(search_maps.iter().copied())
                    .filter_map(|locale| locale.items.get(item_id))
                    .map(|item| normalize_item_name(&item.name))
                    .filter(|name| !name.is_empty())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
                rarity: (1..=5).contains(&item.rarity).then_some(item.rarity),
                item_kind: map.item_kind(item_id),
                asset_refs: item.asset_refs.clone(),
            })
            .collect(),
        user: data.user.clone(),
    })
}

fn catalog_pool(
    map: &MapData,
    pool_kind: PoolKind,
    game_from: Option<String>,
    rate_up: &BTreeSet<&str>,
) -> UserCatalogPool {
    let mut pool = UserCatalogPool {
        pool_kind,
        hard_pity: pool_hard_pity(map, pool_kind),
        ten_pull_size: TEN_PULL_SIZE,
        accepts_roll_points: accepts_roll_points(pool_kind),
        game_from,
        five_star_items: Vec::new(),
        standard_five: Vec::new(),
        four_star_items: Vec::new(),
        three_star_items: Vec::new(),
        other_items: Vec::new(),
    };
    for (id, item) in &map.items {
        let kind = map.item_kind(id);
        if !accepts_item(pool_kind, kind) {
            continue;
        }
        if hit_rarity_for_pity(map, id, pool_kind) == Some(5) {
            pool.five_star_items.push(id.clone());
            if !rate_up.contains(id.as_str()) {
                pool.standard_five.push(id.clone());
            }
        } else if matches!(kind, ItemKind::Character | ItemKind::Fork) {
            match item.rarity {
                4 => pool.four_star_items.push(id.clone()),
                3 => pool.three_star_items.push(id.clone()),
                _ => {}
            }
        } else if kind != ItemKind::Unknown {
            pool.other_items.push(id.clone());
        }
    }
    pool
}
