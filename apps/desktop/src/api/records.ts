import type {
  AppApi,
  DashboardOverview,
  DashboardSelectionDetail,
  ImportReport,
  PoolKindDetail,
  ProfileAnalysisView,
  RecordFilterOptions,
  RecordList,
  TableImportPreview,
  UserApplyResult,
  UserCatalog,
  UserPreview,
} from "./types";

type Invoke = <T>(command: string, args: Record<string, unknown>) => Promise<T>;

export function recordsApi(invoke: Invoke) {
  return {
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
    userCatalog: (profileName, locale) => invoke<UserCatalog>("user_catalog", { profileName, locale }),
    userPreview: (profileName, change, locale, lastId) =>
      invoke<UserPreview>("user_preview", { profileName, change, lastId: lastId ?? null, locale }),
    userApply: (profileName, change, locale) => invoke<UserApplyResult>("user_apply", { profileName, change, locale }),
    tableImportPreview: (profileName, request, locale) =>
      invoke<TableImportPreview>("table_import_preview", { profileName, request, locale }),
  } satisfies Partial<AppApi>;
}
