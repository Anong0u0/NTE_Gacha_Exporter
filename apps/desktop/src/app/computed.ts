import { computed, type Ref } from "vue";
import type {
  CaptureMode,
  CaptureStatus,
  DashboardOverview,
  ImportReport,
  PoolKind,
  RecordFilterOptions,
  Profile,
} from "../api";
import type { I18nKey } from "./i18n";
import { formatCaptureMode, manualSummary, saveWarning } from "./viewHelpers";

type PoolKindFilter = PoolKind | "all";

type ComputedDeps = {
  profiles: Ref<Profile[]>;
  activeProfileName: Ref<string>;
  summary: Ref<DashboardOverview | null>;
  selectedPoolKind: Ref<PoolKind>;
  recordTotal: Ref<number>;
  filterOptions: Ref<RecordFilterOptions>;
  captureStatus: Ref<CaptureStatus | null>;
  captureMode: Ref<CaptureMode>;
  diagnosticStatus: Ref<{ state: string } | null>;
  busy: Ref<boolean>;
  captureActionBusy: Ref<boolean>;
  diagnosticActionBusy: Ref<boolean>;
  recordPoolKind: Ref<PoolKindFilter>;
  pageSize: Ref<number>;
  pageIndex: Ref<number>;
  t(key: I18nKey, params?: Record<string, string | number | boolean | null | undefined>): string;
};

export function createAppComputed(deps: ComputedDeps) {
  const activeProfile = computed(() =>
    deps.profiles.value.find((profile) => profile.name === deps.activeProfileName.value),
  );
  const allPoolSummaries = computed(() => deps.summary.value?.pool_kinds ?? []);
  const bannerSummaries = computed(() => deps.summary.value?.banner_occurrences ?? []);
  const selectedPoolBannerSummaries = computed(() =>
    bannerSummaries.value.filter((banner) => banner.pool_kind === deps.selectedPoolKind.value),
  );
  const selectedSummary = computed(
    () => allPoolSummaries.value.find((item) => item.pool_kind === deps.selectedPoolKind.value) ?? null,
  );
  const recordPageStart = computed(() =>
    deps.recordTotal.value === 0 ? 0 : deps.pageIndex.value * deps.pageSize.value + 1,
  );
  const recordPageEnd = computed(() =>
    Math.min(deps.recordTotal.value, (deps.pageIndex.value + 1) * deps.pageSize.value),
  );
  const recordPageCount = computed(() =>
    deps.recordTotal.value === 0 ? 0 : Math.ceil(deps.recordTotal.value / deps.pageSize.value),
  );
  const canPrevPage = computed(() => deps.pageIndex.value > 0);
  const canNextPage = computed(() => recordPageEnd.value < deps.recordTotal.value);
  const canFirstPage = computed(() => canPrevPage.value);
  const canLastPage = computed(() => canNextPage.value);
  const bannersForRecordKind = computed(() =>
    deps.filterOptions.value.banner_occurrences.filter(
      (banner) => deps.recordPoolKind.value === "all" || banner.pool_kind === deps.recordPoolKind.value,
    ),
  );
  const isCaptureActive = computed(() => {
    const state = deps.captureStatus.value?.state;
    return state === "starting" || state === "running" || state === "stopping";
  });
  const isDiagnosticActive = computed(() => {
    const state = deps.diagnosticStatus.value?.state;
    return state === "starting" || state === "running" || state === "stopping";
  });
  const isWorkflowBusy = computed(() =>
    deps.busy.value
    || isCaptureActive.value
    || deps.captureActionBusy.value
    || isDiagnosticActive.value
    || deps.diagnosticActionBusy.value,
  );
  const captureTitle = computed(() => {
    if (!deps.captureStatus.value) {
      return deps.summary.value?.total_records ? deps.t("capture.mergePrompt") : deps.t("capture.importPrompt");
    }
    if (deps.captureStatus.value.state === "completed") return deps.t("capture.completed");
    if (deps.captureStatus.value.state === "partial") return deps.t("capture.partialSavedTitle");
    if (deps.captureStatus.value.state === "failed") return deps.t("capture.failed");
    if (deps.captureStatus.value.state === "cancelled") return deps.t("capture.cancelled");
    if (deps.captureStatus.value.state === "stopping") return deps.t("capture.stopping");
    return deps.t("capture.running");
  });
  const captureSubtitle = computed(() => {
    if (!deps.captureStatus.value) {
      return deps.summary.value?.last_run
        ? importSummary(deps.summary.value.last_run)
        : deps.t("capture.subtitleDefault");
    }
    if (deps.captureStatus.value.import_report) return importSummary(deps.captureStatus.value.import_report);
    if (deps.captureStatus.value.error) return deps.captureStatus.value.error.message;
    return deps.t("capture.recordsSeen", { count: deps.captureStatus.value.records_count });
  });
  const autoPageStatusLine = computed(() => {
    const auto = deps.captureStatus.value?.auto_page;
    if (!auto) return "";
    if (auto.state === "partial") {
      return deps.t("capture.autoPagePartial", { count: auto.visited_pages });
    }
    if (auto.state !== "running") return auto.message;
    const page = auto.current_page !== null && auto.total_pages !== null
      ? ` ${deps.t("capture.page", { current: auto.current_page, total: auto.total_pages })}`
      : "";
    const pool = auto.pool ? ` ${auto.pool}` : "";
    return `${auto.message}${pool}${page}`;
  });
  const autoPagePoolSummary = computed(() => {
    const auto = deps.captureStatus.value?.auto_page;
    if (!auto || auto.state === "running" || auto.state === "draining") return null;
    return {
      completed: auto.completed_pools.length,
      skipped: auto.skipped_pools.length,
    };
  });
  function importSummary(report: ImportReport) {
    const summary = deps.t("capture.summary", { inserted: report.records_inserted, skipped: report.records_skipped });
    return summary + manualSummary(deps.t, report) + saveWarning(deps.t, report.warnings);
  }
  const captureModeLabel = computed(() =>
    formatCaptureMode(deps.captureStatus.value?.mode ?? deps.captureMode.value, deps.t),
  );

  return {
    activeProfile,
    allPoolSummaries,
    bannerSummaries,
    selectedPoolBannerSummaries,
    selectedSummary,
    recordPageStart,
    recordPageEnd,
    recordPageCount,
    canPrevPage,
    canNextPage,
    canFirstPage,
    canLastPage,
    bannersForRecordKind,
    isCaptureActive,
    isDiagnosticActive,
    isWorkflowBusy,
    captureTitle,
    captureSubtitle,
    autoPageStatusLine,
    autoPagePoolSummary,
    captureModeLabel,
  };
}
