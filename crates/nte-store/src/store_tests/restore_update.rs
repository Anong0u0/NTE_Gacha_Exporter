use super::*;

#[test]
fn restore_backup_rejects_invalid_pool_and_keeps_existing_data() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let keep = record(
        "keep",
        "CardPool_Character",
        "fork_dustbin",
        "2026-01-01 10:00:00",
    );
    let expected_keep_id = expected_record_id(&keep);
    store
        .import_public_document("default", &public_document(vec![keep]), "json", None)
        .unwrap();
    let before_records =
        std::fs::read_to_string(tmp.path().join("data/profiles/default/records.json")).unwrap();
    let backup_path = tmp.path().join("bad.zip");
    write_backup_zip(
        &backup_path,
        &[
            (
                "settings.json",
                json!({
                    "schema_version": 1,
                    "active_profile": "default",
                    "locale": "zh-Hant",
                    "update_channel": "stable",
                    "check_updates_on_startup": false
                })
                .to_string(),
            ),
            (
                "profiles/default/profile.json",
                json!({
                    "schema_version": 1,
                    "name": "default",
                    "created_at": "1",
                    "updated_at": "1"
                })
                .to_string(),
            ),
            (
                "profiles/default/records.json",
                json!({
                    "schema_version": 1,
                    "records": [{
                        "record_id": "bad",
                        "record_type": "monopoly",
                        "time": "2026-01-01 10:00:00",
                        "pool_id": "UnknownPool",
                        "item_id": "fork_dustbin"
                    }]
                })
                .to_string(),
            ),
        ],
    );

    assert!(store.restore_data_backup_report(&backup_path).is_err());
    let after_records =
        std::fs::read_to_string(tmp.path().join("data/profiles/default/records.json")).unwrap();
    assert_eq!(after_records, before_records);
    assert_eq!(
        store.profile_record_ids("default").unwrap(),
        vec![expected_keep_id]
    );
}

fn profile_backup_files(dir: &str, name: &str) -> [(String, String); 2] {
    [
        (
            format!("profiles/{dir}/profile.json"),
            json!({"schema_version": 1, "name": name, "created_at": "1", "updated_at": "1"})
                .to_string(),
        ),
        (
            format!("profiles/{dir}/records.json"),
            json!({"schema_version": 2, "records": []}).to_string(),
        ),
    ]
}

fn write_profiles_backup(path: &std::path::Path, active: &str, profiles: &[(&str, &str)]) {
    let settings = json!({"schema_version": 1, "active_profile": active}).to_string();
    let mut files = vec![("settings.json".to_string(), settings)];
    for (dir, name) in profiles {
        files.extend(profile_backup_files(dir, name));
    }
    let files = files
        .iter()
        .map(|(name, text)| (name.as_str(), text.clone()))
        .collect::<Vec<_>>();
    write_backup_zip(path, &files);
}

#[test]
fn unicode_profiles_survive_backup_and_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let source = JsonStore::open(tmp.path().join("source")).unwrap();
    let longest = longest_profile_name();
    for name in ["玩家 一號✨", "a..b", &longest] {
        source.create_profile(name).unwrap();
    }
    let document = public_document(vec![record(
        "r1",
        "CardPool_Character",
        "1010",
        "2026-01-01 10:00:00",
    )]);
    source
        .import_public_document(&longest, &document, "json", None)
        .unwrap();
    source.set_active_profile("玩家 一號✨").unwrap();
    let backup = source.create_data_backup().unwrap();

    let target = JsonStore::open(tmp.path().join("target")).unwrap();
    let report = target.restore_data_backup_report(&backup.path).unwrap();

    assert_eq!((report.profiles_created, report.profiles_merged), (3, 1));
    assert_eq!(target.settings().unwrap().active_profile, "玩家 一號✨");
    assert_eq!(target.list_profiles().unwrap().len(), 4);
    assert_eq!(target.profile_record_ids(&longest).unwrap().len(), 1);
}

#[test]
fn restore_backup_stores_the_nfc_profile_name() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let path = tmp.path().join("nfd.zip");
    write_profiles_backup(&path, "Cafe\u{301}", &[("Café", "Cafe\u{301}")]);

    store.restore_data_backup_report(&path).unwrap();

    let reopened = JsonStore::open(tmp.path()).unwrap();
    assert_eq!(reopened.settings().unwrap().active_profile, "Café");
    let profiles = reopened.list_profiles().unwrap();
    assert!(profiles.iter().any(|profile| profile.name == "Café"));
}

#[cfg(windows)]
#[test]
fn restore_backup_rejects_names_the_filesystem_cannot_keep_apart() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    store.create_profile("LongerName").unwrap();
    let path = tmp.path().join("names.zip");
    for (first, second) in [("Жук", "жук"), ("ok", "CON"), ("ok", "LONGER~1")] {
        write_profiles_backup(&path, first, &[(first, first), (second, second)]);
        assert!(store.restore_data_backup_report(&path).is_err());
    }
    assert_eq!(
        std::fs::read_dir(tmp.path().join("data/backups"))
            .unwrap()
            .count(),
        0
    );

    let profiles = JsonStore::open(tmp.path())
        .unwrap()
        .list_profiles()
        .unwrap();
    assert_eq!(profiles.len(), 2);
}

#[cfg(windows)]
#[test]
fn restore_backup_maps_active_profile_to_existing_profile_casing() {
    let tmp = tempfile::tempdir().unwrap();
    let source = JsonStore::open(tmp.path().join("source")).unwrap();
    source.create_profile("жук").unwrap();
    source.set_active_profile("жук").unwrap();
    source
        .import_public_document(
            "жук",
            &public_document(vec![record(
                "r1",
                "CardPool_Character",
                "fork_dustbin",
                "2026-01-01 10:00:00",
            )]),
            "json",
            None,
        )
        .unwrap();
    let backup_path = tmp.path().join("case.zip");
    source.create_data_backup_at(&backup_path).unwrap();

    let target = JsonStore::open(tmp.path().join("target")).unwrap();
    target.create_profile("Жук").unwrap();
    target.restore_data_backup_report(&backup_path).unwrap();

    assert_eq!(target.settings().unwrap().active_profile, "Жук");
    assert_eq!(
        target.profile_record_ids("Жук").unwrap(),
        vec![expected_record_id_for(
            "CardPool_Character",
            "fork_dustbin",
            "2026-01-01 10:00:00"
        )]
    );
}

#[test]
fn restore_backup_normalizes_unsupported_ui_locale() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let backup_path = tmp.path().join("unsupported-ui-locale.zip");
    write_backup_zip(
        &backup_path,
        &[
            (
                "settings.json",
                json!({
                    "schema_version": 1,
                    "active_profile": "default",
                    "locale": "en",
                    "ui_locale": "ja",
                    "update_channel": "stable",
                    "check_updates_on_startup": false
                })
                .to_string(),
            ),
            (
                "profiles/default/profile.json",
                json!({
                    "schema_version": 1,
                    "name": "default",
                    "created_at": "1",
                    "updated_at": "1"
                })
                .to_string(),
            ),
            (
                "profiles/default/records.json",
                json!({
                    "schema_version": 1,
                    "records": []
                })
                .to_string(),
            ),
        ],
    );

    let report = store.restore_data_backup_report(&backup_path).unwrap();

    assert!(report.settings_restored);
    assert_eq!(store.settings().unwrap().ui_locale, "en");
}

#[test]
fn restore_backup_rejects_unsafe_zip_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let backup_path = tmp.path().join("unsafe.zip");
    write_backup_zip(
        &backup_path,
        &[(
            "../settings.json",
            json!({
                "schema_version": 1,
                "active_profile": "default",
                "locale": "zh-Hant",
                "update_channel": "stable",
                "check_updates_on_startup": false
            })
            .to_string(),
        )],
    );

    assert!(store.restore_data_backup_report(&backup_path).is_err());
}

#[test]
fn full_update_import_creates_backup_and_restores_on_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let original = public_document(vec![record(
        "r1",
        "CardPool_Character",
        "fork_dustbin",
        "2026-01-01 10:00:00",
    )]);
    store
        .import_public_document("default", &original, "json", None)
        .unwrap();
    let before =
        std::fs::read_to_string(tmp.path().join("data/profiles/default/records.json")).unwrap();
    let bad = public_document(vec![record(
        "bad",
        "UnknownPool",
        "fork_dustbin",
        "2026-01-01 10:01:00",
    )]);

    assert!(
        store
            .import_document_with_backup(
                "default",
                nte_core::RecordInput::PublicJson(&bad),
                "auto_page_full",
                None
            )
            .is_err()
    );

    let after =
        std::fs::read_to_string(tmp.path().join("data/profiles/default/records.json")).unwrap();
    let backups = std::fs::read_dir(tmp.path().join("data/backups"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "zip"))
        .count();

    assert_eq!(after, before);
    assert_eq!(backups, 1);
}

#[test]
fn full_update_import_prunes_generated_backups_after_success() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let old_backup = tmp
        .path()
        .join("data/backups/backup-0000000000-000000000-0.zip");
    std::fs::write(&old_backup, b"old").unwrap();
    let document = public_document(vec![record(
        "r1",
        "CardPool_Character",
        "fork_dustbin",
        "2026-01-01 10:00:00",
    )]);

    store
        .import_document_with_backup(
            "default",
            nte_core::RecordInput::PublicJson(&document),
            "auto_page_full",
            None,
        )
        .unwrap();

    let backups = std::fs::read_dir(tmp.path().join("data/backups"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "zip"))
        .count();

    assert!(!old_backup.exists());
    assert_eq!(backups, 1);
}

#[test]
fn full_update_import_merges_partial_records_without_replacing_existing_data() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let existing = public_document(vec![record(
        "r1",
        "CardPool_Character",
        "fork_dustbin",
        "2026-01-01 10:00:00",
    )]);
    store
        .import_public_document("default", &existing, "json", None)
        .unwrap();
    let partial = public_document(vec![
        record(
            "r1",
            "CardPool_Character",
            "fork_dustbin",
            "2026-01-01 10:00:00",
        ),
        record(
            "r2",
            "CardPool_Character",
            "fork_dustbin",
            "2026-01-01 10:01:00",
        ),
    ]);

    let report = store
        .import_document_with_backup(
            "default",
            nte_core::RecordInput::PublicJson(&partial),
            "auto_page_full",
            None,
        )
        .unwrap();
    let records = store
        .list_records("default", "zh-Hant", &RecordFilter::default())
        .unwrap();

    assert_eq!(report.records_inserted, 1);
    assert_eq!(report.records_skipped, 1);
    assert_eq!(records.total, 2);
}
