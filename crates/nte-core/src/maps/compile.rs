use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::NaiveDateTime;
use serde::Deserialize;

use super::{
    MapBannerOccurrence, MapBannerSource, MapData, MapGachaRule, MapItem, MapPool, Translations,
};

const MAP_CORE_SCHEMA: &str = "nte-map-core";
const MAP_CORE_SCHEMA_VERSION: u64 = 1;
const MAP_LOCALE_SCHEMA: &str = "nte-map-locale";
const MAP_LOCALE_SCHEMA_VERSION: u64 = 1;
const BANNER_OCCURRENCES_SCHEMA: &str = "nte-banner-occurrences";
const BANNER_OCCURRENCES_SCHEMA_VERSION: u64 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapCoreDocument {
    schema: String,
    schema_version: u64,
    items: BTreeMap<String, MapItem>,
    #[serde(default)]
    item_aliases: BTreeMap<String, String>,
    pools: BTreeMap<String, MapPool>,
    banner_sources: BTreeMap<String, MapBannerSource>,
    #[serde(default)]
    gacha_rules: BTreeMap<String, MapGachaRule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapLocaleDocument {
    schema: String,
    schema_version: u64,
    locale: String,
    #[serde(default)]
    csv_headers: BTreeMap<String, String>,
    #[serde(default)]
    labels: BTreeMap<String, String>,
    items: BTreeMap<String, MapItemLocale>,
    pools: BTreeMap<String, MapPoolLocale>,
    banner_sources: BTreeMap<String, MapBannerSourceLocale>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapItemLocale {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapPoolLocale {
    name: String,
    group_label: Option<String>,
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapBannerSourceLocale {
    title: String,
    short_title: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BannerOccurrenceDocument {
    schema: String,
    schema_version: u64,
    occurrences: Vec<MapBannerOccurrence>,
}

pub(super) fn compile(root: &Path) -> Result<(MapData, BTreeMap<String, Translations>), String> {
    let read =
        |file: &Path| fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
    let core: MapCoreDocument = parse_document("core.json", &read(&root.join("core.json"))?)?;
    validate_core(&core)?;
    let catalog = parse_document(
        "banner-occurrences.json",
        &read(&root.join("banner-occurrences.json"))?,
    )?;
    validate_catalog(&catalog, &core)?;
    let mut locales = BTreeMap::new();
    for file in fs::read_dir(root.join("locales")).map_err(|e| e.to_string())? {
        let path = file.map_err(|e| e.to_string())?.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let locale = path.file_stem().unwrap().to_str().unwrap();
        let overlay = parse_document(locale, &read(&path)?)?;
        locales.insert(locale.to_owned(), translations(locale, &core, overlay)?);
    }
    let map = MapData {
        csv_headers: BTreeMap::new(),
        labels: BTreeMap::new(),
        items: core.items,
        item_aliases: core.item_aliases,
        pools: core.pools,
        banner_occurrences: with_fork_occurrences(&catalog.occurrences, &core.banner_sources),
        banner_sources: core.banner_sources,
        gacha_rules: core.gacha_rules,
    };
    Ok((map, locales))
}

fn parse_document<T: serde::de::DeserializeOwned>(source: &str, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| format!("{source}: {error}"))
}

fn validate_core(core: &MapCoreDocument) -> Result<(), String> {
    validate_schema(
        "core.json",
        &core.schema,
        core.schema_version,
        MAP_CORE_SCHEMA,
        MAP_CORE_SCHEMA_VERSION,
    )?;
    let mut folded = BTreeMap::new();
    for item_id in core.items.keys() {
        let key = item_id.to_ascii_lowercase();
        if let Some(existing) = folded.insert(key, item_id) {
            return Err(format!(
                "core.json: case-insensitive duplicate item_id: {existing} and {item_id}"
            ));
        }
    }
    for (source_id, source) in &core.banner_sources {
        if source.source_id != *source_id {
            return Err(format!(
                "core.json: banner source key/id mismatch: {source_id}"
            ));
        }
        if !core.pools.contains_key(&source.pool_id) {
            return Err(format!(
                "core.json: banner source targets unknown pool: {source_id} -> {}",
                source.pool_id
            ));
        }
        if !core.gacha_rules.contains_key(&source.rule_id) {
            return Err(format!(
                "core.json: banner source targets unknown rule: {source_id} -> {}",
                source.rule_id
            ));
        }
    }
    for (rule_id, rule) in &core.gacha_rules {
        if rule.rule_id != *rule_id {
            return Err(format!("core.json: rule key/id mismatch: {rule_id}"));
        }
    }
    Ok(())
}

fn validate_catalog(
    catalog: &BannerOccurrenceDocument,
    core: &MapCoreDocument,
) -> Result<(), String> {
    validate_schema(
        "banner-occurrences.json",
        &catalog.schema,
        catalog.schema_version,
        BANNER_OCCURRENCES_SCHEMA,
        BANNER_OCCURRENCES_SCHEMA_VERSION,
    )?;
    let mut ids = BTreeSet::new();
    let mut by_source: BTreeMap<&str, Vec<(&str, NaiveDateTime, NaiveDateTime)>> = BTreeMap::new();
    for occurrence in &catalog.occurrences {
        if occurrence.occurrence_id.trim().is_empty() || occurrence.source_id.trim().is_empty() {
            return Err("banner-occurrences.json: occurrence IDs must be non-empty".to_string());
        }
        if !ids.insert(occurrence.occurrence_id.as_str()) {
            return Err(format!(
                "banner-occurrences.json: duplicate occurrence_id: {}",
                occurrence.occurrence_id
            ));
        }
        if !core.banner_sources.contains_key(&occurrence.source_id) {
            return Err(format!(
                "banner-occurrences.json: unknown source_id: {}",
                occurrence.source_id
            ));
        }
        if occurrence.source_id == "Lottery_Permanent" {
            if occurrence.active_from.is_some() || occurrence.active_until.is_some() {
                return Err(
                    "banner-occurrences.json: permanent occurrence must be unbounded".to_string(),
                );
            }
            continue;
        }
        let start =
            parse_catalog_time(occurrence.active_from.as_deref(), &occurrence.occurrence_id)?;
        let end = parse_catalog_time(
            occurrence.active_until.as_deref(),
            &occurrence.occurrence_id,
        )?;
        if start >= end {
            return Err(format!(
                "banner-occurrences.json: active_from must be before active_until: {}",
                occurrence.occurrence_id
            ));
        }
        by_source.entry(&occurrence.source_id).or_default().push((
            &occurrence.occurrence_id,
            start,
            end,
        ));
    }
    for (source_id, windows) in &mut by_source {
        windows.sort_by_key(|(_, start, _)| *start);
        for pair in windows.windows(2) {
            if pair[0].2 > pair[1].1 {
                return Err(format!(
                    "banner-occurrences.json: overlapping windows for {source_id}: {} and {}",
                    pair[0].0, pair[1].0
                ));
            }
        }
    }
    Ok(())
}

fn translations(
    locale: &str,
    core: &MapCoreDocument,
    overlay: MapLocaleDocument,
) -> Result<Translations, String> {
    validate_schema(
        locale,
        &overlay.schema,
        overlay.schema_version,
        MAP_LOCALE_SCHEMA,
        MAP_LOCALE_SCHEMA_VERSION,
    )?;
    if overlay.locale != locale {
        return Err(format!("{locale}: locale field is {}", overlay.locale));
    }
    validate_same_keys(locale, "items", &core.items, &overlay.items)?;
    validate_same_keys(locale, "pools", &core.pools, &overlay.pools)?;
    validate_same_keys(
        locale,
        "banner_sources",
        &core.banner_sources,
        &overlay.banner_sources,
    )?;

    for (id, item) in &overlay.items {
        if item.name.trim().is_empty() {
            return Err(format!("{locale}: empty item name: {id}"));
        }
    }
    for (id, pool) in &overlay.pools {
        if pool.name.trim().is_empty() {
            return Err(format!("{locale}: empty pool name: {id}"));
        }
    }
    for (id, source) in &overlay.banner_sources {
        if source.title.trim().is_empty() {
            return Err(format!("{locale}: empty banner title: {id}"));
        }
    }
    // The keys match the core. BTreeMap order lets us store just the translated values.
    Ok(Translations {
        csv_headers: overlay.csv_headers,
        labels: overlay.labels,
        items: overlay.items.into_values().map(|item| item.name).collect(),
        pools: overlay
            .pools
            .into_values()
            .map(|pool| (pool.name, pool.group_label, pool.title))
            .collect(),
        sources: overlay
            .banner_sources
            .into_values()
            .map(|source| (source.title, source.short_title))
            .collect(),
    })
}

/// A fork banner without its own periods runs in those of the limited banner of the same name.
fn with_fork_occurrences(
    occurrences: &[MapBannerOccurrence],
    sources: &BTreeMap<String, MapBannerSource>,
) -> Vec<MapBannerOccurrence> {
    let forks = occurrences
        .iter()
        .filter_map(|occurrence| {
            let fork_id = format!(
                "ForkLottery_{}",
                occurrence.source_id.strip_prefix("Lottery_")?
            );
            let source_id = sources
                .keys()
                .find(|id| id.eq_ignore_ascii_case(&fork_id))?;
            if occurrences.iter().any(|own| own.source_id == *source_id) {
                return None;
            }
            let (_, suffix) = occurrence.occurrence_id.split_once('@')?;
            Some(MapBannerOccurrence {
                occurrence_id: format!("{source_id}@{suffix}"),
                source_id: source_id.clone(),
                ..occurrence.clone()
            })
        })
        .collect::<Vec<_>>();
    occurrences.iter().cloned().chain(forks).collect()
}

fn validate_schema(
    source: &str,
    actual_schema: &str,
    actual_version: u64,
    expected_schema: &str,
    expected_version: u64,
) -> Result<(), String> {
    if actual_schema != expected_schema || actual_version != expected_version {
        return Err(format!(
            "{source}: expected {expected_schema} schema_version {expected_version}"
        ));
    }
    Ok(())
}

fn validate_same_keys<A, B>(
    locale: &str,
    section: &str,
    core: &BTreeMap<String, A>,
    localized: &BTreeMap<String, B>,
) -> Result<(), String> {
    if core.keys().eq(localized.keys()) {
        Ok(())
    } else {
        Err(format!(
            "{locale}: locale keys must exactly match core: {section}"
        ))
    }
}

fn parse_catalog_time(value: Option<&str>, occurrence_id: &str) -> Result<NaiveDateTime, String> {
    let value = value.ok_or_else(|| {
        format!("banner-occurrences.json: bounded occurrence missing time: {occurrence_id}")
    })?;
    NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S").map_err(|error| {
        format!("banner-occurrences.json: invalid time for {occurrence_id}: {error}")
    })
}

#[cfg(test)]
mod loading_tests {
    use super::*;

    #[test]
    fn compiled_locales_match_each_source_by_id() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nte-assets/resources/maps");
        let (_, translations) = compile(&root).unwrap();
        assert_eq!(
            translations.keys().cloned().collect::<Vec<_>>(),
            crate::maps::available_locales()
        );
        for name in translations.keys() {
            let actual = crate::maps::bundled_map(name).unwrap();
            let text = fs::read_to_string(root.join(format!("locales/{name}.json"))).unwrap();
            let locale: MapLocaleDocument = parse_document(name, &text).unwrap();
            assert_eq!(actual.csv_headers, locale.csv_headers);
            assert_eq!(actual.labels, locale.labels);
            for (id, item) in locale.items {
                assert_eq!(actual.items[&id].name, item.name);
            }
            for (id, pool) in locale.pools {
                let loaded = &actual.pools[&id];
                assert_eq!(loaded.name, pool.name);
                assert_eq!(loaded.group_label, pool.group_label);
                assert_eq!(loaded.title, pool.title);
            }
            for (id, source) in locale.banner_sources {
                let loaded = &actual.banner_sources[&id];
                assert_eq!(loaded.title, source.title);
                assert_eq!(loaded.short_title, source.short_title);
            }
        }
    }

    fn core() -> MapCoreDocument {
        parse_document(
            "core.json",
            include_str!("../../../nte-assets/resources/maps/core.json"),
        )
        .expect("bundled core should parse")
    }

    fn occurrence(
        occurrence_id: &str,
        source_id: &str,
        active_from: &str,
        active_until: &str,
    ) -> MapBannerOccurrence {
        MapBannerOccurrence {
            occurrence_id: occurrence_id.to_string(),
            source_id: source_id.to_string(),
            active_from: Some(active_from.to_string()),
            active_until: Some(active_until.to_string()),
            version: None,
        }
    }

    fn catalog(occurrences: Vec<MapBannerOccurrence>) -> BannerOccurrenceDocument {
        BannerOccurrenceDocument {
            schema: BANNER_OCCURRENCES_SCHEMA.to_string(),
            schema_version: BANNER_OCCURRENCES_SCHEMA_VERSION,
            occurrences,
        }
    }

    #[test]
    fn catalog_rejects_duplicate_occurrence_id() {
        let entry = occurrence(
            "Lottery_Nanali@test",
            "Lottery_Nanali",
            "2027-01-01 00:00:00",
            "2027-02-01 00:00:00",
        );
        let error = validate_catalog(&catalog(vec![entry.clone(), entry]), &core())
            .expect_err("duplicate occurrence ID should fail");

        assert!(error.contains("duplicate occurrence_id"));
    }

    #[test]
    fn catalog_rejects_unknown_source_and_invalid_time() {
        let unknown = occurrence(
            "Lottery_Unknown@test",
            "Lottery_Unknown",
            "2027-01-01 00:00:00",
            "2027-02-01 00:00:00",
        );
        let error = validate_catalog(&catalog(vec![unknown]), &core())
            .expect_err("unknown source should fail");
        assert!(error.contains("unknown source_id"));

        let invalid = occurrence(
            "Lottery_Nanali@test",
            "Lottery_Nanali",
            "not-a-time",
            "2027-02-01 00:00:00",
        );
        let error = validate_catalog(&catalog(vec![invalid]), &core())
            .expect_err("invalid time should fail");
        assert!(error.contains("invalid time"));
    }

    #[test]
    fn catalog_rejects_same_source_overlap_but_allows_other_sources() {
        let first = occurrence(
            "Lottery_Nanali@test-a",
            "Lottery_Nanali",
            "2027-01-01 00:00:00",
            "2027-02-01 00:00:00",
        );
        let overlap = occurrence(
            "Lottery_Nanali@test-b",
            "Lottery_Nanali",
            "2027-01-15 00:00:00",
            "2027-02-15 00:00:00",
        );
        let error = validate_catalog(&catalog(vec![first.clone(), overlap]), &core())
            .expect_err("same source overlap should fail");
        assert!(error.contains("overlapping windows"));

        let other_source = occurrence(
            "Lottery_Xun@test",
            "Lottery_Xun",
            "2027-01-15 00:00:00",
            "2027-02-15 00:00:00",
        );
        validate_catalog(&catalog(vec![first, other_source]), &core())
            .expect("different sources may overlap");
    }

    #[test]
    fn catalog_rejects_wrong_schema_and_bounded_permanent_pool() {
        let mut wrong_schema = catalog(Vec::new());
        wrong_schema.schema_version += 1;
        let error = validate_catalog(&wrong_schema, &core())
            .expect_err("unknown schema version should fail");
        assert!(error.contains("expected nte-banner-occurrences schema_version 1"));

        let permanent = occurrence(
            "Lottery_Permanent@test",
            "Lottery_Permanent",
            "2027-01-01 00:00:00",
            "2027-02-01 00:00:00",
        );
        let error = validate_catalog(&catalog(vec![permanent]), &core())
            .expect_err("permanent pool must be unbounded");
        assert!(error.contains("permanent occurrence must be unbounded"));
    }
}
