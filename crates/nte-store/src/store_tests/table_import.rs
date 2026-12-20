use super::*;
use nte_core::{TableImportPreview, TableImportRequest, UserChange};

const SAMPLE: &str = include_str!("../../../nte-core/tests/fixtures/table-import-sample.tsv");
const GIFT: &str = "集點贈禮";
const GAME_FROM: &str = "2026-06-20 12:41:00";

fn sample_rows() -> Vec<Vec<&'static str>> {
    SAMPLE
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect())
        .collect()
}

fn sample_pulls() -> u64 {
    sample_rows()
        .iter()
        .filter(|cells| cells[5] != GIFT)
        .count() as u64
}

fn preview(store: &JsonStore) -> TableImportPreview {
    let request = TableImportRequest {
        text: SAMPLE.to_string(),
        path: None,
        time_shift_hours: 0,
        odd_as_new: false,
        fixes: [(52, "1020".to_string()), (62, "fork_Kite".to_string())].into(),
    };
    store
        .table_import_preview("default", "zh-Hant", &request)
        .unwrap()
}

fn apply(store: &JsonStore, changes: UserChange) {
    store.user_apply("default", "zh-Hant", &changes).unwrap();
}

fn limited_total(store: &JsonStore) -> u64 {
    store
        .dashboard_selection_detail(
            "default",
            "zh-Hant",
            &DashboardSelection::PoolKind {
                pool_kind: PoolKind::MonopolyLimited,
            },
        )
        .unwrap()
        .summary
        .total_pulls
}

fn captured_document() -> String {
    let map = nte_core::load_map("zh-Hant").unwrap();
    let item_id = |name: &str| {
        map.items
            .iter()
            .find(|(_, item)| item.name == name)
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| panic!("unknown item name: {name}"))
    };
    let mut records = sample_rows()
        .into_iter()
        .filter(|cells| cells[0] >= GAME_FROM)
        .map(|cells| {
            let mut value = record_with_lottery_id(
                &format!("{}-{}", cells[0], cells[3]),
                "CardPool_Character",
                "Lottery_Kaesi",
                &item_id(cells[3]),
                Some(cells[0]),
            );
            value["count"] = json!(cells[4].parse::<i64>().unwrap());
            value["roll_points"] = json!(cells[5].parse::<i64>().unwrap_or(0));
            value
        })
        .collect::<Vec<_>>();
    records.reverse();
    public_document(records)
}

#[test]
fn sample_sheet_counts_every_pull_once_and_no_gift() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();

    let first = preview(&store);
    assert_eq!((first.counts.all, first.counts.new), (271, 271));
    let total = first.total_pulls.unwrap();
    assert_eq!((total.before, total.after), (0, sample_pulls()));
    apply(&store, first.changes);

    assert_eq!(sample_pulls(), 247);
    assert_eq!(limited_total(&store), sample_pulls());
    let gifts = store
        .list_records(
            "default",
            "zh-Hant",
            &RecordFilter {
                limit: Some(1000),
                ..RecordFilter::default()
            },
        )
        .unwrap()
        .records()
        .into_iter()
        .filter(|record| {
            record.reward.roll_label_id.as_deref() == Some("BPUI_LotteryResult_jidianzengli")
        })
        .map(|record| (record.derived.counts_as_pull, record.reward.roll_points))
        .collect::<Vec<_>>();
    assert_eq!(gifts, vec![(false, None); 24]);
    let again = preview(&store);
    assert_eq!(again.counts.have, 271);
    assert_eq!(again.total_pulls, None);
}

#[test]
fn sample_sheet_over_captured_records_adds_only_the_older_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let report = store
        .import_public_document("default", &captured_document(), "json", None)
        .unwrap();
    assert_eq!(report.records_inserted, 44);

    let sheet = preview(&store);
    assert_eq!((sheet.counts.new, sheet.counts.have), (227, 44));
    let total = sheet.total_pulls.unwrap();
    assert_eq!(total.before, limited_total(&store));
    assert_eq!(total.after, sample_pulls());
    apply(&store, sheet.changes);

    assert_eq!(limited_total(&store), sample_pulls());
}

#[test]
fn rows_matching_an_edited_record_before_the_edit_are_had() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    store
        .import_public_document("default", &captured_document(), "json", None)
        .unwrap();
    let edited = store
        .list_records("default", "zh-Hant", &RecordFilter::default())
        .unwrap()
        .records()
        .into_iter()
        .find(|record| record.reward.roll_label_id.is_none())
        .unwrap()
        .record_id
        .clone();
    apply(
        &store,
        UserChange::EditGame {
            record_id: edited.to_string(),
            item_id: Some("1004".to_string()),
            time: None,
            five_pulls: None,
        },
    );

    let sheet = preview(&store);

    assert_eq!(
        (sheet.counts.new, sheet.counts.have, sheet.counts.odd),
        (227, 44, 0)
    );
}

#[test]
fn the_own_csv_is_had_in_every_language() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let time = "2026-10-01 10:00:00";
    let twin = record("twin", "CardPool_Character", "fork_dustbin", time);
    store
        .import_public_document(
            "default",
            &public_document(vec![twin.clone(), twin.clone()]),
            "json",
            None,
        )
        .unwrap();
    apply(
        &store,
        UserChange::EditGame {
            record_id: expected_record_id(&twin),
            item_id: Some("fork_appliance".to_string()),
            time: None,
            five_pulls: None,
        },
    );

    for locale in nte_core::available_locales() {
        let path = tmp.path().join("own.csv");
        store.export_csv("default", &locale, &path).unwrap();
        let request = TableImportRequest {
            text: std::fs::read_to_string(&path).unwrap(),
            path: None,
            time_shift_hours: 0,
            odd_as_new: false,
            fixes: Default::default(),
        };
        let counts = store
            .table_import_preview("default", "zh-Hant", &request)
            .unwrap()
            .counts;
        assert_eq!((counts.all, counts.have), (2, 2), "{locale}");
    }
}

#[test]
fn a_new_five_star_after_a_date_only_imported_one_resets_the_current_pity() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    apply(
        &store,
        UserChange::Batch {
            changes: vec![
                UserChange::PutManual {
                    record: nte_core::ManualRecordInput {
                        id: None,
                        pool_kind: PoolKind::MonopolyLimited,
                        occurrence_id: None,
                        item_id: "1004".to_string(),
                        time: Some("2026-06-01".to_string()),
                        pulls: None,
                        roll_points: None,
                        count: None,
                        detail: true,
                        batch: Some("b1".to_string()),
                    },
                },
                UserChange::SetCurrentPity {
                    pool_kind: PoolKind::MonopolyLimited,
                    value: Some(nte_core::CurrentPity {
                        five: 5,
                        four: None,
                    }),
                },
            ],
        },
    );
    let name = &nte_core::load_map("zh-Hant").unwrap().items["1010"].name;
    let request = TableImportRequest {
        text: format!("獲得時間\t道具名稱\n2026-06-01 10:00:00\t{name}"),
        path: None,
        time_shift_hours: 0,
        odd_as_new: false,
        fixes: Default::default(),
    };

    let sheet = store
        .table_import_preview("default", "zh-Hant", &request)
        .unwrap();

    let pity = || {
        let text =
            std::fs::read_to_string(store.root().join("data/profiles/default/user.json")).unwrap();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["current_pity"]["monopoly_limited"].clone()
    };
    assert!(pity().is_object());
    let applied = store
        .user_apply("default", "zh-Hant", &sheet.changes)
        .unwrap();
    assert!(pity().is_null());
    store
        .user_apply("default", "zh-Hant", &applied.undo)
        .unwrap();
    assert!(pity().is_object());
}
