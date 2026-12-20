use std::fs;

use nte_capture::import_document;
use nte_core::{
    BackupReport, DashboardOverview, DashboardSelection, DashboardSelectionDetail, ImportReport,
    ImportSource, PoolKind, PoolKindDetail, Profile, ProfileAnalysisView, RecordFilter,
    RecordFilterOptions, RecordList, RestoreReport, Settings, SettingsPatch, TableImportPreview,
    TableImportRequest, UserApplyResult, UserCatalog, UserChange, UserPreview, decode_text,
};
use nte_store::load_locale_or_settings;

use crate::error::{ApiError, api_error};
use crate::state::{AppState, with_store};

pub(crate) fn get_settings(state: &AppState) -> Result<Settings, ApiError> {
    with_store(state, |store| store.settings())
}

pub(crate) fn update_settings(
    state: &AppState,
    patch: SettingsPatch,
) -> Result<Settings, ApiError> {
    with_store(state, |store| store.update_settings(patch))
}

pub(crate) fn list_profiles(state: &AppState) -> Result<Vec<Profile>, ApiError> {
    with_store(state, |store| store.list_profiles())
}

pub(crate) fn create_profile(state: &AppState, name: String) -> Result<Profile, ApiError> {
    with_store(state, |store| store.create_profile(&name))
}

pub(crate) fn set_active_profile(
    state: &AppState,
    profile_name: String,
) -> Result<Settings, ApiError> {
    with_store(state, |store| store.set_active_profile(&profile_name))
}

pub(crate) fn rename_profile(
    state: &AppState,
    old_name: String,
    new_name: String,
) -> Result<Profile, ApiError> {
    with_store(state, |store| store.rename_profile(&old_name, &new_name))
}

pub(crate) fn delete_profile(state: &AppState, profile_name: String) -> Result<Settings, ApiError> {
    with_store(state, |store| store.delete_profile(&profile_name))
}

fn read_text(path: &str) -> Result<String, ApiError> {
    fs::read(path).map(decode_text).map_err(api_error)
}

pub(crate) fn import_data(
    state: &AppState,
    profile_name: String,
    source: ImportSource,
    locale: Option<String>,
) -> Result<Option<ImportReport>, ApiError> {
    let text = match &source.path {
        Some(path) => read_text(path)?,
        None => source.text,
    };
    let locale = with_store(state, |store| load_locale_or_settings(store, locale))?;
    let Some((document, source_kind)) = import_document(&text, &locale).map_err(api_error)? else {
        return Ok(None);
    };
    with_store(state, |store| {
        store.import_document(&profile_name, document, source_kind, source.path.as_deref())
    })
    .map(Some)
}

pub(crate) fn profile_analysis_view(
    state: &AppState,
    profile_name: String,
    selection: DashboardSelection,
    record_filter: RecordFilter,
    locale: Option<String>,
) -> Result<ProfileAnalysisView, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.profile_analysis_view(&profile_name, &locale, &selection, &record_filter)
    })
}

pub(crate) fn dashboard_overview(
    state: &AppState,
    profile_name: String,
    locale: Option<String>,
) -> Result<DashboardOverview, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.dashboard_overview(&profile_name, &locale)
    })
}

pub(crate) fn pool_kind_detail(
    state: &AppState,
    profile_name: String,
    pool_kind: PoolKind,
    locale: Option<String>,
) -> Result<PoolKindDetail, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.pool_kind_detail(&profile_name, &locale, pool_kind)
    })
}

pub(crate) fn dashboard_selection_detail(
    state: &AppState,
    profile_name: String,
    selection: DashboardSelection,
    locale: Option<String>,
) -> Result<DashboardSelectionDetail, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.dashboard_selection_detail(&profile_name, &locale, &selection)
    })
}

pub(crate) fn dashboard_scope_detail(
    state: &AppState,
    profile_name: String,
    selection: DashboardSelection,
    locale: Option<String>,
) -> Result<DashboardSelectionDetail, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.dashboard_scope_detail(&profile_name, &locale, &selection)
    })
}

pub(crate) fn list_records(
    state: &AppState,
    profile_name: String,
    filter: RecordFilter,
    locale: Option<String>,
) -> Result<RecordList, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.list_records(&profile_name, &locale, &filter)
    })
}

pub(crate) fn record_page(
    state: &AppState,
    profile_name: String,
    filter: RecordFilter,
    locale: Option<String>,
) -> Result<RecordList, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.record_page(&profile_name, &locale, &filter)
    })
}

pub(crate) fn record_position(
    state: &AppState,
    profile_name: String,
    filter: RecordFilter,
    record_id: String,
    locale: Option<String>,
) -> Result<Option<usize>, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.record_position(&profile_name, &locale, &filter, &record_id)
    })
}

pub(crate) fn record_filter_options(
    state: &AppState,
    profile_name: String,
    locale: Option<String>,
) -> Result<RecordFilterOptions, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.record_filter_options(&profile_name, &locale)
    })
}

pub(crate) fn export_public_json(
    state: &AppState,
    profile_name: String,
    path: String,
    locale: Option<String>,
) -> Result<(), ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.export_public_json(&profile_name, &locale, path)
    })
}

pub(crate) fn export_csv(
    state: &AppState,
    profile_name: String,
    path: String,
    locale: Option<String>,
) -> Result<(), ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.export_csv(&profile_name, &locale, path)
    })
}

pub(crate) fn user_catalog(
    state: &AppState,
    profile_name: String,
    locale: Option<String>,
) -> Result<UserCatalog, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.user_catalog(&profile_name, &locale)
    })
}

pub(crate) fn user_preview(
    state: &AppState,
    profile_name: String,
    change: UserChange,
    last_id: Option<String>,
    locale: Option<String>,
) -> Result<UserPreview, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.user_preview(&profile_name, &locale, &change, last_id.as_deref())
    })
}

pub(crate) fn user_apply(
    state: &AppState,
    profile_name: String,
    change: UserChange,
    locale: Option<String>,
) -> Result<UserApplyResult, ApiError> {
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.user_apply(&profile_name, &locale, &change)
    })
}

pub(crate) fn table_import_preview(
    state: &AppState,
    profile_name: String,
    mut request: TableImportRequest,
    locale: Option<String>,
) -> Result<TableImportPreview, ApiError> {
    if let Some(path) = request.path.take() {
        request.text = read_text(&path)?;
    }
    with_store(state, |store| {
        let locale = load_locale_or_settings(store, locale)?;
        store.table_import_preview(&profile_name, &locale, &request)
    })
}

pub(crate) fn create_backup(
    state: &AppState,
    path: Option<String>,
) -> Result<BackupReport, ApiError> {
    with_store(state, |store| {
        store.create_data_backup_report(path.as_deref())
    })
}

pub(crate) fn restore_backup(state: &AppState, path: String) -> Result<RestoreReport, ApiError> {
    with_store(state, |store| store.restore_data_backup_report(path))
}
