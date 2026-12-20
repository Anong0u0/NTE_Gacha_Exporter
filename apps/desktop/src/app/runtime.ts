import { onBeforeUnmount, onMounted, watch, type Ref } from "vue";

import {
  api,
  type CaptureStatus,
  type DashboardOverview,
  type DashboardSelection,
  type DashboardSelectionDetail,
  type DiagnosticStatus,
  type ForkResultMark,
  type ItemKind,
  type PityBadge,
  type PoolKind,
  type RateUpResult,
  type RecordFilter,
  type RecordFilterOptions,
  type RecordOrigin,
  type RecordRow,
  type RollBucket,
  type Settings,
  type SortDirection,
} from "../api";
import { scopeKey } from "./dashboardActions";
import type { I18nKey } from "./i18n";
import type { PoolKindFilter } from "./options";
import type { RecordColumnId } from "./recordPrefs";

type AppRuntimeDeps = {
  busy: Ref<boolean>;
  statusText: Ref<string>;
  errorText: Ref<string>;
  activeProfileName: Ref<string>;
  locale: Ref<string>;
  locales: Ref<string[]>;
  uiLocales: Ref<string[]>;
  summary: Ref<DashboardOverview | null>;
  selectedDashboardScope: Ref<DashboardSelection>;
  selectedPoolKind: Ref<PoolKind>;
  resetDetails(scope: DashboardSelection, detail: DashboardSelectionDetail): void;
  filterOptions: Ref<RecordFilterOptions>;
  recordRows: Ref<RecordRow[]>;
  recordTotal: Ref<number>;
  rankingDialogOpen: Ref<boolean>;
  recordPoolKind: Ref<PoolKindFilter>;
  recordBannerIds: Ref<string[]>;
  itemRarities: Ref<number[]>;
  focusedRarities: Ref<number[]>;
  rateUpResults: Ref<RateUpResult[]>;
  rollBuckets: Ref<RollBucket[]>;
  itemKinds: Ref<ItemKind[]>;
  forkResultMarks: Ref<ForkResultMark[]>;
  forkPityBadges: Ref<PityBadge[]>;
  origins: Ref<RecordOrigin[]>;
  dateFrom: Ref<string>;
  dateTo: Ref<string>;
  search: Ref<string>;
  sortDirection: Ref<SortDirection>;
  pageSize: Ref<number>;
  pageIndex: Ref<number>;
  recordAdvancedFiltersOpen: Ref<boolean>;
  visibleRecordColumns: Ref<RecordColumnId[]>;
  captureStatus: Ref<CaptureStatus | null>;
  diagnosticStatus: Ref<DiagnosticStatus | null>;
  applySettings(settings: Settings): void;
  loadProfiles(): Promise<void>;
  loadUpdaterStatus(): Promise<void>;
  startPendingAdminCapture(): Promise<boolean>;
  startPendingAdminDiagnostic(): Promise<boolean>;
  checkForUpdates(options: { silent?: boolean }): Promise<void>;
  clearCapturePolling(): void;
  clearDiagnosticPolling(): void;
  currentRecordFilter(): RecordFilter;
  recordFilterKey(filter: RecordFilter): string;
  saveRecordViewPrefs(profileName?: string): void;
  normalizeDashboardScope(fallbackPoolKind?: PoolKind): void;
  loadDetail(): Promise<void>;
  loadAssets(): Promise<void>;
  isRecordPrefsReady(): boolean;
  applyRecordViewPrefs(): void;
  normalizeRecordFilterSelection(): void;
  normalizeAfterFilterWatch(): void;
  resetPageAfterFilterWatch(): void;
  shouldSkipFilterWatch(): boolean;
  shouldSkipPageWatch(): boolean;
  shouldSkipPrefsWatch(): boolean;
  shouldSkipColumnWatch(): boolean;
  formatError(error: unknown): string;
  t(key: I18nKey, params?: Record<string, string | number | boolean | null | undefined>): string;
};

export function createAppRuntime(deps: AppRuntimeDeps) {
  onMounted(async () => {
    await bootstrap();
  });

  onBeforeUnmount(() => {
    deps.clearCapturePolling();
    deps.clearDiagnosticPolling();
  });

  watch(deps.selectedDashboardScope, () => {
    deps.rankingDialogOpen.value = false;
  });
  watch([
    deps.recordPoolKind,
    deps.recordBannerIds,
    deps.itemRarities,
    deps.focusedRarities,
    deps.rateUpResults,
    deps.rollBuckets,
    deps.itemKinds,
    deps.forkResultMarks,
    deps.forkPityBadges,
    deps.origins,
    deps.dateFrom,
    deps.dateTo,
    deps.search,
    deps.sortDirection,
    deps.pageSize,
  ], () => {
    if (deps.shouldSkipFilterWatch()) return;
    deps.normalizeAfterFilterWatch();
    deps.resetPageAfterFilterWatch();
    deps.saveRecordViewPrefs();
    void loadRecords();
  }, { flush: "sync" });
  watch(deps.pageIndex, () => {
    if (deps.shouldSkipPageWatch()) return;
    void loadRecords();
  }, { flush: "sync" });
  watch(deps.recordAdvancedFiltersOpen, () => {
    if (deps.shouldSkipPrefsWatch()) return;
    deps.saveRecordViewPrefs();
  }, { flush: "sync" });
  watch(deps.visibleRecordColumns, () => {
    if (deps.shouldSkipColumnWatch()) return;
    deps.normalizeAfterFilterWatch();
    deps.saveRecordViewPrefs();
  }, { flush: "sync" });

  async function bootstrap() {
    deps.busy.value = true;
    try {
      const [settings, maps, uiLocaleList] = await Promise.all([
        api.getSettings(),
        api.mapsList(),
        api.uiLocaleList(),
        deps.loadAssets(),
      ]);
      deps.applySettings(settings);
      deps.locales.value = maps.locales;
      deps.uiLocales.value = uiLocaleList.locales;
      await deps.loadProfiles();
      await refreshAll();
      await deps.loadUpdaterStatus();
      const startedPendingCapture = await deps.startPendingAdminCapture();
      const startedPendingDiagnostic = startedPendingCapture
        ? false
        : await deps.startPendingAdminDiagnostic();
      if (!startedPendingCapture && !startedPendingDiagnostic && settings.check_updates_on_startup) {
        void deps.checkForUpdates({ silent: true });
      }
    } catch (error) {
      deps.errorText.value = deps.formatError(error);
    } finally {
      deps.busy.value = false;
    }
  }

  let refreshId = 0;

  async function refreshAll() {
    if (!deps.activeProfileName.value) return;
    const id = ++refreshId;
    const profile = deps.activeProfileName.value;
    const locale = deps.locale.value;
    const requestedScope = deps.selectedDashboardScope.value;
    const filter = deps.currentRecordFilter();
    const view = await api.profileAnalysisView(profile, requestedScope, filter, locale);
    if (id !== refreshId || profile !== deps.activeProfileName.value || locale !== deps.locale.value) return;
    deps.summary.value = view.overview;
    deps.resetDetails(requestedScope, view.selected_detail);
    deps.filterOptions.value = view.record_filter_options;
    ++recordLoadId;
    deps.recordRows.value = view.record_page.rows;
    deps.recordTotal.value = view.record_page.total;
    const firstActive = deps.summary.value.pool_kinds.find((pool) => pool.total_pulls > 0)?.pool_kind;
    deps.normalizeDashboardScope(firstActive);
    const scopeChanged = scopeKey(requestedScope) !== scopeKey(deps.selectedDashboardScope.value);
    const beforeFilter = deps.recordFilterKey(filter);
    if (!deps.isRecordPrefsReady()) {
      deps.applyRecordViewPrefs();
    } else {
      deps.normalizeRecordFilterSelection();
    }
    const filterChanged = deps.recordFilterKey(deps.currentRecordFilter()) !== beforeFilter;
    await Promise.all([
      scopeChanged ? deps.loadDetail() : Promise.resolve(),
      filterChanged ? loadRecords() : Promise.resolve(),
    ]);
    deps.statusText.value = deps.t("status.dashboardUpdated");
  }

  async function loadFilterOptions() {
    if (!deps.activeProfileName.value) return;
    deps.filterOptions.value = await api.recordFilterOptions(
      deps.activeProfileName.value,
      deps.locale.value,
    );
  }

  let recordLoadId = 0;

  async function loadRecords() {
    if (!deps.activeProfileName.value) return;
    const requestId = ++recordLoadId;
    const profile = deps.activeProfileName.value;
    const locale = deps.locale.value;
    const result = await api.recordPage(profile, deps.currentRecordFilter(), locale);
    if (requestId !== recordLoadId || profile !== deps.activeProfileName.value || locale !== deps.locale.value) return;
    deps.recordRows.value = result.rows;
    deps.recordTotal.value = result.total;
  }

  return {
    bootstrap,
    refreshAll,
    loadFilterOptions,
    loadRecords,
  };
}
