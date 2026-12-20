use super::*;
use nte_core::{
    CurrentPity, ImportReport, ManualRecordInput, RecordOrigin, RecordRow, UserChange, UserData,
};

const LIMITED: PoolKind = PoolKind::MonopolyLimited;

fn limited_records() -> Vec<serde_json::Value> {
    vec![
        record("g1", "CardPool_Character", "1010", "2026-05-01 10:00:00"),
        record(
            "g2",
            "CardPool_Character",
            "fork_dustbin",
            "2026-05-02 10:00:00",
        ),
        record(
            "g3",
            "CardPool_Character",
            "fork_dustbin",
            "2026-05-03 10:00:00",
        ),
        record("g4", "CardPool_Character", "1003", "2026-05-04 10:00:00"),
    ]
}

fn store_with_records(root: &std::path::Path) -> (JsonStore, Vec<String>) {
    let store = JsonStore::open(root).unwrap();
    let records = limited_records();
    store
        .import_public_document("default", &public_document(records.clone()), "json", None)
        .unwrap();
    (store, records.iter().map(expected_record_id).collect())
}

fn input(item_id: &str, time: Option<&str>) -> ManualRecordInput {
    ManualRecordInput {
        id: None,
        pool_kind: LIMITED,
        occurrence_id: None,
        item_id: item_id.to_string(),
        time: time.map(str::to_string),
        pulls: None,
        roll_points: None,
        count: None,
        detail: false,
        batch: None,
    }
}

fn put(item_id: &str, time: Option<&str>) -> UserChange {
    UserChange::PutManual {
        record: input(item_id, time),
    }
}

fn apply(store: &JsonStore, profile: &str, change: UserChange) -> UserChange {
    store.user_apply(profile, "zh-Hant", &change).unwrap().undo
}

fn user_json(store: &JsonStore, profile: &str) -> Option<serde_json::Value> {
    let path = store
        .root()
        .join("data/profiles")
        .join(profile)
        .join("user.json");
    path.exists()
        .then(|| serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
}

fn row_ids(store: &JsonStore, filter: &RecordFilter) -> Vec<String> {
    store
        .list_records("default", "zh-Hant", filter)
        .unwrap()
        .rows
        .iter()
        .map(|row| match row {
            RecordRow::Record { record } => record.reward.item_id.to_string(),
            RecordRow::NoDetail(row) => format!("gap:{}", row.pulls),
            RecordRow::CurrentPity(row) => format!("current:{}", row.five),
        })
        .collect()
}

#[test]
fn queries_follow_profile_locale_and_changes_from_another_store() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, _) = store_with_records(tmp.path());
    store.create_profile("empty").unwrap();
    let page = |profile, locale| {
        store
            .record_page(profile, locale, &RecordFilter::default())
            .unwrap()
    };
    let initial = page("default", "zh-Hant");
    assert_eq!(initial.total, 4);
    let english = page("default", "en");
    assert_ne!(
        initial.records()[0].pool_label,
        english.records()[0].pool_label
    );
    assert_eq!(page("empty", "en").total, 0);
    assert_eq!(page("default", "zh-Hant"), initial);

    let other = JsonStore::open(tmp.path()).unwrap();
    let undo = apply(&other, "default", put("1019", Some("2026-05-02 11:00")));
    assert_eq!(page("default", "zh-Hant").total, 5);
    apply(&store, "default", undo);
    assert_eq!(page("default", "zh-Hant"), initial);

    let reopened = JsonStore::open(tmp.path()).unwrap();
    other
        .import_public_document(
            "default",
            &public_document(vec![record(
                "g5",
                "CardPool_Character",
                "1010",
                "2026-05-05 10:00:00",
            )]),
            "json",
            None,
        )
        .unwrap();
    let updated = page("default", "zh-Hant");
    assert_eq!(updated.total, 5);
    assert_eq!(
        reopened
            .record_page("default", "zh-Hant", &RecordFilter::default())
            .unwrap(),
        updated
    );
}

#[test]
fn user_apply_writes_user_json_and_undo_restores_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, _) = store_with_records(tmp.path());
    assert_eq!(user_json(&store, "default"), None);
    let catalog = store.user_catalog("default", "zh-Hant").unwrap();
    assert_eq!(
        catalog.pools[0].game_from.as_deref(),
        Some("2026-05-01 10:00:00")
    );

    let applied = store
        .user_apply("default", "zh-Hant", &put("1019", Some("2026-05-02 11:00")))
        .unwrap();
    let id = applied.focus.unwrap();

    let written = user_json(&store, "default").unwrap();
    assert_eq!(written["schema_version"], 1);
    assert_eq!(written["manual"][0]["id"], id.as_str());
    assert_eq!(written["manual"][0]["time"], "2026-05-02 11:00:00");
    let list = store
        .list_records("default", "zh-Hant", &RecordFilter::default())
        .unwrap();
    let manual = list
        .records()
        .into_iter()
        .find(|record| record.record_id == id)
        .unwrap();
    assert_eq!(manual.origin, RecordOrigin::Manual);
    assert_eq!(list.total, 5);

    apply(&store, "default", applied.undo);
    assert_eq!(user_json(&store, "default").unwrap()["manual"], json!([]));
    let preview = store
        .user_preview("default", "zh-Hant", &put("1019", None), None)
        .unwrap();
    assert!(!preview.ready);
}

#[test]
fn newer_game_records_add_to_a_set_current_pity() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, _) = store_with_records(tmp.path());
    apply(
        &store,
        "default",
        UserChange::SetCurrentPity {
            pool_kind: LIMITED,
            value: Some(CurrentPity {
                five: 30,
                four: None,
            }),
        },
    );
    let five = || {
        user_json(&store, "default").unwrap()["current_pity"]["monopoly_limited"]["five"].clone()
    };
    assert_eq!(five(), 30);

    let mut records = limited_records();
    records.push(record(
        "g5",
        "CardPool_Character",
        "fork_dustbin",
        "2026-05-05 10:00:00",
    ));
    let newer = public_document(records);
    for _ in 0..2 {
        store
            .import_public_document("default", &newer, "json", None)
            .unwrap();
        assert_eq!(five(), 31);
    }
}

#[test]
fn record_rows_attach_to_the_record_before_them() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, ids) = store_with_records(tmp.path());
    apply(
        &store,
        "default",
        UserChange::Batch {
            changes: vec![
                UserChange::EditGame {
                    record_id: ids[3].clone(),
                    item_id: None,
                    time: None,
                    five_pulls: Some(10),
                },
                UserChange::SetCurrentPity {
                    pool_kind: LIMITED,
                    value: Some(CurrentPity {
                        five: 5,
                        four: None,
                    }),
                },
                UserChange::SetHidden {
                    record_id: ids[2].clone(),
                    hidden: true,
                },
            ],
        },
    );
    let page = |offset, limit| RecordFilter {
        offset: Some(offset),
        limit: Some(limit),
        ..RecordFilter::default()
    };

    assert_eq!(
        row_ids(&store, &page(0, 2)),
        vec!["current:5", "1003", "fork_dustbin"]
    );
    assert_eq!(
        row_ids(&store, &page(2, 2)),
        vec!["fork_dustbin", "gap:8", "1010"]
    );
    let first = store
        .list_records("default", "zh-Hant", &page(0, 2))
        .unwrap();
    assert_eq!(first.total, 4);
    let hidden = first.records()[1];
    assert_eq!(hidden.origin, RecordOrigin::Hidden);
    assert!(!hidden.derived.counts_as_pull);
    assert_eq!(hidden.derived.pull_no_in_pool_kind, None);
    let item_condition = RecordFilter {
        rarities: vec![5],
        ..RecordFilter::default()
    };
    assert_eq!(row_ids(&store, &item_condition), vec!["1003", "1010"]);
    let period = RecordFilter {
        banner_occurrence_ids: vec!["Lottery_Nanali@2026-04".to_string()],
        ..RecordFilter::default()
    };
    assert_eq!(
        row_ids(&store, &period),
        vec!["1003", "fork_dustbin", "fork_dustbin", "gap:8", "1010"]
    );
    let detail = store
        .dashboard_selection_detail(
            "default",
            "zh-Hant",
            &DashboardSelection::PoolKind { pool_kind: LIMITED },
        )
        .unwrap();
    let no_detail = detail
        .pull_rarity_distribution
        .iter()
        .find(|bucket| bucket.key == PullRarityBucketKey::NoDetail)
        .map(|bucket| bucket.count);
    assert_eq!(
        (
            detail.summary.total_pulls,
            no_detail,
            detail.summary.current_pity
        ),
        (1 + 10 + 5, Some(8 + 5), 5)
    );
}

#[test]
fn public_json_round_trip_carries_the_user_section() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, ids) = store_with_records(&tmp.path().join("source"));
    let plain_path = tmp.path().join("plain.json");
    store
        .export_public_json("default", "zh-Hant", &plain_path)
        .unwrap();
    let plain: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&plain_path).unwrap()).unwrap();
    assert!(plain["nte"].get("user").is_none());
    apply(
        &store,
        "default",
        UserChange::Batch {
            changes: vec![
                UserChange::PutManual {
                    record: ManualRecordInput {
                        occurrence_id: Some("Lottery_Xun@2026-05".to_string()),
                        ..input("1052", None)
                    },
                },
                UserChange::EditGame {
                    record_id: ids[1].clone(),
                    item_id: Some("1019".to_string()),
                    time: None,
                    five_pulls: None,
                },
                UserChange::SetHidden {
                    record_id: ids[2].clone(),
                    hidden: true,
                },
            ],
        },
    );
    let path = tmp.path().join("export.json");
    store
        .export_public_json("default", "zh-Hant", &path)
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let exported: serde_json::Value = serde_json::from_str(&text).unwrap();

    assert_eq!(exported["info"]["schema_version"], "2.2");
    let list = exported["nte"]["list"].as_array().unwrap();
    assert_eq!(list.len(), 4);
    assert!(list.iter().all(|record| record["item_id"] != "1019"));
    assert_eq!(exported["nte"]["user"]["manual"][0]["item_id"], "1052");
    assert!(exported["nte"]["user"].get("schema_version").is_none());
    let csv_path = tmp.path().join("export.csv");
    store.export_csv("default", "zh-Hant", &csv_path).unwrap();
    let csv = std::fs::read_to_string(&csv_path).unwrap();
    let mut lines = csv.lines();
    assert!(lines.next().unwrap().ends_with(",來源"));
    let origins = lines
        .map(|line| line.rsplit(',').next().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(origins, ["manual", "game", "hidden", "edited", "game"]);

    let target = JsonStore::open(tmp.path().join("target")).unwrap();
    let first = target
        .import_public_document("default", &text, "json", None)
        .unwrap();
    let again = target
        .import_public_document("default", &text, "json", None)
        .unwrap();
    let counts = |report: &ImportReport| {
        (
            report.manual_added,
            report.manual_matched,
            report.user_entries_added,
        )
    };
    assert_eq!(counts(&first), (1, 0, 2));
    assert_eq!(counts(&again), (0, 0, 0));
    assert_eq!(user_json(&target, "default"), user_json(&store, "default"));

    let mut document: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&plain_path).unwrap()).unwrap();
    document["info"]["schema_version"] = json!("2.1");
    assert!(
        target
            .import_public_document("default", &document.to_string(), "json", None)
            .is_ok()
    );
}

#[test]
fn imported_game_records_keep_nonmatching_manual_times() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    for change in [
        put("fork_dustbin", Some("2026-05-02")),
        put("fork_dustbin", Some("2026-05-03 09:00")),
        put("fork_dustbin", Some("2026-05-05 09:00")),
    ] {
        apply(&store, "default", change);
    }

    let report = store
        .import_public_document("default", &public_document(limited_records()), "json", None)
        .unwrap();

    assert_eq!((report.manual_matched, report.manual_kept), (0, 3));
    let user: UserData = serde_json::from_value(user_json(&store, "default").unwrap()).unwrap();
    assert_eq!(
        user.manual
            .iter()
            .map(|record| record.time.as_deref())
            .collect::<Vec<_>>(),
        vec![
            Some("2026-05-02"),
            Some("2026-05-03 09:00:00"),
            Some("2026-05-05 09:00:00")
        ]
    );
}

#[test]
fn backups_carry_user_json_and_restore_merges_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, ids) = store_with_records(&tmp.path().join("source"));
    apply(&store, "default", put("1052", Some("2026-05-10")));
    let five_pulls = |pulls| UserChange::EditGame {
        record_id: ids[3].clone(),
        item_id: None,
        time: None,
        five_pulls: Some(pulls),
    };
    apply(&store, "default", five_pulls(10));
    let backup_path = tmp.path().join("backup.zip");
    store.create_profile("alt").unwrap();
    apply(&store, "alt", put("1010", Some("2026-05-10")));
    let backup = store.create_data_backup_report(Some(&backup_path)).unwrap();
    assert_eq!(backup.manual_count, 2);
    let backed_up = user_json(&store, "default");

    apply(&store, "default", five_pulls(20));
    apply(&store, "default", put("1052", Some("2026-05-11")));
    let merged = store.restore_data_backup_report(&backup_path).unwrap();
    assert_eq!((merged.manual_added, merged.user_entries_added), (0, 1));

    let user: UserData = serde_json::from_value(user_json(&store, "default").unwrap()).unwrap();
    assert_eq!(user.manual.len(), 2);
    assert_eq!(user.five_pulls[&ids[3]], 10);

    let fresh = JsonStore::open(tmp.path().join("fresh")).unwrap();
    let restored = fresh.restore_data_backup_report(&backup_path).unwrap();
    assert_eq!((restored.profiles_created, restored.manual_added), (1, 2));
    assert_eq!(user_json(&fresh, "default"), backed_up);
}

#[test]
fn deleting_a_profile_removes_its_user_json() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    store.create_profile("alt").unwrap();
    apply(&store, "alt", put("1010", Some("2026-05-10")));
    assert!(user_json(&store, "alt").is_some());

    store.delete_profile("alt").unwrap();

    assert!(!store.root().join("data/profiles/alt").exists());
}

#[test]
fn manual_changes_read_external_edits_and_require_the_disk_schema() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    apply(&store, "default", put("1019", Some("2026-05-02 11:00")));
    let path = tmp.path().join("data/profiles/default/user.json");
    let filter = RecordFilter::default();
    assert_eq!(row_ids(&store, &filter), ["1019"]);
    let text = std::fs::read_to_string(&path).unwrap();
    let edited = text.replace("\"1019\"", "\"1020\"");
    std::fs::write(&path, &edited).unwrap();
    assert_eq!(row_ids(&store, &filter), ["1020"]);

    let mut document: serde_json::Value = serde_json::from_str(&edited).unwrap();
    document["schema_version"] = json!(2);
    std::fs::write(&path, document.to_string()).unwrap();
    let error = store.user_catalog("default", "zh-Hant").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported user schema_version")
    );
    std::fs::remove_file(&path).unwrap();
    assert!(row_ids(&store, &filter).is_empty());
}

#[test]
fn identical_pulls_in_batches_only_merge_the_view_while_the_match_is_unique() {
    let time = "2026-05-02 10:00:20";
    let row = |id| record(id, "CardPool_Character", "fork_dustbin", time);
    let single = public_document(vec![row("a")]);
    let both = public_document(vec![row("a"), row("b")]);
    for split in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let open = || JsonStore::open(tmp.path()).unwrap();
        apply(&open(), "default", put("fork_dustbin", Some(time)));
        let original = user_json(&open(), "default").unwrap();
        let import = |text: &str| {
            let report = open()
                .import_public_document("default", text, "json", None)
                .unwrap();
            assert_eq!(user_json(&open(), "default").unwrap(), original);
            report
        };
        if split {
            assert_eq!(import(&single).manual_matched, 1);
            assert_eq!(row_ids(&open(), &RecordFilter::default()).len(), 1);
        }
        assert_eq!(import(&both).manual_ambiguous, 1);
        assert_eq!(open().profile_record_ids("default").unwrap().len(), 2);
        assert_eq!(row_ids(&open(), &RecordFilter::default()).len(), 3);
        assert_eq!(import(&both).records_inserted, 0);
        assert_eq!(row_ids(&open(), &RecordFilter::default()).len(), 3);
    }
}

#[test]
fn paired_manual_survives_json_zip_and_a_later_ambiguous_capture() {
    let tmp = tempfile::tempdir().unwrap();
    let open = |name: &str| JsonStore::open(tmp.path().join(name)).unwrap();
    let store = open("source");
    let time = "2026-05-02 10:00:20";
    let row = |id| record(id, "CardPool_Character", "fork_dustbin", time);
    apply(&store, "default", put("fork_dustbin", Some(time)));
    let original = user_json(&store, "default").unwrap();
    store
        .import_public_document("default", &public_document(vec![row("a")]), "json", None)
        .unwrap();

    let path = tmp.path().join("paired.json");
    store
        .export_public_json("default", "zh-Hant", &path)
        .unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    let csv = tmp.path().join("paired.csv");
    store.export_csv("default", "zh-Hant", &csv).unwrap();
    assert_eq!(std::fs::read_to_string(csv).unwrap().lines().count(), 2);
    open("json")
        .import_public_document("default", &text, "json", None)
        .unwrap();
    open("zip")
        .restore_data_backup(&store.create_data_backup().unwrap())
        .unwrap();

    for name in ["json", "zip"] {
        let target = open(name);
        assert_eq!(user_json(&target, "default").unwrap(), original);
        assert_eq!(target.profile_record_ids("default").unwrap().len(), 1);
        assert_eq!(row_ids(&target, &RecordFilter::default()).len(), 1);
        let both = public_document(vec![row("a"), row("b")]);
        let data =
            nte_core::parse_public_document(&both, nte_core::bundled_map("zh-Hant").unwrap())
                .unwrap();
        let report = target
            .import_document(
                "default",
                nte_core::RecordInput::Capture(data.records),
                "capture",
                None,
            )
            .unwrap();
        assert_eq!(report.manual_ambiguous, 1);
        assert_eq!(row_ids(&open(name), &RecordFilter::default()).len(), 3);
        assert_eq!(user_json(&open(name), "default").unwrap(), original);
    }
}

#[test]
fn imprecise_manual_time_survives_partial_complete_and_repeated_imports() {
    let game = |id, time| record(id, "CardPool_Character", "fork_dustbin", time);
    let first = game("a", "2026-05-02 10:00:00");
    let second = game("b", "2026-05-02 10:00:50");
    let all = public_document(vec![first.clone(), second.clone()]);
    for time in ["2026-05-02", "2026-05-02 10:00", "2026-05-02 10:00:00"] {
        for partial in [None, Some(&first), Some(&second)] {
            let tmp = tempfile::tempdir().unwrap();
            let open = || JsonStore::open(tmp.path()).unwrap();
            let store = open();
            apply(&store, "default", put("fork_dustbin", Some(time)));
            let before = user_json(&store, "default").unwrap();
            let import = |text: &str| {
                let report = open()
                    .import_public_document("default", text, "json", None)
                    .unwrap();
                assert_eq!(report.manual_matched, 0, "{time} {text}");
                assert_eq!(user_json(&open(), "default").unwrap(), before);
                report
            };
            if let Some(row) = partial {
                assert_eq!(import(&public_document(vec![row.clone()])).manual_kept, 1);
            }
            assert_eq!(import(&all).manual_kept, 1);
            assert_eq!(import(&all).records_inserted, 0);
            assert_eq!(open().profile_record_ids("default").unwrap().len(), 2);
        }
    }
}

#[test]
fn sparse_reimport_never_removes_gap_or_new_manual_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let game = |day| {
        record(
            "a",
            "CardPool_Character",
            "1010",
            &format!("2026-05-0{day} 10:00:00"),
        )
    };
    let text = public_document(vec![game(1), game(3)]);
    let import = || {
        store
            .import_public_document("default", &text, "json", None)
            .unwrap()
    };
    import();
    apply(&store, "default", put("1019", Some("2026-05-02 11:00")));
    apply(&store, "default", put("1010", Some("2026-05-03 10:00")));
    let before = user_json(&store, "default");
    let report = import();
    assert_eq!((report.records_inserted, report.manual_matched), (0, 0));
    assert_eq!(before, user_json(&store, "default"));
}

#[test]
fn date_only_game_time_preserves_more_precise_manual_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    apply(&store, "default", put("1010", Some("2026-05-02 11:00")));
    let before = user_json(&store, "default");
    let text = public_document(vec![record(
        "a",
        "CardPool_Character",
        "1010",
        "2026-05-02",
    )]);
    let report = store
        .import_public_document("default", &text, "json", None)
        .unwrap();
    assert_eq!(report.manual_matched, 0);
    assert_eq!(before, user_json(&store, "default"));
}

#[test]
fn duplicate_edits_follow_the_same_row_after_partial_capture_and_round_trips() {
    let tmp = tempfile::tempdir().unwrap();
    let open = |name: &str| JsonStore::open(tmp.path().join(name)).unwrap();
    let store = open("source");
    let import = |items: &[&str]| {
        let rows = items
            .iter()
            .map(|item| record("a", "CardPool_Character", item, "2026-05-02 10:00:00"))
            .collect();
        store
            .import_public_document("default", &public_document(rows), "json", None)
            .unwrap()
    };
    let a = "1010";
    let b = "fork_dustbin";
    import(&[b, b, a]);
    let id = store.profile_record_ids("default").unwrap()[2].clone();
    let report = import(&[a, a, b, b, b, b, b, b, b, a]);
    assert_eq!((report.records_inserted, report.records_skipped), (7, 3));
    apply(
        &store,
        "default",
        UserChange::EditGame {
            record_id: id.clone(),
            item_id: Some("1003".into()),
            time: None,
            five_pulls: None,
        },
    );
    let ids = store.profile_record_ids("default").unwrap();
    assert_eq!(
        ids.iter().collect::<std::collections::HashSet<_>>().len(),
        10
    );
    let hidden = ids[0].clone();
    apply(
        &store,
        "default",
        UserChange::SetHidden {
            record_id: hidden.clone(),
            hidden: true,
        },
    );
    let check = |target: &JsonStore| {
        let stored =
            std::fs::read(target.root().join("data/profiles/default/records.json")).unwrap();
        let disk: serde_json::Value = serde_json::from_slice(&stored).unwrap();
        let rows = disk["records"].as_array().unwrap();
        let edited = rows.iter().find(|r| r["record_id"] == id).unwrap();
        assert_eq!(edited["source_order"], 2);
        assert_eq!(target.profile_record_ids("default").unwrap(), ids);
        let user = user_json(target, "default").unwrap();
        assert_eq!(user["edits"][&id]["item_id"], "1003");
        assert_eq!(user["hidden"], json!([hidden]));
    };
    check(&store);
    let path = tmp.path().join("export.json");
    store
        .export_public_json("default", "zh-Hant", &path)
        .unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    let backup = store.create_data_backup().unwrap();
    import(&[]);
    check(&store);
    let target = open("json");
    for _ in 0..2 {
        target
            .import_public_document("default", &text, "json", None)
            .unwrap();
        check(&target);
    }
    let target = open("zip");
    target.restore_data_backup(&backup).unwrap();
    check(&target);
}

#[cfg(windows)]
#[test]
fn locked_files_leave_reopenable_imports_and_restores() {
    use std::os::windows::fs::OpenOptionsExt;
    for restore in [false, true] {
        for name in ["records.json", "user.json", "last-run.json"] {
            let tmp = tempfile::tempdir().unwrap();
            let (store, _) = store_with_records(tmp.path());
            apply(&store, "default", put("1019", Some("2026-05-05 10:00:20")));
            let before = user_json(&store, "default");
            let old = store.profile_record_ids("default").unwrap();
            let doc = public_document(vec![record(
                "new",
                "CardPool_Character",
                "1019",
                "2026-05-05 10:00:20",
            )]);
            let source = JsonStore::open(tmp.path().join("source")).unwrap();
            source
                .import_public_document("default", &doc, "json", None)
                .unwrap();
            apply(&source, "default", put("1020", Some("2026-05-08 11:00")));
            let backup = source.create_data_backup().unwrap();
            let path = tmp.path().join("new.json");
            source
                .export_public_json("default", "zh-Hant", &path)
                .unwrap();
            let doc = std::fs::read_to_string(path).unwrap();
            let path = tmp.path().join("data/profiles/default").join(name);
            let lock = std::fs::File::options()
                .read(true)
                .share_mode(1)
                .open(path)
                .unwrap();
            let result = if restore {
                store.restore_data_backup(&backup)
            } else {
                store
                    .import_document_with_backup(
                        "default",
                        nte_core::RecordInput::PublicJson(&doc),
                        "full",
                        None,
                    )
                    .map(|report| {
                        assert_eq!(report.warnings.len(), usize::from(name == "last-run.json"));
                    })
            };
            drop(lock);
            let reopened = JsonStore::open(tmp.path()).unwrap();
            if !restore && name == "last-run.json" {
                result.unwrap();
                assert_eq!(
                    reopened.profile_record_ids("default").unwrap().len(),
                    old.len() + 1
                );
                let manual = user_json(&reopened, "default").unwrap();
                assert_eq!(manual["manual"].as_array().unwrap().len(), 2);
                assert_eq!(manual["manual"][0], before.as_ref().unwrap()["manual"][0]);
            } else {
                assert!(result.is_err(), "{name} restore={restore}");
                assert_eq!(reopened.profile_record_ids("default").unwrap(), old);
                assert_eq!(user_json(&reopened, "default"), before);
            }
        }
    }
}

#[test]
fn invalid_json_names_the_file_and_preserves_the_original() {
    for name in [
        "settings.json",
        "profiles/default/records.json",
        "profiles/default/profile.json",
        "profiles/default/user.json",
        "profiles/default/last-run.json",
    ] {
        let tmp = tempfile::tempdir().unwrap();
        JsonStore::open(tmp.path()).unwrap();
        let path = tmp.path().join("data").join(name);
        std::fs::write(&path, b"{").unwrap();
        let result =
            JsonStore::open(tmp.path()).and_then(|s| s.dashboard_overview("default", "en"));
        let error = result.unwrap_err().to_string();
        assert!(
            error.contains(path.file_name().unwrap().to_str().unwrap()),
            "{error}"
        );
        assert_eq!(std::fs::read(path).unwrap(), b"{");
    }
}

#[cfg(windows)]
#[test]
fn manual_edits_succeed_with_locked_profile_metadata() {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let (store, _) = store_with_records(tmp.path());
    let path = tmp.path().join("data/profiles/default/profile.json");
    let lock = std::fs::File::options()
        .read(true)
        .share_mode(1)
        .open(path)
        .unwrap();
    let undo = apply(&store, "default", put("1019", Some("2026-05-05 10:00")));
    assert_eq!(
        user_json(&store, "default").unwrap()["manual"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    apply(&store, "default", undo);
    drop(lock);
    let reopened = JsonStore::open(tmp.path()).unwrap();
    assert_eq!(
        user_json(&reopened, "default").unwrap()["manual"],
        json!([])
    );
}
