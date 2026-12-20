include!(concat!(env!("OUT_DIR"), "/maps.rs"));
const BUNDLED_MAPS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/maps.deflate"));

pub fn available_locales() -> Vec<String> {
    LOCALES.iter().map(|&(locale, _)| locale.to_owned()).collect()
}

pub fn load_map(locale: &str) -> Result<MapData, GuiError> {
    bundled_map(locale).cloned()
}

pub fn bundled_map(locale: &str) -> Result<&'static MapData, GuiError> {
    static BASE: OnceLock<MapData> = OnceLock::new();
    static MAPS: [OnceLock<MapData>; LOCALES.len()] = [const { OnceLock::new() }; LOCALES.len()];
    let index = LOCALES
        .iter()
        .position(|&(name, _)| name == locale)
        .ok_or_else(|| GuiError::LocaleNotFound(locale.to_string()))?;
    Ok(MAPS[index].get_or_init(|| {
        let mut map = BASE.get_or_init(|| unpack(BUNDLED_MAPS)).clone();
        let text: Translations = unpack(LOCALES[index].1);
        map.csv_headers = text.csv_headers;
        map.labels = text.labels;
        for (item, name) in map.items.values_mut().zip(text.items) {
            item.name = name;
        }
        for (pool, fields) in map.pools.values_mut().zip(text.pools) {
            (pool.name, pool.group_label, pool.title) = fields;
        }
        for (source, titles) in map.banner_sources.values_mut().zip(text.sources) {
            (source.title, source.short_title) = titles;
        }
        map
    }))
}

fn unpack<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> T {
    let data = miniz_oxide::inflate::decompress_to_vec(bytes).expect("invalid bundled maps");
    let json = std::str::from_utf8(&data).expect("invalid map encoding");
    serde_json::from_str(json).expect("invalid compiled map")
}
