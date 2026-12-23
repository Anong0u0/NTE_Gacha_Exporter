fn asset_refs_from_fields(row: &JsonObject, fields: &[(&str, &str)]) -> JsonObject {
    let mut refs = JsonObject::new();
    for (source_field, target_field) in fields {
        if let Some(asset_path) = asset_path(row.get(*source_field)) {
            refs.insert((*target_field).to_string(), Value::String(asset_path));
        }
    }
    refs
}

fn asset_ref_str<'a>(refs: &'a JsonObject, key: &str) -> Option<&'a str> {
    refs.get(key).and_then(Value::as_str)
}

fn same_asset_ref(refs: &JsonObject, left: &str, right: &str) -> bool {
    asset_ref_str(refs, left)
        .zip(asset_ref_str(refs, right))
        .is_some_and(|(left, right)| left == right)
}

/// Character business card: the card unlocked by an item awarded through the
/// character's bond (likeability) levels. Character -> LikeabilityID -> level
/// AwardID -> drop group -> drop sequence item -> tool data ItemID naming a
/// business card row -> IconSource. Characters whose awards name no card or more
/// than one card get none.
fn business_card_refs(assets_root: &Path) -> Result<BTreeMap<String, String>, GuiError> {
    let cards = rows_from_table(&assets_root.join(BUSINESS_CARD_TABLE))?;
    let roles = rows_from_table(&assets_root.join(LIKEABILITY_ROLE_TABLE))?;
    let characters = rows_from_table(&assets_root.join(CHARACTER_TABLE))?;
    let items = rows_from_table(&assets_root.join(INVENTORY_TABLE))?;
    let drop_groups = rows_from_table(&assets_root.join(DROP_GROUP_TABLE))?;
    let sequences = rows_from_table(&assets_root.join(DROP_SEQUENCE_TABLE))?;
    let card_icon = |item_id: &str| -> Vec<String> {
        items
            .get(item_id)
            .and_then(|item| item.get("ToolDatas"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|tool| tool.get("ItemID").and_then(value_to_text))
            .filter_map(|card_id| cards.get(&card_id))
            .filter_map(|card| asset_path(card.get("IconSource")))
            .collect()
    };
    let mut refs = BTreeMap::new();
    for (character_id, character) in &characters {
        let Some(role) = character
            .get("ElementData")
            .and_then(|element| element.get("LikeabilityID"))
            .and_then(value_to_text)
            .and_then(|likeability_id| roles.get(&likeability_id))
        else {
            continue;
        };
        let mut icons = BTreeSet::new();
        let award_ids = role
            .get("LevelInfo")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|level| level.get("AwardID").and_then(value_to_text));
        for award_id in award_ids {
            for (group_id, group) in &drop_groups {
                if !matches_numbered_row(group_id, &award_id) {
                    continue;
                }
                let Some(sequence_id) = group.get("SequenceId").and_then(value_to_text) else {
                    continue;
                };
                for (sequence_row_id, sequence) in &sequences {
                    if matches_numbered_row(sequence_row_id, &sequence_id) {
                        if let Some(item_id) = sequence.get("ItemID").and_then(value_to_text) {
                            icons.extend(card_icon(&item_id));
                        }
                    }
                }
            }
        }
        if icons.len() == 1 {
            refs.insert(character_id.clone(), icons.into_iter().next().expect("one icon"));
        }
    }
    Ok(refs)
}

fn is_vehicle_fashion(item_id: &str) -> bool {
    item_id.starts_with("Fashion_vehicle")
}

fn is_character_fashion(item_id: &str) -> bool {
    item_id.starts_with("Fashion_character")
}

fn is_glide_fashion(item_id: &str) -> bool {
    item_id.starts_with("Fashion_Glide") || item_id.starts_with("Fashion_glide")
}

fn is_glide_appearance(item_id: &str, row: &JsonObject) -> bool {
    is_glide_fashion(item_id)
        || row.get("AppearanceType").and_then(value_to_text).as_deref()
            == Some("EAppearanceType::Glide")
}

fn item_taxonomy_category<'a>(item_id: &str, row: &JsonObject, category: &'a str) -> &'a str {
    match category {
        "appearance" if is_glide_appearance(item_id, row) => "glider",
        "appearance" => "fashion",
        "inventory" => match item_type_key(row.get("ItemType")).as_deref() {
            Some("item_type_fashion") => "fashion",
            Some("item_type_glide") => "glider",
            Some("item_type_vehicle_skin") => "vehicle_module",
            _ => category,
        },
        _ => category,
    }
}

fn prune_item_asset_refs(
    refs: &mut JsonObject,
    item_id: &str,
    category: Option<&str>,
    business_card_refs: &BTreeMap<String, String>,
) {
    if same_asset_ref(refs, "icon", "portrait") {
        refs.remove("icon");
    }
    if same_asset_ref(refs, "head_icon", "icon") || same_asset_ref(refs, "head_icon", "portrait") {
        refs.remove("head_icon");
    }
    if same_asset_ref(refs, "material", "banner") {
        refs.remove("material");
    }
    if is_vehicle_fashion(item_id) {
        refs.remove("portrait");
    }
    if is_glide_fashion(item_id) {
        refs.remove("portrait");
        refs.remove("banner");
    }
    if category == Some("character") {
        refs.remove("portrait");
        if let Some(card) = business_card_refs.get(item_id) {
            refs.insert("banner".to_string(), Value::String(card.clone()));
        } else {
            refs.remove("banner");
        }
    }
}

fn rarity_from_quality(value: Option<&Value>) -> Option<u64> {
    let text = value.and_then(value_to_text)?;
    match text.rsplit("::").next().unwrap_or(&text) {
        "ITEM_QUALITY_WHITE" => Some(1),
        "ITEM_QUALITY_GREEN" => Some(2),
        "ITEM_QUALITY_BLUE" => Some(3),
        "ITEM_QUALITY_PURPLE" => Some(4),
        "ITEM_QUALITY_ORANGE" => Some(5),
        _ => None,
    }
}

fn row_item_meta(item_id: &str, row: &JsonObject, category: &str) -> JsonObject {
    let mut meta = JsonObject::new();
    let taxonomy_category = item_taxonomy_category(item_id, row, category);
    meta.insert(
        "category".to_string(),
        Value::String(taxonomy_category.to_string()),
    );
    if let Some(rarity) = rarity_from_quality(row.get("ItemQuality").or_else(|| row.get("Quality")))
    {
        meta.insert("rarity".to_string(), json!(rarity));
    }
    let fields = if category == "appearance" {
        &[
            ("DisplayIcon", "icon"),
            ("HeadIcon", "head_icon"),
            ("HeadIconBig", "portrait"),
            ("PortraitImg", "banner"),
        ][..]
    } else {
        &[
            ("ItemIcon", "icon"),
            ("ItemIconSmall", "head_icon"),
            ("ItemIconBig", "portrait"),
        ][..]
    };
    let refs = asset_refs_from_fields(row, fields);
    if !refs.is_empty() {
        meta.insert("asset_refs".to_string(), Value::Object(refs));
    }
    meta
}

fn merge_item_meta(meta: &mut BTreeMap<String, JsonObject>, item_id: String, patch: JsonObject) {
    let existing = meta.entry(item_id).or_default();
    for (key, value) in patch {
        if value.is_null() {
            continue;
        }
        match (existing.get_mut(&key), value) {
            (Some(Value::Object(existing_child)), Value::Object(patch_child)) => {
                existing_child.extend(patch_child);
            }
            (_, value) => {
                existing.insert(key, value);
            }
        }
    }
}

fn item_category<'a>(meta: &'a BTreeMap<String, JsonObject>, item_id: &str) -> Option<&'a str> {
    meta.get(item_id)
        .and_then(|item| item.get("category"))
        .and_then(Value::as_str)
}

fn linked_appearance_id(row: &JsonObject) -> Option<String> {
    row.get("ToolDatas")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter_map(|tool| tool.get("AppearanceID"))
        .filter_map(value_to_text)
        .find(|appearance_id| !appearance_id.is_empty() && appearance_id != "None")
}

fn add_default_character_icons(
    meta: &mut BTreeMap<String, JsonObject>,
    assets_root: &Path,
    canonicalizer: &ItemCanonicalizer,
) -> Result<(), GuiError> {
    for &(_, rel_path) in APPEARANCE_TABLES {
        for appearance in rows_from_table(&assets_root.join(rel_path))?.values() {
            if appearance.get("IsDefault").and_then(Value::as_bool) != Some(true)
                || appearance
                    .get("AppearanceType")
                    .and_then(value_to_text)
                    .as_deref()
                    != Some("EAppearanceType::Fashion")
            {
                continue;
            }
            let Some(character_id) = appearance.get("CharacterID").and_then(value_to_text) else {
                continue;
            };
            let character_id = canonicalizer.canonicalize(&character_id);
            if item_category(meta, &character_id) != Some("character") {
                continue;
            }
            // The default appearance supplies the square head even when the character
            // table still uses legacy icon paths or cleared release schedules.
            let Some(icon) = asset_path(appearance.get("HeadIcon"))
                .or_else(|| asset_path(appearance.get("HeadIconBig")))
            else {
                continue;
            };
            let mut patch = JsonObject::new();
            patch.insert("asset_refs".to_string(), json!({"icon": icon}));
            merge_item_meta(meta, character_id, patch);
        }
    }
    Ok(())
}

fn linked_appearance_refs(appearance: &JsonObject) -> JsonObject {
    let mut refs = JsonObject::new();
    let head_icon = asset_path(appearance.get("HeadIcon"));
    let head_icon_big = asset_path(appearance.get("HeadIconBig"));
    let icon = head_icon.clone().or_else(|| head_icon_big.clone());
    if let Some(icon) = icon {
        refs.insert("icon".to_string(), Value::String(icon));
    }
    if let Some(head_icon) = head_icon_big.or(head_icon) {
        refs.insert("head_icon".to_string(), Value::String(head_icon));
    }
    if let Some(portrait) = asset_path(appearance.get("SmallPortraitImg")) {
        refs.insert("portrait".to_string(), Value::String(portrait));
    }
    refs
}

fn replace_linked_appearance_refs(
    meta: &mut BTreeMap<String, JsonObject>,
    item_id: &str,
    appearance: &JsonObject,
) {
    let refs = linked_appearance_refs(appearance);
    let item = meta.entry(item_id.to_string()).or_default();
    let asset_refs = item
        .entry("asset_refs".to_string())
        .or_insert_with(|| Value::Object(JsonObject::new()));
    if !asset_refs.is_object() {
        *asset_refs = Value::Object(JsonObject::new());
    }
    let asset_refs = asset_refs.as_object_mut().expect("asset_refs is an object");
    for key in ["icon", "head_icon", "portrait"] {
        asset_refs.remove(key);
    }
    asset_refs.extend(refs);
}

fn add_linked_appearance_meta(
    meta: &mut BTreeMap<String, JsonObject>,
    assets_root: &Path,
    known_ids: &BTreeSet<String>,
) -> Result<(), GuiError> {
    let mut appearances = JsonObject::new();
    for &(_, rel_path) in APPEARANCE_TABLES {
        appearances.extend(rows_from_table(&assets_root.join(rel_path))?);
    }
    for &(_, rel_path) in TABLES {
        for (item_id, row) in rows_from_table(&assets_root.join(rel_path))? {
            if !known_ids.contains(&item_id) || item_category(meta, &item_id) == Some("character") {
                continue;
            }
            let Some(row) = row.as_object() else {
                continue;
            };
            let Some(appearance_id) = linked_appearance_id(row) else {
                continue;
            };
            let Some(appearance) = appearances
                .get(&appearance_id)
                .and_then(Value::as_object)
                .filter(|appearance| {
                    appearance
                        .get("AppearanceType")
                        .and_then(value_to_text)
                        .as_deref()
                        == Some("EAppearanceType::Fashion")
                })
            else {
                continue;
            };
            replace_linked_appearance_refs(meta, &item_id, appearance);
        }
    }
    Ok(())
}

fn add_vehicle_module_meta(
    meta: &mut BTreeMap<String, JsonObject>,
    assets_root: &Path,
    known_ids: &BTreeSet<String>,
    canonicalizer: &ItemCanonicalizer,
) -> Result<(), GuiError> {
    let path = assets_root.join("DataTable/Vehicle/DT_vehicleModuleData.json");
    if !path.exists() {
        return Ok(());
    }
    for row in rows_from_datatable(&path)?.values() {
        let Some(row) = row.as_object() else {
            continue;
        };
        for item_id in vehicle_module_item_ids(row) {
            let item_id = canonicalizer.canonicalize(&item_id);
            if !known_ids.contains(&item_id) {
                continue;
            }
            let mut patch = JsonObject::new();
            patch.insert(
                "category".to_string(),
                Value::String("vehicle_module".to_string()),
            );
            let refs = asset_refs_from_fields(
                row,
                &[
                    ("UnLockNormalIcon", "icon"),
                    ("UnLockSelectedIcon", "head_icon"),
                    ("NameplateBg", "banner"),
                ],
            );
            if !refs.is_empty() {
                patch.insert("asset_refs".to_string(), Value::Object(refs));
            }
            merge_item_meta(meta, item_id, patch);
        }
    }
    Ok(())
}

fn add_gacha_illustrate_meta(
    meta: &mut BTreeMap<String, JsonObject>,
    assets_root: &Path,
    known_ids: &BTreeSet<String>,
    canonicalizer: &ItemCanonicalizer,
) -> Result<(), GuiError> {
    let path = assets_root.join(GACHA_ILLUSTRATE_TABLE);
    if !path.exists() {
        return Ok(());
    }
    for (raw_item_id, row) in rows_from_table(&path)? {
        let Some(row) = row.as_object() else {
            continue;
        };
        let item_id = canonicalizer.canonicalize(&raw_item_id);
        if !known_ids.contains(&item_id) {
            continue;
        }
        let mut patch = JsonObject::new();
        let refs = asset_refs_from_fields(
            row,
            &[
                ("HeadIcon", "icon"),
                ("ItemIcon", "portrait"),
                ("ActivityHeadIcon", "banner"),
                ("MaterialTexture", "material"),
            ],
        );
        if !refs.is_empty() {
            patch.insert("asset_refs".to_string(), Value::Object(refs));
        }
        if let Some(color) = row_hex_color(row) {
            patch.insert("color".to_string(), Value::String(color));
        }
        merge_item_meta(meta, item_id, patch);
    }
    Ok(())
}

fn row_hex_color(row: &JsonObject) -> Option<String> {
    for field in ["OutlineColor", "BloomColor"] {
        let Some(value) = row
            .get(field)
            .and_then(Value::as_object)
            .and_then(|object| object.get("Hex"))
            .and_then(value_to_text)
        else {
            continue;
        };
        let text = value.trim().trim_start_matches('#');
        if text.len() == 6 && text.chars().all(|char| char.is_ascii_hexdigit()) {
            return Some(format!("#{}", text.to_uppercase()));
        }
    }
    None
}

fn build_item_meta_rows(
    assets_root: &Path,
    items: &BTreeMap<String, String>,
    canonicalizer: &ItemCanonicalizer,
) -> Result<Vec<JsonObject>, GuiError> {
    let known_ids = items.keys().cloned().collect::<BTreeSet<_>>();
    let mut meta = BTreeMap::new();
    let business_cards = business_card_refs(assets_root)?;
    for &(category, rel_path) in TABLES.iter().chain(APPEARANCE_TABLES.iter()) {
        let path = assets_root.join(rel_path);
        if !path.exists() {
            continue;
        }
        for (item_id, row) in rows_from_table(&path)? {
            let Some(row) = row.as_object() else {
                continue;
            };
            if known_ids.contains(&item_id) {
                merge_item_meta(
                    &mut meta,
                    item_id.clone(),
                    row_item_meta(&item_id, row, category),
                );
            }
        }
    }
    add_vehicle_module_meta(&mut meta, assets_root, &known_ids, canonicalizer)?;
    add_gacha_illustrate_meta(&mut meta, assets_root, &known_ids, canonicalizer)?;
    add_default_character_icons(&mut meta, assets_root, canonicalizer)?;
    add_linked_appearance_meta(&mut meta, assets_root, &known_ids)?;

    let mut rows = Vec::new();
    for (item_id, item_name) in items {
        let Some(asset_item) = meta.get(item_id) else {
            continue;
        };
        let Some(rarity) = asset_item.get("rarity").and_then(Value::as_u64) else {
            continue;
        };
        let mut row = JsonObject::new();
        row.insert("item_id".to_string(), Value::String(item_id.clone()));
        row.insert("item_name".to_string(), Value::String(item_name.clone()));
        row.insert("rarity".to_string(), json!(rarity));
        for key in ["category", "color"] {
            if let Some(value) = asset_item.get(key).and_then(Value::as_str) {
                if !value.is_empty() {
                    row.insert(key.to_string(), Value::String(value.to_string()));
                }
            }
        }
        if let Some(Value::Object(refs)) = asset_item
            .get("asset_refs")
            .filter(|value| value.as_object().is_some_and(|object| !object.is_empty()))
        {
            let mut refs = refs.clone();
            let category = asset_item.get("category").and_then(Value::as_str);
            prune_item_asset_refs(&mut refs, item_id, category, &business_cards);
            if !refs.is_empty() {
                row.insert("asset_refs".to_string(), Value::Object(refs));
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

fn normalized_items(items: &BTreeMap<String, String>, item_meta: &[JsonObject]) -> JsonObject {
    let meta_by_id = item_meta
        .iter()
        .filter_map(|item| {
            item.get("item_id")
                .and_then(Value::as_str)
                .map(|id| (id, item))
        })
        .collect::<BTreeMap<_, _>>();
    let mut normalized = JsonObject::new();
    for (item_id, item_name) in items {
        let Some(meta) = meta_by_id.get(item_id.as_str()) else {
            continue;
        };
        let Some(rarity) = meta.get("rarity").and_then(Value::as_u64) else {
            continue;
        };
        let mut entry = JsonObject::new();
        entry.insert("name".to_string(), Value::String(item_name.clone()));
        entry.insert("rarity".to_string(), json!(rarity));
        if let Some(category) = meta.get("category").and_then(Value::as_str) {
            entry.insert("category".to_string(), Value::String(category.to_string()));
        }
        for key in ["subtype", "color"] {
            if let Some(value) = meta.get(key).and_then(Value::as_str) {
                if !value.is_empty() {
                    entry.insert(key.to_string(), Value::String(value.to_string()));
                }
            }
        }
        if let Some(Value::Object(refs)) = meta
            .get("asset_refs")
            .filter(|value| value.as_object().is_some_and(|object| !object.is_empty()))
        {
            entry.insert("asset_refs".to_string(), Value::Object(refs.clone()));
        }
        normalized.insert(item_id.clone(), Value::Object(entry));
    }
    normalized
}

fn normalized_pools(
    pools: &BTreeMap<String, String>,
    pool_meta: &BTreeMap<String, JsonObject>,
) -> JsonObject {
    let mut normalized = JsonObject::new();
    for (pool_id, pool_name) in pools {
        let mut entry = JsonObject::new();
        entry.insert("name".to_string(), Value::String(pool_name.clone()));
        if let Some(meta) = pool_meta.get(pool_id) {
            entry.extend(meta.clone());
        }
        normalized.insert(pool_id.clone(), Value::Object(entry));
    }
    normalized
}
