#[test]
fn auto_page_coordinator_replaces_page_counts_from_full_snapshot() {
    let coordinator = AutoPageCoordinator::new(true, Vec::new());
    coordinator.add_progress(
        &progress_with_rows(&[
            parsed_row("CardPool_NewRole", 0),
            parsed_row("CardPool_NewRole", 1),
        ]),
        None,
    );
    coordinator.add_progress(
        &progress_with_rows(&[parsed_row("CardPool_NewRole", 0)]),
        None,
    );

    assert_eq!(coordinator.counts().get("standard"), Some(&1));
}

#[test]
fn capture_drain_does_not_require_skipped_pool_pages() {
    let status = test_status("drain-skipped", "running", 1.0);
    let runtime = test_session(status);
    let coordinator = Arc::new(AutoPageCoordinator::new(false, Vec::new()));
    let mut visited = BTreeMap::new();
    visited.insert("standard".to_string(), 10);
    let mut last = BTreeMap::new();
    last.insert("standard".to_string(), 10);
    let auto_result = AutoPageRunResult {
        outcome: AutoPageOutcome::Completed,
        message: "auto page completed".to_string(),
        reason: None,
        completed_pools: Vec::new(),
        skipped_pools: vec!["standard".to_string()],
        visited_pages_by_pool: visited,
        last_page_by_pool: last,
        diagnostics: AutoPageDiagnostics::default(),
    };

    assert!(
        wait_for_capture_drain(
            &runtime,
            &coordinator,
            &auto_result,
            &runtime.stop,
            &Arc::new(AtomicBool::new(false)),
        )
        .is_none()
    );
}

#[test]
fn progress_keeps_ten_previews_and_applies_only_page_changes() {
    let rows = (0..13)
        .map(|index| parsed_row("CardPool_NewRole", index))
        .collect::<Vec<_>>();
    let mut state = LiveProgressState::new("en");
    let coordinator = AutoPageCoordinator::new(false, vec!["known".to_string()]);
    let mut progress = progress_with_rows(&rows[..8]);
    let first = state.apply(&progress, Some(&coordinator));
    assert_eq!(first.records_count, 8);
    assert_eq!(coordinator.counts()["standard"], 8);
    progress.rows = CaptureRows::Append(&rows[8..]);
    progress.new_rows = &rows[8..];
    progress.row_count = rows.len();
    let update = state.apply(&progress, Some(&coordinator));
    assert_eq!(update.records_count, 13);
    let mut builder = CaptureRecordBuilder::new("en").unwrap();
    let expected = rows
        .iter()
        .map(|row| builder.build_record(row).value)
        .collect::<Vec<_>>();
    let previews = expected
        .iter()
        .rev()
        .take(10)
        .map(|record| Arc::new(preview_record(record.clone())))
        .collect::<Vec<_>>();
    assert_eq!(update.latest.unwrap(), previews);
    assert_eq!(state.latest.len(), 10);
    for (snapshot, record) in state
        .automation_snapshot(CaptureRows::Replace(&rows))
        .zip(&expected)
    {
        assert_eq!(
            nte_core::stable_record_id_from_key(&snapshot.record_key, 0),
            record["record_id"]
        );
    }
    progress.rows = CaptureRows::Unchanged;
    progress.new_rows = &[];
    let idle = state.apply(&progress, Some(&coordinator));
    assert!(idle.latest.is_none());
    assert_eq!(idle.records_count, 13);
    assert_eq!(coordinator.counts()["standard"], 13);

    progress.rows = CaptureRows::Replace(&rows[..1]);
    progress.row_count = 1;
    state.apply(&progress, Some(&coordinator));
    assert_eq!(coordinator.counts()["standard"], 1);
}
