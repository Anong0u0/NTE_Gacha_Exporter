use std::fs;

use nte_capture::{build_capture_document, parse_raw_capture};
use nte_core::{
    BackupReport, DashboardOverview, DashboardSelection, DashboardSelectionDetail, ImportFormat,
    ImportReport, ImportSource, PoolKind, PoolKindDetail, Profile, ProfileAnalysisView,
    RecordFilter, RecordFilterOptions, RecordList, RestoreReport, Settings, SettingsPatch,
    TableImportPreview, TableImportRequest, UserApplyResult, UserCatalog, UserChange, UserPreview,
    decode_text, import_format,
};
use nte_store::load_locale_or_settings;
use tauri::State;

use crate::error::{ApiError, api_error};
use crate::state::{AppState, with_store};

#[tauri::command]
pub(crate) fn get_settings(state: State<'_, AppState>) -> Result<Settings, ApiError> {
    with_store(&state, |store| store.settings())
}

#[tauri::command]
pub(crate) fn update_settings(
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<Settings, ApiError> {
    with_store(&state, |store| store.update_settings(patch))
}

#[tauri::command]
pub(crate) fn list_profiles(state: State<'_, AppState>) -> Result<Vec<Profile>, ApiError> {
    with_store(&state, |store| store.list_profiles())
}

#[tauri::command]
pub(crate) fn create_profile(
    state: State<'_, AppState>,
    name: String,
) -> Result<Profile, ApiError> {
    with_store(&state, |store| store.create_profile(&name))
}

#[tauri::command]
pub(crate) fn set_active_profile(
    state: State<'_, AppState>,
    profile_name: String,
) -> Result<Settings, ApiError> {
    with_store(&state, |store| store.set_active_profile(&profile_name))
}

#[tauri::command]
pub(crate) fn rename_profile(
    state: State<'_, AppState>,
    old_name: String,
    new_name: String,
) -> Result<Profile, ApiError> {
    with_store(&state, |store| store.rename_profile(&old_name, &new_name))
}

#[tauri::command]
pub(crate) fn delete_profile(
    state: State<'_, AppState>,
    profile_name: String,
) -> Result<Settings, ApiError> {
    with_store(&state, |store| store.delete_profile(&profile_name))
}

fn read_text(path: &str) -> Result<String, ApiError> {
    fs::read(path).map(decode_text).map_err(api_error)
}

#[tauri::command]
pub(crate) fn import_data(
    state: State<'_, AppState>,
    profile_name: String,
    source: ImportSource,
    locale: Option<String>,
) -> Result<Option<ImportReport>, ApiError> {
    let text = match &source.path {
        Some(path) => read_text(path)?,
        None => source.text,
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let (document, source_kind) = match import_format(text) {
        None => return Ok(None),
        Some(ImportFormat::PublicJson) => (text.to_string(), "public_json"),
        Some(ImportFormat::RawJsonl) => {
            let locale = with_store(&state, |store| load_locale_or_settings(store, locale))?;
            let rows = parse_raw_capture(text.as_bytes()).map_err(api_error)?;
            let document = build_capture_document(&rows.rows, &locale).map_err(api_error)?;
            (
                serde_json::to_string(&document).map_err(api_error)?,
                "raw_jsonl",
            )
        }
    };
    with_store(&state, |store| {
        store.import_public_document(
            &profile_name,
            &document,
            source_kind,
            source.path.as_deref(),
        )
    })
    .map(Some)
}

#[tauri::command]
pub(crate) fn profile_analysis_view(
    state: State<'_, AppState>,
    profile_name: String,
    selection: DashboardSelection,
    record_filter: RecordFilter,
    locale: Option<String>,
) -> Result<ProfileAnalysisView, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.profile_analysis_view(&profile_name, &locale, &selection, &record_filter)
    })
}

#[tauri::command]
pub(crate) fn dashboard_overview(
    state: State<'_, AppState>,
    profile_name: String,
    locale: Option<String>,
) -> Result<DashboardOverview, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.dashboard_overview(&profile_name, &locale)
    })
}

#[tauri::command]
pub(crate) fn pool_kind_detail(
    state: State<'_, AppState>,
    profile_name: String,
    pool_kind: PoolKind,
    locale: Option<String>,
) -> Result<PoolKindDetail, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.pool_kind_detail(&profile_name, &locale, pool_kind)
    })
}

#[tauri::command]
pub(crate) fn dashboard_selection_detail(
    state: State<'_, AppState>,
    profile_name: String,
    selection: DashboardSelection,
    locale: Option<String>,
) -> Result<DashboardSelectionDetail, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.dashboard_selection_detail(&profile_name, &locale, &selection)
    })
}

#[tauri::command]
pub(crate) fn dashboard_scope_detail(
    state: State<'_, AppState>,
    profile_name: String,
    selection: DashboardSelection,
    locale: Option<String>,
) -> Result<DashboardSelectionDetail, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.dashboard_scope_detail(&profile_name, &locale, &selection)
    })
}

#[tauri::command]
pub(crate) fn list_records(
    state: State<'_, AppState>,
    profile_name: String,
    filter: RecordFilter,
    locale: Option<String>,
) -> Result<RecordList, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.list_records(&profile_name, &locale, &filter)
    })
}

#[tauri::command]
pub(crate) fn record_page(
    state: State<'_, AppState>,
    profile_name: String,
    filter: RecordFilter,
    locale: Option<String>,
) -> Result<RecordList, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.record_page(&profile_name, &locale, &filter)
    })
}

#[tauri::command]
pub(crate) fn record_position(
    state: State<'_, AppState>,
    profile_name: String,
    filter: RecordFilter,
    record_id: String,
    locale: Option<String>,
) -> Result<Option<usize>, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.record_position(&profile_name, &locale, &filter, &record_id)
    })
}

#[tauri::command]
pub(crate) fn record_filter_options(
    state: State<'_, AppState>,
    profile_name: String,
    locale: Option<String>,
) -> Result<RecordFilterOptions, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.record_filter_options(&profile_name, &locale)
    })
}

#[tauri::command]
pub(crate) fn export_public_json(
    state: State<'_, AppState>,
    profile_name: String,
    path: String,
    locale: Option<String>,
) -> Result<(), ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.export_public_json(&profile_name, &locale, path)
    })
}

#[tauri::command]
pub(crate) fn export_csv(
    state: State<'_, AppState>,
    profile_name: String,
    path: String,
    locale: Option<String>,
) -> Result<(), ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.export_csv(&profile_name, &locale, path)
    })
}

#[tauri::command]
pub(crate) fn user_catalog(
    state: State<'_, AppState>,
    profile_name: String,
    locale: Option<String>,
) -> Result<UserCatalog, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.user_catalog(&profile_name, &locale)
    })
}

#[tauri::command]
pub(crate) fn user_preview(
    state: State<'_, AppState>,
    profile_name: String,
    change: UserChange,
    last_id: Option<String>,
    locale: Option<String>,
) -> Result<UserPreview, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.user_preview(&profile_name, &locale, &change, last_id.as_deref())
    })
}

#[tauri::command]
pub(crate) fn user_apply(
    state: State<'_, AppState>,
    profile_name: String,
    change: UserChange,
    locale: Option<String>,
) -> Result<UserApplyResult, ApiError> {
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.user_apply(&profile_name, &locale, &change)
    })
}

#[tauri::command]
pub(crate) fn table_import_preview(
    state: State<'_, AppState>,
    profile_name: String,
    mut request: TableImportRequest,
    locale: Option<String>,
) -> Result<TableImportPreview, ApiError> {
    if let Some(path) = request.path.take() {
        request.text = read_text(&path)?;
    }
    with_store(&state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.table_import_preview(&profile_name, &locale, &request)
    })
}

#[tauri::command]
pub(crate) fn create_backup(
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<BackupReport, ApiError> {
    with_store(&state, |store| {
        store.create_data_backup_report(path.as_deref())
    })
}

#[tauri::command]
pub(crate) fn restore_backup(
    state: State<'_, AppState>,
    path: String,
) -> Result<RestoreReport, ApiError> {
    with_store(&state, |store| store.restore_data_backup_report(path))
}
