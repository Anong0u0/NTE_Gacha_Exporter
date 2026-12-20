#[test]
fn capture_raw_output_path_uses_generated_run_jsonl() {
    let tmp = tempfile::tempdir().unwrap();
    let store = nte_store::JsonStore::open(tmp.path()).unwrap();

    let paths = (0..3)
        .map(|_| capture_raw_output_path(&store))
        .collect::<Vec<_>>();

    assert_eq!(paths.len(), 3);
    assert!(paths.iter().all(|path| {
        let path = Path::new(path);
        path.parent()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            == Some("runs")
            && path
                .parent()
                .and_then(Path::parent)
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                == Some("data")
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("raw-") && name.ends_with(".jsonl"))
    }));
    assert_eq!(
        paths.iter().collect::<std::collections::BTreeSet<_>>().len(),
        paths.len()
    );
}

#[test]
fn capture_preview_keeps_the_latest_ten_public_records() {
    let rows = (0..12)
        .map(|i| parsed_row("CardPool_NewRole", i))
        .collect::<Vec<_>>();
    let import = build_capture_import(&rows, "en", LATEST_RECORDS).unwrap();
    let document = nte_capture::build_capture_document(&rows, "en").unwrap();
    let expected = document["nte"]["list"].as_array().unwrap();
    assert_eq!(
        import.latest,
        expected.iter().rev().take(10).cloned().collect::<Vec<_>>()
    );
    assert!(
        build_capture_import(&[], "en", LATEST_RECORDS)
            .unwrap()
            .latest
            .is_empty()
    );
}

#[test]
fn capture_pool_uses_auto_page_workflow_pool_keys() {
    assert_eq!(
        capture_pool("monopoly", Some("CardPool_Character")),
        Some("limited")
    );
    assert_eq!(
        capture_pool("monopoly", Some("CardPool_NewRole")),
        Some("standard")
    );
    assert_eq!(capture_pool("fork", Some("ForkLottery_AnHunQu")), Some("fork"));
    assert_eq!(capture_pool("monopoly", Some("CardPool_Weapon")), None);
}
