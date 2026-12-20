import { watch, type Ref } from "vue";

import {
  api,
  type BannerSummary,
  type DashboardOverview,
  type DashboardSelection,
  type DashboardSelectionDetail,
  type PoolKind,
} from "../api";

type DashboardActionDeps = {
  activeProfileName: Ref<string>;
  locale: Ref<string>;
  summary: Ref<DashboardOverview | null>;
  selectedPoolKind: Ref<PoolKind>;
  selectedDashboardScope: Ref<DashboardSelection>;
  detail: Ref<DashboardSelectionDetail | null>;
  detailLoading: Ref<boolean>;
  errorText: Ref<string>;
  prepareBannerImages(poolKind: PoolKind): void;
  prepareFiveStarImages(poolKind: PoolKind, detail: DashboardSelectionDetail): void;
  formatError(error: unknown): string;
};

export function scopeKey(scope: DashboardSelection) {
  return scope.kind === "pool_kind" ? scope.pool_kind : `${scope.pool_kind}:${scope.occurrence_id}`;
}

export function createDashboardActions(deps: DashboardActionDeps) {
  let detailLoadId = 0;
  const details = new Map<string, DashboardSelectionDetail | Promise<DashboardSelectionDetail>>();
  let day = "";

  watch([deps.activeProfileName, deps.locale], () => {
    ++detailLoadId;
    details.clear();
    deps.detail.value = null;
    deps.detailLoading.value = false;
  }, { flush: "sync" });

  function resetDetails(scope: DashboardSelection, detail: DashboardSelectionDetail) {
    ++detailLoadId;
    day = new Date().toDateString();
    details.clear();
    details.set(scopeKey(scope), detail);
    deps.detail.value = detail;
    deps.detailLoading.value = false;
  }

  function normalizeDashboardScope(fallbackPoolKind?: PoolKind) {
    const scope = deps.selectedDashboardScope.value;
    if (scope.kind === "banner_occurrence") {
      const banner = deps.summary.value?.banner_occurrences.find(
        (item) => item.occurrence_id === scope.occurrence_id,
      );
      if (banner) {
        deps.selectedPoolKind.value = banner.pool_kind;
        deps.selectedDashboardScope.value = {
          kind: "banner_occurrence",
          pool_kind: banner.pool_kind,
          occurrence_id: banner.occurrence_id,
        };
        return;
      }
    }
    const poolKind = deps.summary.value?.pool_kinds.some((pool) => pool.pool_kind === scope.pool_kind)
      ? scope.pool_kind
      : (fallbackPoolKind ?? deps.selectedPoolKind.value);
    deps.selectedPoolKind.value = poolKind;
    deps.selectedDashboardScope.value = { kind: "pool_kind", pool_kind: poolKind };
  }

  function scopeFor(target: PoolKind | BannerSummary): DashboardSelection {
    return typeof target === "string"
      ? { kind: "pool_kind", pool_kind: target }
      : { kind: "banner_occurrence", pool_kind: target.pool_kind, occurrence_id: target.occurrence_id };
  }

  function selectDashboardScope(target: PoolKind | BannerSummary) {
    const scope = scopeFor(target);
    deps.selectedPoolKind.value = scope.pool_kind;
    deps.selectedDashboardScope.value = scope;
    void loadDetail().catch(handleDetailError);
  }

  // Start loading on pointerdown or Space keydown. The native click on release
  // commits the selection and reuses the request even if it is still pending.
  function prepareDashboardSelection(target: PoolKind | BannerSummary) {
    if (deps.activeProfileName.value) getDetail(scopeFor(target), true);
  }

  function getDetail(scope: DashboardSelection, prefetch = false) {
    const key = scopeKey(scope);
    const today = new Date().toDateString();
    if (today !== day) {
      details.clear();
      day = today;
    }
    const cached = details.get(key);
    if (cached) return cached;

    const pending = api.dashboardScopeDetail(deps.activeProfileName.value, scope, deps.locale.value);
    details.set(key, pending);
    // The overview already has the thumbnails, so decode them while the detail is in flight.
    if (scope.kind === "pool_kind") deps.prepareBannerImages(scope.pool_kind);
    pending.then((detail) => {
      if (details.get(key) !== pending) return;
      details.set(key, detail);
      if (prefetch || key === scopeKey(deps.selectedDashboardScope.value)) {
        deps.prepareFiveStarImages(scope.pool_kind, detail);
      }
    }, () => {
      if (details.get(key) === pending) details.delete(key);
    });
    return pending;
  }

  function isSelectedDashboardPool(poolKind: PoolKind) {
    const scope = deps.selectedDashboardScope.value;
    return scope.pool_kind === poolKind;
  }

  function isSelectedDashboardBanner(occurrenceId: string) {
    const scope = deps.selectedDashboardScope.value;
    return scope.kind === "banner_occurrence" && scope.occurrence_id === occurrenceId;
  }

  function handleDetailError(error: unknown) {
    deps.errorText.value = deps.formatError(error);
  }

  async function loadDetail() {
    if (!deps.activeProfileName.value) {
      deps.detail.value = null;
      deps.detailLoading.value = false;
      return;
    }
    const requestId = ++detailLoadId;
    const profileName = deps.activeProfileName.value;
    const requestLocale = deps.locale.value;
    const requestScope = deps.selectedDashboardScope.value;
    const key = scopeKey(requestScope);
    const result = getDetail(requestScope);
    deps.errorText.value = "";
    if (!(result instanceof Promise)) {
      deps.detail.value = result;
      deps.detailLoading.value = false;
      return;
    }
    const isCurrent = () => requestId === detailLoadId
      && profileName === deps.activeProfileName.value
      && requestLocale === deps.locale.value
      && key === scopeKey(deps.selectedDashboardScope.value);
    deps.detail.value = null;
    deps.detailLoading.value = true;
    try {
      const nextDetail = await result;
      if (isCurrent()) deps.detail.value = nextDetail;
    } catch (error) {
      if (isCurrent()) throw error;
    } finally {
      if (isCurrent()) deps.detailLoading.value = false;
    }
  }

  return {
    resetDetails,
    normalizeDashboardScope,
    prepareDashboardSelection,
    selectDashboardScope,
    isSelectedDashboardPool,
    isSelectedDashboardBanner,
    loadDetail,
  };
}
