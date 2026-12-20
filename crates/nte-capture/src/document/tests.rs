use std::path::Path;

use crate::protocol::{RecordType, SourceRef};
use crate::raw;

use super::*;

#[test]
fn import_format_is_told_by_content() {
    let public = json!({
        "info": { "schema": PUBLIC_JSON_SCHEMA, "schema_version": "2.2" },
        "nte": { "list": [] }
    });
    let text = format!("\u{feff}\n {public}");
    let Some((RecordInput::PublicJson(text), "public_json")) =
        import_document(&text, "en").unwrap()
    else {
        panic!("expected public JSON");
    };
    assert_eq!(text, format!("\n {public}"));
    let raw = include_str!("../../../../fixtures/sample.raw.jsonl");
    let Some((RecordInput::Capture(rows), "raw_jsonl")) = import_document(raw, "en").unwrap()
    else {
        panic!("expected a capture");
    };
    assert_eq!(rows.len(), 2);
    assert!(
        import_document("道具\t抽數\n安魂曲\t64", "en")
            .unwrap()
            .is_none()
    );
    assert!(
        import_document(r#"{"info":{"schema":"other"}}"#, "en")
            .unwrap()
            .is_none()
    );
}

#[test]
fn sample_fixture_matches_record_ids() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    let raw_path = root.join("fixtures/sample.raw.jsonl");
    let rows = raw::read_raw_capture(&raw_path).unwrap();
    let document = build_capture_document(&rows.rows, "zh-Hant").unwrap();
    let records = document["nte"]["list"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(
        records[0]["record_id"],
        "02a89041035a12520d0abb8f7d588b5b25b3e946608362b74ac162bf0031a837"
    );
    assert_eq!(records[0]["banner_id"], "Lottery_Nanali");
    assert_eq!(records[0]["rarity"], 5);
    assert_eq!(
        records[1]["record_id"],
        "1634e7929a153facd563ea7e4d9920ac3fd8c02fe64b07c5823d49f0c24dee50"
    );
    assert_eq!(records[1]["banner_id"], "ForkLottery_AnHunQu");
    assert_eq!(records[1]["rarity"], 3);
    assert_eq!(records[0]["source_order"], 0);
    assert_eq!(records[1]["source_order"], 1);

    assert!(
        records
            .iter()
            .enumerate()
            .all(|(index, record)| record["source_order"] == index as u64)
    );
}

#[test]
fn capture_import_matches_public_json_with_duplicates_and_secondary_rewards() {
    let mut fork = fork_protocol_parsed_row(false, 0);
    fork.secondary_item_id = Some(fork.item_id.clone());
    fork.secondary_count = Some(4);
    let mut limited = monopoly_protocol_parsed_row(Some(0), None);
    limited.lottery_id = Some("Lottery_Unknown".into());
    limited.secondary_item_id = Some("1010".into());
    limited.secondary_count = Some(3);
    let rows = [limited.clone(), fork, limited];
    let map = bundled_map("zh-Hant").unwrap();
    let public = build_capture_document(&rows, "zh-Hant").unwrap();
    let import = build_capture_import(&rows, "zh-Hant", 2).unwrap();
    let list = public["nte"]["list"].as_array().unwrap();
    assert_eq!(import.latest, [&list[2], &list[1]].map(Clone::clone));
    assert_eq!(
        nte_core::PublicDocument::from_capture(import.records, map).unwrap(),
        nte_core::parse_public_document(&public.to_string(), map).unwrap()
    );
}

#[test]
fn protocol_record_key_ignores_source_slot() {
    let first_row = fork_protocol_parsed_row(true, 0);
    let second_row = fork_protocol_parsed_row(false, 0);
    let first_half = fork_protocol_canonical_row(&first_row);
    let second_half = fork_protocol_canonical_row(&second_row);

    assert_eq!(record_key(&first_half), record_key(&second_half));
    assert_eq!(
        record_ids(&[fork_protocol_canonical_row(&first_row)]).next(),
        record_ids(&[fork_protocol_canonical_row(&second_row)]).next()
    );
}

#[test]
fn protocol_duplicate_record_ids_use_semantic_occurrence() {
    let first_row = fork_protocol_parsed_row(true, 3);
    let second_row = fork_protocol_parsed_row(false, 3);

    let ids = record_ids(&[
        fork_protocol_canonical_row(&first_row),
        fork_protocol_canonical_row(&second_row),
    ])
    .collect::<Vec<_>>();

    assert_ne!(ids[0], ids[1]);
}

#[test]
fn protocol_record_ids_do_not_reuse_same_id_for_same_semantic_duplicate() {
    let row = fork_protocol_parsed_row(true, 3);

    let ids = record_ids(&[
        fork_protocol_canonical_row(&row),
        fork_protocol_canonical_row(&row),
    ])
    .collect::<Vec<_>>();

    assert_ne!(ids[0], ids[1]);
}

#[test]
fn capture_document_assigns_source_order_oldest_first() {
    let newest = fork_protocol_parsed_row(true, 0);
    let mut oldest = fork_protocol_parsed_row(false, 0);
    oldest.time = newest.time.clone();
    oldest.item_id = "fork_vine".to_string();
    let document = build_capture_document(&[newest, oldest], "zh-Hant").unwrap();
    let records = document["nte"]["list"].as_array().unwrap();

    assert_eq!(records[0]["source_order"], 0);
    assert_eq!(records[0]["item_id"], "fork_vine");
    assert_eq!(records[1]["source_order"], 1);
    assert_eq!(records[1]["item_id"], "fork_dustbin");
}

#[test]
fn capture_document_canonicalizes_case_folded_fork_item_ids() {
    let mut row = fork_protocol_parsed_row(true, 0);
    row.pool_id = Some("ForkLottery_Nanali".to_string());
    row.item_id = "fork_Wushoutieyu".to_string();
    row.time = Some("2026-05-10T18:15:39.000000".to_string());

    let document = build_capture_document(&[row], "zh-Hant").unwrap();
    let records = document["nte"]["list"].as_array().unwrap();

    assert_eq!(records[0]["item_id"], "fork_wushoutieyu");
    assert_eq!(records[0]["rarity"], 5);
}

#[test]
fn capture_runtime_uses_legacy_time_fallback_only_when_id_is_missing() {
    let mut row = monopoly_protocol_parsed_row(Some(1), None);
    row.time = Some("2026-06-09T05:22:09.000000".to_string());
    let mut builder = CaptureRecordBuilder::new("zh-Hant").unwrap();

    let record = builder.build_record(&row);

    assert_eq!(record["lottery_id"], "Lottery_AnHunQu");
    assert_eq!(record["banner_id"], "Lottery_AnHunQu");
}

#[test]
fn capture_document_accepts_valid_unknown_and_mismatched_lottery_ids() {
    for lottery_id in ["Lottery_Unknown", "Lottery_Permanent"] {
        let mut row = monopoly_protocol_parsed_row(Some(1), None);
        row.lottery_id = Some(lottery_id.to_string());

        let document = build_capture_document(&[row], "zh-Hant").unwrap();
        let record = &document["nte"]["list"][0];

        assert_eq!(record["lottery_id"], lottery_id);
        assert!(record.get("banner_id").is_none());
    }
}

#[test]
fn capture_document_preserves_unresolved_limited_pull() {
    let row = monopoly_protocol_parsed_row(Some(1), None);
    let document = build_capture_document(&[row], "zh-Hant").unwrap();
    let record = &document["nte"]["list"][0];
    assert_eq!(record.get("lottery_id"), Some(&Value::Null));

    let map = bundled_map("zh-Hant").unwrap();
    let imported = nte_core::parse_public_document(&document.to_string(), map).unwrap();
    assert_eq!(imported.records[0].lottery_id, None);
}

#[test]
fn monopoly_record_key_includes_non_numeric_roll_label() {
    let without_label_row = monopoly_protocol_parsed_row(None, None);
    let with_label_row =
        monopoly_protocol_parsed_row(None, Some("BPUI_LotteryResult_jidianzengli".to_string()));
    let without_label = monopoly_protocol_canonical_row(&without_label_row);
    let with_label = monopoly_protocol_canonical_row(&with_label_row);

    assert_ne!(record_key(&without_label), record_key(&with_label));
}

fn fork_protocol_parsed_row(query_high: bool, row_index: u32) -> ParsedRow {
    ParsedRow {
        record_type: RecordType::Fork,
        ticks: 639_175_144_000_000_000,
        time: Some("2026-06-20T00:00:00.000000".to_string()),
        pool_id: Some("ForkLottery_Nanali".to_string()),
        lottery_id: None,
        item_id: "fork_dustbin".to_string(),
        count: 1,
        roll_points: None,
        roll_label_id: None,
        secondary_item_id: None,
        secondary_count: None,
        source: SourceRef {
            session: 0,
            line: 1,
            packet_index: 0,
            view: "shift8:1".to_string(),
            row_index,
            offset: 0,
            stream_key: Some("fork".to_string()),
            page_index: Some(0),
            query_high: Some(query_high),
            segment_index: Some(if query_high { 0 } else { 1 }),
            generation_index: Some(0),
        },
    }
}

fn fork_protocol_canonical_row(row: &ParsedRow) -> CanonicalRow<'_> {
    CanonicalRow {
        source_index: 0,
        row,
        time: row_public_time(row),
        lottery_id: None,
        item_id: "fork_dustbin",
        secondary_item_id: None,
    }
}

fn monopoly_protocol_parsed_row(
    roll_points: Option<u32>,
    roll_label_id: Option<String>,
) -> ParsedRow {
    ParsedRow {
        record_type: RecordType::Monopoly,
        ticks: 639_175_144_000_000_000,
        time: Some("2026-06-20T00:00:00.000000".to_string()),
        pool_id: Some("CardPool_Character".to_string()),
        lottery_id: None,
        item_id: "fork_dustbin".to_string(),
        count: 1,
        roll_points,
        roll_label_id,
        secondary_item_id: None,
        secondary_count: None,
        source: SourceRef {
            session: 0,
            line: 1,
            packet_index: 0,
            view: "shift8:1".to_string(),
            row_index: 0,
            offset: 0,
            stream_key: Some("monopoly".to_string()),
            page_index: Some(0),
            query_high: Some(true),
            segment_index: Some(0),
            generation_index: Some(0),
        },
    }
}

fn monopoly_protocol_canonical_row(row: &ParsedRow) -> CanonicalRow<'_> {
    CanonicalRow {
        source_index: 0,
        row,
        time: row_public_time(row),
        lottery_id: None,
        item_id: "fork_dustbin",
        secondary_item_id: None,
    }
}
