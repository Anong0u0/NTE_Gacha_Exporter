fn capture_status_with_merge(
    state: &AppState,
    session_id: &str,
) -> Result<CaptureStatus, ApiError> {
    let session = capture_runtime_session(state, session_id)?;
    let status = {
        // Serialize stop/poll imports, consuming the document before cloning the small UI status.
        let mut captures = state
            .captures
            .lock()
            .map_err(|_| api_error_message("capture_lock_poisoned", "capture lock poisoned"))?;
        let mut status = session
            .status
            .lock()
            .map_err(|_| api_error_message("capture_lock_poisoned", "capture lock poisoned"))?;
        if capture_state_can_merge(&status.state)
            && status.pending_records.is_some()
            && let Some(meta) = captures.get_mut(session_id)
            && let Err(error) = with_store(state, |store| {
                merge_capture_document_with_store(store, &mut status, meta)
            })
        {
            apply_capture_import_failure(&mut status, &error);
        }
        status.clone()
    };
    cleanup_terminal_capture_session(state, session_id, &session, &status)?;
    Ok(status)
}

fn apply_capture_import_failure(status: &mut CaptureStatus, error: &ApiError) {
    status.state = crate::lifecycle::STATE_FAILED.to_string();
    status.updated_at = now_seconds();
    status.latest_records.clear();
    status.error = Some(runtime_error("capture_import_failed", error.message().to_string()));
    status.pending_records = None;
    status.import_report = None;
}

fn capture_state_can_merge(state: &str) -> bool {
    matches!(
        state,
        crate::lifecycle::STATE_COMPLETED | crate::lifecycle::STATE_PARTIAL
    )
}

fn capture_runtime_session(
    state: &AppState,
    session_id: &str,
) -> Result<Arc<CaptureRuntimeSession>, ApiError> {
    state
        .capture_sessions
        .lock()
        .map_err(|_| api_error_message("capture_lock_poisoned", "capture lock poisoned"))?
        .get(session_id)
        .cloned()
        .ok_or_else(|| api_error_message("capture_not_found", "capture session not found"))
}

fn merge_capture_document_with_store(
    store: &nte_store::JsonStore,
    status: &mut CaptureStatus,
    meta: &mut CaptureSessionMeta,
) -> Result<(), nte_core::GuiError> {
    if let Some(report) = &meta.import_report {
        status.import_report = Some(report.clone());
        return Ok(());
    }
    let Some(records) = status.pending_records.take() else {
        return Ok(());
    };
    let import = if meta.full_update {
        nte_store::JsonStore::import_document_with_backup
    } else {
        nte_store::JsonStore::import_document
    };
    let mut report = import(
        store,
        &meta.profile_name,
        nte_core::RecordInput::Capture(records),
        &meta.source_kind,
        meta.source_path.as_deref(),
    )?;
    if meta.source_path.is_some()
        && let Err(error) = store.cleanup_generated_raw_runs_keep_latest()
    {
        report.warnings.push(format!("raw capture cleanup: {error}"));
    }
    meta.import_report = Some(report.clone());
    status.import_report = Some(report);
    Ok(())
}

fn cleanup_terminal_capture_session(
    state: &AppState,
    session_id: &str,
    session: &CaptureRuntimeSession,
    status: &CaptureStatus,
) -> Result<(), ApiError> {
    if !capture_status_is_terminal(status) {
        return Ok(());
    }
    let _ = try_join_finished_capture_thread(session);
    let mut sessions = state
        .capture_sessions
        .lock()
        .map_err(|_| api_error_message("capture_lock_poisoned", "capture lock poisoned"))?;
    let mut captures = state
        .captures
        .lock()
        .map_err(|_| api_error_message("capture_lock_poisoned", "capture lock poisoned"))?;
    prune_capture_session_maps(&mut sessions, &mut captures, session_id, now_seconds());
    Ok(())
}

fn prune_capture_session_maps(
    sessions: &mut HashMap<String, Arc<CaptureRuntimeSession>>,
    captures: &mut HashMap<String, CaptureSessionMeta>,
    preserve_session_id: &str,
    now: f64,
) {
    for session in sessions.values() {
        let is_terminal = session
            .status
            .lock()
            .map(|status| capture_status_is_terminal(&status))
            .unwrap_or(false);
        if is_terminal {
            let _ = try_join_finished_capture_thread(session);
        }
    }

    let removable = sessions
        .iter()
        .filter_map(|(session_id, session)| {
            if session_id == preserve_session_id || !capture_handle_joined(session) {
                return None;
            }
            let status = session.status.lock().ok()?;
            capture_status_is_terminal(&status).then(|| (session_id.clone(), status.updated_at))
        })
        .collect::<Vec<_>>();

    let mut to_remove = BTreeSet::new();
    for (session_id, updated_at) in &removable {
        if now - *updated_at >= CAPTURE_SESSION_RETENTION_SECONDS {
            to_remove.insert(session_id.clone());
        }
    }

    let recent = removable
        .into_iter()
        .filter(|(session_id, _)| !to_remove.contains(session_id))
        .collect::<Vec<_>>();
    if recent.len() > CAPTURE_TERMINAL_SESSION_LIMIT {
        let extra = recent.len() - CAPTURE_TERMINAL_SESSION_LIMIT;
        let mut recent = recent;
        recent.sort_by(|left, right| {
            left.1
                .total_cmp(&right.1)
                .then_with(|| left.0.cmp(&right.0))
        });
        for (session_id, _) in recent.into_iter().take(extra) {
            to_remove.insert(session_id);
        }
    }

    for session_id in to_remove {
        sessions.remove(&session_id);
        captures.remove(&session_id);
    }
}

fn capture_status_is_terminal(status: &CaptureStatus) -> bool {
    crate::lifecycle::is_terminal_state(&status.state)
}

fn capture_handle_joined(session: &CaptureRuntimeSession) -> bool {
    crate::lifecycle::handle_joined(&session.handle)
}

fn try_join_finished_capture_thread(session: &CaptureRuntimeSession) -> bool {
    crate::lifecycle::try_join_finished_thread(&session.handle)
}
