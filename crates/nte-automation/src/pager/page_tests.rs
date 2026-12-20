#[test]
fn repeated_page_samples_respect_pixels_and_known_total() {
    let options = AutoPageOptions::new(42, Arc::new(AtomicBool::new(false)));
    let mut pager = control_test_pager(options);
    let page = nte_image::decode_png(include_bytes!(
        "../../tests/fixtures/page_numbers/page_02_of_49.png"
    ))
    .unwrap();
    let blank = image::RgbaImage::new(page.width(), page.height());
    let first = pager
        .read_sample(page.clone(), PageReadConstraint::default())
        .unwrap();
    assert_eq!(first.current.confident_value(), Some(2));
    assert_eq!(
        pager
            .read_sample(page.clone(), PageReadConstraint::default())
            .unwrap(),
        first
    );
    let known = PageReadConstraint {
        known_total: Some(49),
    };
    pager.read_sample(page, known).unwrap();
    assert_eq!(
        pager.diagnostics.ocr.as_ref().unwrap().known_total,
        Some(49)
    );
    let changed = pager.read_sample(blank, known).unwrap();
    assert_eq!(changed.current.state, ObservationState::Missing);
}

fn control_test_pager(options: AutoPageOptions) -> AutoPager {
    let profile = AutomationProfile::default();
    let window = GameWindow {
        hwnd: 0,
        pid: options.pid,
        class_name: "test".to_string(),
        title: "test".to_string(),
        client_rect: crate::window::ClientRect {
            left: 0,
            top: 0,
            right: profile.base_client_size.width as i32,
            bottom: profile.base_client_size.height as i32,
        },
    };
    let capture = WindowCaptureClient::new(window.hwnd);
    let matcher = ImageTemplateMatcher::new(profile.templates);
    AutoPager {
        options,
        window,
        points: profile.points,
        rects: profile.rects,
        workflow: profile.workflow,
        capture,
        page_reader: PageNumberReader::default(),
        last_sample: None,
        matcher,
        tooltip: AutomationTooltip::new(false),
        started_at: Instant::now(),
        diagnostics: AutoPageDiagnostics::default(),
        completed_pools: Vec::new(),
        skipped_pools: Vec::new(),
        visited_pages_by_pool: BTreeMap::new(),
        last_page_by_pool: BTreeMap::new(),
    }
}

#[test]
fn stable_page_total_requires_consecutive_valid_samples() {
    let mut total = StablePageTotal::default();
    total.observe(Some(191), 1);
    assert_eq!(total.confirmed(), None);
    total.observe(Some(191), 1);
    assert_eq!(total.confirmed(), Some(191));

    total.observe(Some(190), 1);
    assert_eq!(total.confirmed(), None);
    total.observe(None, 1);
    total.observe(Some(191), 1);
    assert_eq!(total.confirmed(), None);
    total.observe(Some(55), 56);
    assert_eq!(total.confirmed(), None);
}

#[test]
fn advancing_page_preserves_authoritative_total() {
    for total in [None, Some(191)] {
        let previous = PageCursor {
            current: 55,
            total,
            fingerprint: fingerprint(&[0], &[0]),
        };

        let next = previous.advance(56, fingerprint(&[1], &[0]));

        assert_eq!(next.current, 56);
        assert_eq!(next.total, total);
    }
}

#[test]
fn unchanged_fingerprint_never_confirms_transition() {
    let baseline = fingerprint(&[0, 0, 0, 0], &[0, 0, 0, 0]);
    let mut tracker = PageTransitionTracker::new();

    assert_eq!(
        tracker.observe(&baseline, &baseline),
        PageTransitionProgress::Waiting
    );
    assert_eq!(
        tracker.observe(&baseline, &baseline),
        PageTransitionProgress::Waiting
    );
    assert_eq!(tracker.finish(), PageTransitionTerminal::Unchanged);
}

#[test]
fn changed_fingerprint_requires_two_consecutive_stable_samples() {
    let baseline = fingerprint(&[0, 0, 0, 0], &[0, 0, 0, 0]);
    let changed = fingerprint(&[1, 1, 0, 0], &[0, 0, 0, 0]);
    let mut tracker = PageTransitionTracker::new();

    assert_eq!(
        tracker.observe(&baseline, &changed),
        PageTransitionProgress::Candidate
    );
    assert_eq!(
        tracker.observe(&baseline, &changed),
        PageTransitionProgress::Confirmed
    );
}

#[test]
fn animation_frame_breaks_changed_stability_and_disables_retry() {
    let baseline = fingerprint(&[0, 0, 0, 0], &[0, 0, 0, 0]);
    let changed = fingerprint(&[1, 1, 0, 0], &[0, 0, 0, 0]);
    let animation = fingerprint(&[1, 0, 1, 0], &[1, 0, 0, 0]);
    let mut tracker = PageTransitionTracker::new();

    assert_eq!(
        tracker.observe(&baseline, &changed),
        PageTransitionProgress::Candidate
    );
    assert_eq!(
        tracker.observe(&baseline, &animation),
        PageTransitionProgress::Waiting
    );
    assert_eq!(
        tracker.observe(&baseline, &changed),
        PageTransitionProgress::Candidate
    );
    assert_eq!(tracker.finish(), PageTransitionTerminal::Indeterminate);
    assert_eq!(
        tracker.observe(&baseline, &changed),
        PageTransitionProgress::Confirmed
    );
}

#[test]
fn suffix_change_never_confirms_page_transition() {
    let baseline = fingerprint(&[0, 0, 0, 0], &[0, 0, 0, 0]);
    let wrong_suffix = fingerprint(&[1, 1, 0, 0], &[1, 0, 0, 0]);
    let mut tracker = PageTransitionTracker::new();

    assert_eq!(
        tracker.observe(&baseline, &wrong_suffix),
        PageTransitionProgress::Waiting
    );
    assert_eq!(
        tracker.observe(&baseline, &wrong_suffix),
        PageTransitionProgress::Waiting
    );

    assert_eq!(tracker.finish(), PageTransitionTerminal::Indeterminate);
}

#[test]
fn missing_fingerprint_disables_click_retry() {
    let baseline = fingerprint(&[0, 0, 0, 0], &[0, 0, 0, 0]);
    let changed = fingerprint(&[1, 1, 0, 0], &[0, 0, 0, 0]);
    let mut tracker = PageTransitionTracker::new();

    assert_eq!(
        tracker.observe(&baseline, &changed),
        PageTransitionProgress::Candidate
    );
    tracker.observe_missing();
    assert_eq!(
        tracker.observe(&baseline, &changed),
        PageTransitionProgress::Candidate
    );

    assert_eq!(tracker.finish(), PageTransitionTerminal::Indeterminate);
}

#[test]
fn ocr_validation_never_supplies_navigation_state() {
    let expected = page_observation(
        56,
        191,
        ObservationState::Confident,
        ObservationState::Confident,
    );
    let wrong_current = page_observation(
        88,
        191,
        ObservationState::Confident,
        ObservationState::Confident,
    );
    let impossible_total = page_observation(
        56,
        50,
        ObservationState::Confident,
        ObservationState::Confident,
    );
    let ambiguous_current = page_observation(
        56,
        191,
        ObservationState::Ambiguous,
        ObservationState::Confident,
    );
    let ambiguous_total = page_observation(
        56,
        191,
        ObservationState::Confident,
        ObservationState::Ambiguous,
    );

    assert_eq!(
        page_ocr_validation(&expected, 56, Some(191)),
        PageOcrValidation::Matches
    );
    assert_eq!(
        page_ocr_validation(&wrong_current, 56, Some(191)),
        PageOcrValidation::Mismatch
    );
    assert_eq!(
        page_ocr_validation(&impossible_total, 56, None),
        PageOcrValidation::Mismatch
    );
    assert_eq!(
        page_ocr_validation(&expected, 56, Some(190)),
        PageOcrValidation::Mismatch
    );
    assert_eq!(
        page_ocr_validation(&ambiguous_current, 56, Some(191)),
        PageOcrValidation::Ambiguous
    );
    assert_eq!(
        page_ocr_validation(&ambiguous_total, 56, Some(191)),
        PageOcrValidation::Ambiguous
    );
}

fn fingerprint(current: &[u8], suffix: &[u8]) -> PageFingerprint {
    PageFingerprint {
        current_mask: current.to_vec(),
        suffix_mask: suffix.to_vec(),
    }
}

fn page_observation(
    current: u32,
    total: u32,
    current_state: ObservationState,
    total_state: ObservationState,
) -> PageObservation {
    PageObservation {
        slash: ObservationState::Confident,
        current: NumberObservation {
            state: current_state,
            candidates: vec![NumberCandidate {
                value: current,
                score: 0.9,
            }],
        },
        total: NumberObservation {
            state: total_state,
            candidates: vec![NumberCandidate {
                value: total,
                score: 0.9,
            }],
        },
        fingerprint: Some(fingerprint(&[0], &[0])),
    }
}
