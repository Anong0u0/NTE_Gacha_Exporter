use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nte_automation::{
    AUTO_PAGE_INCREMENTAL_DUPLICATE_RECORD_THRESHOLD, AutoPageControlContext,
    AutoPageControlDecision, AutoPageDiagnostics, AutoPageOptions as AutomationOptions,
    AutoPageOutcome, AutoPageResult as AutoPageRunResult, AutoPageStatus as AutomationStatus,
    run_auto_page,
};
use nte_capture::{
    CaptureAttemptSummary, CaptureBackend, CaptureImport, CaptureOptions, CaptureRecordBuilder,
    CaptureRows, CaptureStrategy, CaptureStrategyKind, CaptureStrategyReason, CaptureTarget,
    build_capture_import, candidate_ports, capture_live, detect_pppoe, find_process_pid,
};
use nte_core::{ImportReport, SettingsPatch, load_map};
use nte_store::load_locale_or_settings;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State, Wry};

use crate::admin::admin_relaunch_required;
use crate::error::{ApiError, RuntimeError, api_error, api_error_message};
use crate::state::{AppState, new_session_id, now_seconds, portable_root, with_store};
use crate::window_commands::wake_main_window;

const CAPTURE_DRAIN_TIMEOUT: Duration = Duration::from_secs(20);
const CAPTURE_DRAIN_POLL_INTERVAL: Duration = Duration::from_millis(100);
const CAPTURE_SESSION_RETENTION_SECONDS: f64 = 30.0 * 60.0;
const CAPTURE_TERMINAL_SESSION_LIMIT: usize = 20;
const AUTO_PAGE_CAPTURE_WINDOW_PAGES: u32 = 6;
const AUTO_PAGE_PAGE_RECORD_MIN_WAIT_MS: u64 = 300;
const AUTO_PAGE_MAX_PAGE_RECORD_MIN_WAIT_MS: u64 = 1500;
const AUTO_PAGE_CAPTURE_WINDOW_STALLED_CODE: &str = "auto_page_capture_window_stalled";
const AUTO_PAGE_FAILED_CODE: &str = "auto_page_failed";
const CAPTURE_INCOMPLETE_CODE: &str = "capture_incomplete";
const CAPTURE_STOPPED_CODE: &str = "capture_stopped";
const CAPTURE_STOPPED_DURING_DRAIN_CODE: &str = "capture_stopped_during_drain";
const USER_STOPPED_CODE: &str = "user_stopped";
const AUTOMATION_INTERRUPTED_CODE: &str = "automation_interrupted";

#[derive(Debug, Clone)]
pub(crate) struct CaptureSessionMeta {
    profile_name: String,
    source_kind: String,
    source_path: Option<String>,
    full_update: bool,
    import_report: Option<ImportReport>,
}

pub(crate) struct CaptureRuntimeSession {
    status: Mutex<CaptureStatus>,
    stop: Arc<AtomicBool>,
    attempt_stop: Mutex<Option<Arc<AtomicBool>>>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CaptureMode {
    LiveOnly,
    AutoPageIncremental,
    AutoPageFull,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct CaptureStartOptions {
    #[serde(default)]
    page_record_min_wait_ms: Option<u64>,
    #[serde(default)]
    capture_backend: Option<CaptureBackendOverride>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum CaptureBackendOverride {
    #[serde(rename = "pktmon")]
    Pktmon,
    #[serde(rename = "windivert")]
    WinDivert,
}

impl CaptureMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::LiveOnly => "live_only",
            Self::AutoPageIncremental => "auto_page_incremental",
            Self::AutoPageFull => "auto_page_full",
        }
    }

    fn auto_page(self) -> bool {
        matches!(self, Self::AutoPageIncremental | Self::AutoPageFull)
    }

    fn full_update(self) -> bool {
        matches!(self, Self::AutoPageFull)
    }

    fn source_kind(self) -> &'static str {
        match self {
            Self::LiveOnly => "live_capture",
            Self::AutoPageIncremental => "auto_page_capture",
            Self::AutoPageFull => "auto_page_full",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CaptureCounters {
    packets_seen: u64,
    decoded_packets: u64,
    dropped_packets: u64,
    #[serde(default)]
    duplicate_packets: u64,
    #[serde(default)]
    filter_restarts: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct CapturePageKey {
    stream_key: String,
    generation_index: u32,
    material_key: PageSource,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PageSource {
    Segment(u32),
    Page(u32),
    Packet(u64, String),
}

#[derive(Debug, Default)]
struct CapturePageTracker {
    pages_by_pool: BTreeMap<&'static str, BTreeSet<CapturePageKey>>,
    last_decoded_at: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CaptureRecordSnapshot {
    record_key: String,
    pool: String,
    stream_key: Option<String>,
    generation_index: Option<u32>,
    segment_index: Option<u32>,
}

impl CapturePageTracker {
    fn add_progress(&mut self, progress: &nte_capture::CaptureProgress) {
        match progress.rows {
            CaptureRows::Unchanged => {}
            CaptureRows::Append(rows) => self.add_rows(rows),
            CaptureRows::Replace(rows) => self.replace_rows(rows),
        }
    }

    fn replace_rows(&mut self, rows: &[nte_capture::ParsedRow]) {
        self.pages_by_pool.clear();
        self.add_rows(rows);
    }

    fn add_rows(&mut self, rows: &[nte_capture::ParsedRow]) {
        let mut changed = false;
        for row in rows {
            let Some((pool, key)) = capture_page_key(row) else {
                continue;
            };
            changed |= self
                .pages_by_pool
                .entry(pool)
                .or_default()
                .insert(key);
        }
        if changed {
            self.last_decoded_at = Some(now_seconds());
        }
    }

    fn count(&self, pool: &str) -> usize {
        self.pages_by_pool
            .get(pool)
            .map(BTreeSet::len)
            .unwrap_or_default()
    }

    fn counts(&self) -> BTreeMap<String, usize> {
        self.pages_by_pool
            .iter()
            .map(|(pool, pages)| (pool.to_string(), pages.len()))
            .collect()
    }
}

struct AutoPageCoordinator {
    state: Mutex<AutoPageCoordinatorState>,
    changed: Condvar,
    full_update: bool,
    known: HashMap<String, KnownRecord>,
    max_window_pages: u32,
}

#[derive(Debug, Default)]
struct AutoPageCoordinatorState {
    page_tracker: CapturePageTracker,
    duplicates: HashMap<String, PoolDuplicates>,
    skipped_pools: BTreeSet<String>,
}

impl AutoPageCoordinator {
    fn new(full_update: bool, known_record_keys: Vec<String>) -> Self {
        Self {
            state: Mutex::new(AutoPageCoordinatorState::default()),
            changed: Condvar::new(),
            full_update,
            known: index_known_records(known_record_keys),
            max_window_pages: AUTO_PAGE_CAPTURE_WINDOW_PAGES,
        }
    }

    fn add_progress(
        &self,
        progress: &nte_capture::CaptureProgress,
        records: impl IntoIterator<Item = CaptureRecordSnapshot>,
    ) {
        if let Ok(mut state) = self.state.lock() {
            state.page_tracker.add_progress(progress);
            if matches!(progress.rows, CaptureRows::Replace(_)) {
                state.duplicates.clear();
            }
            if !self.full_update && !self.known.is_empty() {
                for record in records {
                    let pool = state.duplicates.entry(record.pool).or_default();
                    let (Some(stream), Some(generation), Some(segment)) = (
                        record.stream_key,
                        record.generation_index,
                        record.segment_index,
                    ) else {
                        pool.missing_source = true;
                        continue;
                    };
                    let known = self.known.get(&record.record_key).copied();
                    pool.streams
                        .entry(stream)
                        .or_default()
                        .push(generation, segment, known);
                }
            }
            self.changed.notify_all();
        }
    }

    fn decision(&self, context: AutoPageControlContext) -> AutoPageControlDecision {
        let Ok(mut state) = self.state.lock() else {
            return AutoPageControlDecision::Continue;
        };
        let decision = self.decide_locked(&mut state, &context);
        if !matches!(decision, AutoPageControlDecision::WaitCapture { .. }) {
            return decision;
        }
        let Ok((mut state, _)) = self.changed.wait_timeout(state, Duration::from_millis(50)) else {
            return decision;
        };
        self.decide_locked(&mut state, &context)
    }

    fn decide_locked(
        &self,
        state: &mut AutoPageCoordinatorState,
        context: &AutoPageControlContext,
    ) -> AutoPageControlDecision {
        if !context.pool_complete {
            let duplicate_records = state
                .duplicates
                .get(&context.pool)
                .map(PoolDuplicates::consecutive_known)
                .unwrap_or_default();
            if !self.full_update
                && duplicate_records >= AUTO_PAGE_INCREMENTAL_DUPLICATE_RECORD_THRESHOLD
            {
                state.skipped_pools.insert(context.pool.clone());
                return AutoPageControlDecision::SkipPool { duplicate_records };
            }
        }

        let decoded_pages = state.page_tracker.count(&context.pool);
        let max_visited_pages = decoded_pages as u32
            + if context.pool_complete {
                0
            } else {
                self.max_window_pages
            };
        if context.visited_pages > max_visited_pages {
            return AutoPageControlDecision::WaitCapture {
                decoded_pages,
                max_visited_pages,
            };
        }
        AutoPageControlDecision::Continue
    }

    fn counts(&self) -> BTreeMap<String, usize> {
        self.state
            .lock()
            .map(|state| state.page_tracker.counts())
            .unwrap_or_default()
    }

    fn last_decoded_at(&self) -> Option<f64> {
        self.state
            .lock()
            .map(|state| state.page_tracker.last_decoded_at)
            .unwrap_or_default()
    }
}

fn capture_page_key(row: &nte_capture::ParsedRow) -> Option<(&'static str, CapturePageKey)> {
    let pool = capture_pool(row.record_type.as_str(), row.pool_id.as_deref())?;
    let stream_key = row.source.stream_key.clone().unwrap_or_else(|| {
        format!(
            "{}:{}",
            row.record_type.as_str(),
            row.pool_id.as_deref().unwrap_or_default()
        )
    });
    let material_key = if let Some(index) = row.source.segment_index {
        PageSource::Segment(index)
    } else if let Some(index) = row.source.page_index {
        PageSource::Page(index)
    } else {
        PageSource::Packet(row.source.packet_index, row.source.view.clone())
    };
    Some((
        pool,
        CapturePageKey {
            stream_key,
            generation_index: row.source.generation_index.unwrap_or_default(),
            material_key,
        },
    ))
}

#[derive(Debug, Clone, Copy)]
struct KnownRecord {
    index: usize,
    count: usize,
}

fn index_known_records(keys: Vec<String>) -> HashMap<String, KnownRecord> {
    let mut known = HashMap::with_capacity(keys.len());
    for (index, key) in keys.into_iter().enumerate() {
        known
            .entry(key)
            .or_insert(KnownRecord { index, count: 0 })
            .count += 1;
    }
    known
}

#[derive(Debug, Default)]
struct PoolDuplicates {
    missing_source: bool,
    streams: HashMap<String, DuplicateStream>,
}

impl PoolDuplicates {
    fn consecutive_known(&self) -> usize {
        if self.missing_source {
            return 0;
        }
        self.streams
            .values()
            .map(DuplicateStream::consecutive_known)
            .max()
            .unwrap_or_default()
    }
}

#[derive(Debug, Default)]
struct DuplicateStream {
    generation: u32,
    next_segment: u64,
    pending: BTreeSet<u64>,
    records: Vec<(u32, Option<KnownRecord>)>,
}

impl DuplicateStream {
    fn push(&mut self, generation: u32, segment: u32, known: Option<KnownRecord>) {
        if generation < self.generation {
            return;
        }
        if generation > self.generation {
            *self = Self {
                generation,
                ..Self::default()
            };
        }
        self.records.push((segment, known));
        let segment = u64::from(segment);
        if segment == self.next_segment {
            self.next_segment += 1;
            while self.pending.remove(&self.next_segment) {
                self.next_segment += 1;
            }
        } else if segment > self.next_segment {
            self.pending.insert(segment);
        }
    }

    // A gap can hide new pulls. Count only the suffix of the contiguous prefix,
    // preserving arrival order and the number of copies in the profile.
    fn consecutive_known(&self) -> usize {
        let mut used = HashMap::<usize, usize>::new();
        self.records
            .iter()
            .rev()
            .filter(|(segment, _)| u64::from(*segment) < self.next_segment)
            .take_while(|(_, known)| {
                let Some(record) = known else { return false };
                let count = used.entry(record.index).or_default();
                *count += 1;
                *count <= record.count
            })
            .count()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CaptureStatus {
    session_id: String,
    state: String,
    profile_name: String,
    locale: String,
    mode: String,
    records_count: u64,
    latest_records: Vec<Arc<Value>>,
    counters: CaptureCounters,
    #[serde(default)]
    attempts: Vec<CaptureAttemptSummary>,
    started_at: f64,
    updated_at: f64,
    target: Option<Value>,
    auto_page: Option<Value>,
    raw_path: Option<String>,
    error: Option<RuntimeError>,
    #[serde(skip)]
    pending_records: Option<Vec<nte_core::InternalRecord>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    import_report: Option<ImportReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CapturePartialReason {
    code: String,
    message: String,
    retryable_with_slower_paging: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    support_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    support_image_path: Option<String>,
}

impl CapturePartialReason {
    fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        retryable_with_slower_paging: bool,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable_with_slower_paging,
            support_path: None,
            support_image_path: None,
        }
    }
}

fn runtime_error(code: impl Into<String>, message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        code: code.into(),
        message: message.into(),
        support_path: None,
        support_image_path: None,
    }
}

impl From<nte_capture::CaptureCounters> for CaptureCounters {
    fn from(value: nte_capture::CaptureCounters) -> Self {
        Self {
            packets_seen: value.packets_seen,
            decoded_packets: value.decoded_packets,
            dropped_packets: value.dropped_packets,
            duplicate_packets: value.duplicate_packets,
            filter_restarts: value.filter_restarts,
        }
    }
}
