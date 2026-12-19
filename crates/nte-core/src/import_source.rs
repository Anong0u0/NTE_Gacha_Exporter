use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::PUBLIC_JSON_SCHEMA;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportSource {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    PublicJson,
    RawJsonl,
}

/// Excel saves CSV in the system's legacy encoding and "Unicode text" in UTF-16.
pub fn decode_text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|error| {
        let bytes = error.as_bytes();
        let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
        detector.feed(bytes, true);
        let encoding = detector.guess(None, Utf8Detection::Deny);
        encoding.decode(bytes).0.into_owned()
    })
}

pub fn import_format(text: &str) -> Option<ImportFormat> {
    let text = text.trim_start();
    let json = |text: &str| serde_json::from_str::<Value>(text).ok();
    if json(text).is_some_and(|document| document["info"]["schema"] == PUBLIC_JSON_SCHEMA) {
        return Some(ImportFormat::PublicJson);
    }
    json(text.lines().next()?)
        .is_some_and(|record| record["type"] == "capture_start")
        .then_some(ImportFormat::RawJsonl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_read_in_the_encodings_excel_saves() {
        use encoding_rs::{BIG5, EUC_KR, GBK, SHIFT_JIS};

        for (encoding, text) in [
            (BIG5, "時間,道具名稱,抽數\r\n2026-05-03,達芙蒂爾,71\r\n"),
            (BIG5, "安魂曲,64\r\n"),
            (GBK, "时间,道具名称,抽数\r\n2026-05-03,达芙蒂尔,71\r\n"),
            (
                SHIFT_JIS,
                "時間,アイテム名,ガチャ\r\n2026-05-03,ダフティール,71\r\n",
            ),
            (EUC_KR, "시간,아이템 이름,뽑기\r\n2026-05-03,나날리,71\r\n"),
        ] {
            let bytes = encoding.encode(text).0.into_owned();
            assert_eq!(decode_text(bytes), text, "{}", encoding.name());
        }
        let utf16 = "\u{feff}時間\t道具名稱\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode_text(utf16), "時間\t道具名稱\r\n");
    }

    #[test]
    fn import_format_is_told_by_content() {
        let public =
            r#"{"info":{"schema":"nte-gacha-export","schema_version":"2.2"},"nte":{"list":[]}}"#;
        let raw = include_str!("../../../fixtures/sample.raw.jsonl");

        assert_eq!(
            import_format(&format!("\n {public}")),
            Some(ImportFormat::PublicJson)
        );
        assert_eq!(import_format(raw), Some(ImportFormat::RawJsonl));
        assert_eq!(import_format("道具\t抽數\n安魂曲\t64"), None);
        assert_eq!(import_format(r#"{"info":{"schema":"other"}}"#), None);
    }
}
