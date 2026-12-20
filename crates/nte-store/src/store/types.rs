use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use atomic_write_file::AtomicWriteFile;
use serde::{Deserialize, Serialize};
use zip::{ZipArchive, ZipWriter, write::FileOptions};

use nte_core::{
    BackupReport, DashboardOverview, DashboardSelection, DashboardSelectionDetail, GuiError,
    ImportReport, InternalRecord, ManualRecord, PoolKind, PoolKindDetail, Profile,
    ProfileAnalysisView, ProfileData, RecordFilter, RecordFilterOptions, RecordList, RestoreReport,
    Settings, SettingsPatch, TableImportPreview, TableImportRequest, TableImporter, UserApplyResult, UserCatalog,
    UserChange, UserData, UserMergeCounts, UserPreview,
};
use nte_core::{MapData, bundled_map};
use nte_core::{
    apply_user_change, carry_user_pulls, merge_imported_user_data,
    replace_manual_in_game_range, restore_user_data, user_catalog, user_preview,
};
use nte_core::{canonicalize_records, record_semantic_key, stable_record_id_from_key};
use nte_core::{PublicDocument, RecordInput, compare_records_chronological, parse_public_document};
use nte_core::{AnalysisSnapshot, export_public_json};

const DEFAULT_PROFILE: &str = "default";
const DEFAULT_LOCALE: &str = "en";
const DEFAULT_UI_LOCALE: &str = "en";
const DEFAULT_UPDATE_CHANNEL: &str = "stable";
const DEFAULT_CHECK_UPDATES_ON_STARTUP: bool = true;
const RECORDS_SCHEMA_VERSION: u32 = 2;
const USER_SCHEMA_VERSION: u32 = 1;
const PROFILE_FILES: [&str; 4] = ["profile.json", "records.json", "last-run.json", "user.json"];
static UNIQUE_STAMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct JsonStore {
    root: PathBuf,
    last_records: Mutex<Option<RecordSnapshot>>,
    table_importer: Mutex<Option<TableImporter<'static>>>,
}

struct RecordSnapshot {
    source: String,
    locale: String,
    records: Arc<Vec<InternalRecord>>,
    analysis: Option<CachedAnalysis>,
}

struct CachedAnalysis {
    today: String,
    locale: String,
    user: UserData,
    snapshot: Arc<AnalysisSnapshot<'static>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreDefaults {
    pub locale: String,
    pub ui_locale: String,
}

impl Default for StoreDefaults {
    fn default() -> Self {
        Self {
            locale: DEFAULT_LOCALE.to_string(),
            ui_locale: DEFAULT_UI_LOCALE.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataBackup {
    pub path: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct DiskSettings {
    schema_version: u32,
    active_profile: String,
    #[serde(default = "default_locale")]
    locale: String,
    #[serde(default = "default_ui_locale")]
    ui_locale: String,
    #[serde(default = "default_update_channel")]
    update_channel: String,
    #[serde(default = "default_check_updates_on_startup")]
    check_updates_on_startup: bool,
    #[serde(default)]
    skipped_update_version: Option<String>,
    #[serde(default = "default_capture_auto_page_enabled")]
    capture_auto_page_enabled: bool,
    #[serde(default)]
    capture_full_update_enabled: bool,
    #[serde(default)]
    capture_windivert_backend_enabled: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct DiskProfile {
    schema_version: u32,
    name: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct DiskRecords {
    schema_version: u32,
    records: Vec<InternalRecord>,
}

#[derive(Serialize)]
struct DiskUser<'a> {
    schema_version: u32,
    #[serde(flatten)]
    data: &'a UserData,
}

#[derive(Debug, Serialize, Deserialize)]
struct DiskLastRun<R = ImportReport> {
    schema_version: u32,
    report: R,
}

#[derive(Debug, Deserialize)]
struct BackupManifest {
    schema: String,
    schema_version: u32,
    files: Vec<String>,
}

#[derive(Debug)]
struct BackupSnapshot {
    settings: DiskSettings,
    profiles: BTreeMap<String, SnapshotProfile>,
}

#[derive(Debug)]
struct SnapshotProfile {
    profile: DiskProfile,
    records: Vec<InternalRecord>,
    last_run: Option<ImportReport>,
    user: Option<UserData>,
}
