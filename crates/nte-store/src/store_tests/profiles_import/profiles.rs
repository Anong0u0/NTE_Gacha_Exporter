fn data_entries(root: &std::path::Path) -> Vec<String> {
    let mut names = std::fs::read_dir(root.join("data"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn profile_names_accept_unicode_and_are_stored_in_nfc() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let longest = longest_profile_name();

    for (input, stored) in [
        (" 玩家 一號✨ ", "玩家 一號✨"),
        ("Cafe\u{301}", "Café"),
        ("a..b", "a..b"),
        ("5月~", "5月~"),
        (longest.as_str(), longest.as_str()),
    ] {
        assert_eq!(store.create_profile(input).unwrap().name, stored);
        assert!(matches!(
            store.create_profile(input),
            Err(GuiError::ProfileAlreadyExists(name)) if name == stored
        ));
    }
    assert_eq!(store.rename_profile("Café", "Cafe\u{301}").unwrap().name, "Café");
    store.set_active_profile("Cafe\u{301}").unwrap();

    let reopened = JsonStore::open(tmp.path()).unwrap();
    assert_eq!(reopened.settings().unwrap().active_profile, "Café");
    assert_eq!(reopened.list_profiles().unwrap().len(), 6);
}

#[test]
fn unusable_profile_names_leave_the_store_unchanged() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let before = data_entries(tmp.path());
    let too_long = longest_profile_name() + "名";
    let mut names = vec!["", " ", "..", "../bad", "bad/name", "LONGER~1", &too_long];
    if cfg!(windows) {
        names.extend([
            "CON", "NUL", "nul.txt", "CONIN$", "CON .txt", "COM1 .txt", "LPT1 .txt", "a*b", "ab:c", "C:x", "a\\b",
            "name.", "...", ". .", "name .",
        ]);
    }

    for name in names {
        for result in [
            store.create_profile(name),
            store.rename_profile("default", name),
        ] {
            assert!(
                matches!(result, Err(GuiError::InvalidProfileName(_))),
                "{name:?}: {result:?}"
            );
        }
    }
    assert_eq!(data_entries(tmp.path()), before);
    let profiles = JsonStore::open(tmp.path()).unwrap().list_profiles().unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].name, "default");
}

#[test]
fn profile_rename_updates_files_and_active_settings() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    store.create_profile("Player_1").unwrap();
    store.set_active_profile("Player_1").unwrap();

    let renamed = store.rename_profile("Player_1", "Player_2").unwrap();
    let settings = store.settings().unwrap();
    let profiles = store.list_profiles().unwrap();

    assert_eq!(renamed.name, "Player_2");
    assert!(renamed.active);
    assert_eq!(settings.active_profile, "Player_2");
    assert!(
        !tmp.path()
            .join("data/profiles/Player_1/profile.json")
            .exists()
    );
    assert!(
        tmp.path()
            .join("data/profiles/Player_2/profile.json")
            .exists()
    );
    assert!(profiles.iter().any(|profile| profile.name == "Player_2"));
    assert!(!profiles.iter().any(|profile| profile.name == "Player_1"));
}

#[test]
fn profile_rename_can_change_only_the_case() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    store.create_profile("Жук").unwrap();
    store.set_active_profile("Жук").unwrap();

    assert_eq!(store.rename_profile("Жук", "жук").unwrap().name, "жук");

    let names = store.list_profiles().unwrap();
    let names = names.iter().map(|profile| profile.name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["default", "жук"]);
    assert_eq!(store.settings().unwrap().active_profile, "жук");
}

#[test]
fn a_name_taken_by_another_file_leaves_the_store_usable() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    std::fs::write(tmp.path().join("data/profiles/desktop.ini"), "").unwrap();

    assert!(store.create_profile("desktop.ini").is_err());
    assert!(store.rename_profile("default", "desktop.ini").is_err());

    let profiles = JsonStore::open(tmp.path()).unwrap().list_profiles().unwrap();
    assert_eq!(profiles.len(), 1);
}

#[cfg(windows)]
#[test]
fn names_that_share_a_directory_keep_the_existing_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    store.create_profile("Жук").unwrap();
    let document = public_document(vec![record(
        "r1",
        "CardPool_Character",
        "1010",
        "2026-01-01 10:00:00",
    )]);
    store
        .import_public_document("Жук", &document, "json", None)
        .unwrap();

    for result in [
        store.create_profile("жук"),
        store.rename_profile("default", "жук"),
    ] {
        assert!(matches!(
            result,
            Err(GuiError::ProfileAlreadyExists(name)) if name == "Жук"
        ));
    }
    let names = store.list_profiles().unwrap();
    let names = names.iter().map(|profile| profile.name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["default", "Жук"]);
    assert_eq!(store.profile_record_ids("Жук").unwrap().len(), 1);
}

#[test]
fn profile_delete_active_switches_to_remaining_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    store.create_profile("Player_1").unwrap();
    store.set_active_profile("Player_1").unwrap();

    let settings = store.delete_profile("Player_1").unwrap();
    let profiles = store.list_profiles().unwrap();

    assert_eq!(settings.active_profile, "default");
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].name, "default");
    assert!(
        !tmp.path()
            .join("data/profiles/Player_1/profile.json")
            .exists()
    );
}

#[test]
fn deleted_default_profile_is_not_recreated_on_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    {
        let store = JsonStore::open(tmp.path()).unwrap();
        store.create_profile("Player_1").unwrap();
        store.set_active_profile("Player_1").unwrap();
        store.delete_profile("default").unwrap();
    }

    let store = JsonStore::open(tmp.path()).unwrap();
    let profiles = store.list_profiles().unwrap();

    assert_eq!(store.settings().unwrap().active_profile, "Player_1");
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].name, "Player_1");
    assert!(profiles[0].active);
    assert!(!tmp.path().join("data/profiles/default").exists());
}

#[test]
fn profile_delete_rejects_last_profile_and_unknown_files() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();

    assert!(store.delete_profile("default").is_err());

    store.create_profile("Player_1").unwrap();
    std::fs::write(tmp.path().join("data/profiles/Player_1/extra.json"), "{}").unwrap();
    assert!(store.delete_profile("Player_1").is_err());
    assert!(
        tmp.path()
            .join("data/profiles/Player_1/profile.json")
            .exists()
    );
    assert!(
        tmp.path()
            .join("data/profiles/Player_1/extra.json")
            .exists()
    );
}

#[test]
fn profile_reads_observe_same_size_external_edits_and_deletion() {
    let tmp = tempfile::tempdir().unwrap();
    let store = JsonStore::open(tmp.path()).unwrap();
    let document = public_document(vec![record(
        "r1",
        "CardPool_Character",
        "fork_dustbin",
        "2026-01-01 10:00:00",
    )]);
    store
        .import_public_document("default", &document, "json", None)
        .unwrap();
    let path = tmp.path().join("data/profiles/default/records.json");
    let [id] = <[String; 1]>::try_from(store.profile_record_ids("default").unwrap()).unwrap();
    let position = |id: &str| {
        store.record_position("default", "en", &RecordFilter::default(), id).unwrap()
    };
    assert_eq!(position(&id), Some(0));
    let source = std::fs::read_to_string(&path).unwrap();
    let modified = path.metadata().unwrap().modified().unwrap();
    let replacement = "a".repeat(id.len());
    std::fs::write(&path, source.replace(&id, &replacement)).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    assert_eq!(position(&replacement), Some(0));
    assert_eq!(position(&id), None);
    assert_eq!(store.profile_record_ids("default").unwrap(), [replacement]);
    std::fs::remove_file(path).unwrap();
    assert_eq!(position(&id), None);
    assert!(store.profile_record_ids("default").unwrap().is_empty());
}
