import { invoke } from "@tauri-apps/api/core";
import type {
  AppApi,
  AssetResolveResult,
  BackupReport,
  CaptureStatus,
  DashboardOverview,
  DashboardSelectionDetail,
  DoctorReport,
  DiagnosticStatus,
  PendingAdminDiagnostic,
  ImportReport,
  MapLocaleList,
  PendingAdminCapture,
  PoolKindDetail,
  ProfileAnalysisView,
  Profile,
  RecordFilterOptions,
  RecordList,
  RestoreReport,
  Settings,
  TableImportPreview,
  UserApplyResult,
  UserCatalog,
  UserPreview,
  UpdateCheckReport,
  UpdateStageReport,
  UpdateStatus,
} from "./types";

export const tauriApi: AppApi = {
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (patch) => invoke<Settings>("update_settings", { patch }),
  listProfiles: () => invoke<Profile[]>("list_profiles"),
  createProfile: (name) => invoke<Profile>("create_profile", { name }),
  setActiveProfile: (profileName) => invoke<Settings>("set_active_profile", { profileName }),
  renameProfile: (oldName, newName) => invoke<Profile>("rename_profile", { oldName, newName }),
  deleteProfile: (profileName) => invoke<Settings>("delete_profile", { profileName }),
  importData: (profileName, source, locale) => invoke<ImportReport | null>("import_data", { profileName, source, locale }),
  profileAnalysisView: (profileName, selection, recordFilter, locale) =>
    invoke<ProfileAnalysisView>("profile_analysis_view", { profileName, selection, recordFilter, locale }),
  dashboardOverview: (profileName, locale) => invoke<DashboardOverview>("dashboard_overview", { profileName, locale }),
  poolKindDetail: (profileName, poolKind, locale) =>
    invoke<PoolKindDetail>("pool_kind_detail", { profileName, poolKind, locale }),
  dashboardSelectionDetail: (profileName, selection, locale) =>
    invoke<DashboardSelectionDetail>("dashboard_selection_detail", { profileName, selection, locale }),
  dashboardScopeDetail: (profileName, selection, locale) =>
    invoke<DashboardSelectionDetail>("dashboard_scope_detail", { profileName, selection, locale }),
  listRecords: (profileName, filter, locale) => invoke<RecordList>("list_records", { profileName, filter, locale }),
  recordPage: (profileName, filter, locale) => invoke<RecordList>("record_page", { profileName, filter, locale }),
  recordPosition: (profileName, filter, recordId, locale) =>
    invoke<number | null>("record_position", { profileName, filter, recordId, locale }),
  recordFilterOptions: (profileName, locale) =>
    invoke<RecordFilterOptions>("record_filter_options", { profileName, locale }),
  exportPublicJson: (profileName, path, locale) =>
    invoke<void>("export_public_json", { profileName, path, locale }),
  exportCsv: (profileName, path, locale) => invoke<void>("export_csv", { profileName, path, locale }),
  userCatalog: (profileName, locale) => invoke<UserCatalog>("user_catalog", { profileName, locale }),
  userPreview: (profileName, change, locale, lastId) =>
    invoke<UserPreview>("user_preview", { profileName, change, lastId: lastId ?? null, locale }),
  userApply: (profileName, change, locale) => invoke<UserApplyResult>("user_apply", { profileName, change, locale }),
  tableImportPreview: (profileName, request, locale) =>
    invoke<TableImportPreview>("table_import_preview", { profileName, request, locale }),
  createBackup: (path) => invoke<BackupReport>("create_backup", { path }),
  restoreBackup: (path) => invoke<RestoreReport>("restore_backup", { path }),
  mapsList: () => invoke<MapLocaleList>("maps_list"),
  uiLocaleList: () => invoke<MapLocaleList>("ui_locale_list"),
  systemLocale: () => invoke<string | null>("system_locale"),
  openAboutLink: (target) => invoke<void>("open_about_link", { target }),
  doctorRun: () => invoke<DoctorReport>("doctor_run"),
  updaterStatus: () => invoke<UpdateStatus>("updater_status"),
  updaterCheck: (channel) => invoke<UpdateCheckReport>("updater_check", { channel }),
  updaterDownloadAndStage: (packageInfo) =>
    invoke<UpdateStageReport>("updater_download_and_stage", { package: packageInfo }),
  updaterInstallStaged: (version, relaunch) =>
    invoke<void>("updater_install_staged", { version, relaunch }),
  assetsResolveRefs: (refs) => invoke<AssetResolveResult[]>("assets_resolve_refs", { refs }),
  windivertStatus: (checkLoad) => invoke("windivert_status", { checkLoad }),
  windivertInstall: () => invoke("windivert_install"),
  requestAdminCaptureStart: (profileName, locale, mode, options) =>
    invoke<boolean>("request_admin_capture_start", { profileName, locale, mode, options }),
  takePendingAdminCapture: () => invoke<PendingAdminCapture | null>("take_pending_admin_capture"),
  requestAdminDiagnosticStart: (durationSeconds, mode) =>
    invoke<boolean>("request_admin_diagnostic_start", { durationSeconds, mode }),
  takePendingAdminDiagnostic: () => invoke<PendingAdminDiagnostic | null>("take_pending_admin_diagnostic"),
  captureStart: (profileName, locale, mode, options) => invoke<CaptureStatus>("capture_start", { profileName, locale, mode, options }),
  captureStatus: (sessionId) => invoke<CaptureStatus>("capture_status", { sessionId }),
  captureStop: (sessionId) => invoke<CaptureStatus>("capture_stop", { sessionId }),
  diagnosticStart: (durationSeconds, mode) => invoke<DiagnosticStatus>("diagnostic_start", { durationSeconds, mode }),
  diagnosticStatus: (sessionId) => invoke<DiagnosticStatus>("diagnostic_status", { sessionId }),
  diagnosticCancel: (sessionId) => invoke<DiagnosticStatus>("diagnostic_cancel", { sessionId }),
};
