import { computed, ref } from "vue";
import { api, type PoolKind, type UserCatalog, type UserChange, type UserProblem } from "../../api";
import type { AppState } from "../../app/useApp";
import { showToast } from "../../app/toast";
import { periodLabel, shortDate } from "./manualText";

type CatalogItem = UserCatalog["items"][number];
export type CatalogOccurrence = UserCatalog["occurrences"][number];

export function useManualStore(app: AppState) {
  const catalog = ref<UserCatalog | null>(null);
  const items = computed(() => new Map((catalog.value?.items ?? []).map((item) => [item.item_id, item])));
  const occurrences = computed(() => new Map((catalog.value?.occurrences ?? []).map((occ) => [occ.occurrence_id, occ])));
  const multiYear = computed(() => new Set(catalog.value?.occurrences.map((occ) => occ.active_from?.slice(0, 4))).size > 1);

  async function load() {
    catalog.value = await api.userCatalog(app.activeProfileName, app.locale);
    await app.resolveAssetRefs(catalog.value.items.map((entry) => entry.asset_refs));
  }

  const item = (id: string | null | undefined): CatalogItem | undefined => (id ? items.value.get(id) : undefined);
  const image = (id: string) => app.itemVisualUrl({ item_asset_refs: item(id)?.asset_refs ?? {} });
  const occurrence = (id: string | null | undefined) => (id ? occurrences.value.get(id) : undefined);
  const pool = (kind: PoolKind) => catalog.value?.pools.find((entry) => entry.pool_kind === kind);
  const period = (occ: { active_from?: string | null; active_until?: string | null } | undefined) =>
    periodLabel(occ?.active_from, occ?.active_until, multiYear.value);

  function isFive(kind: PoolKind, id: string | null | undefined) {
    const entry = item(id);
    return entry?.rarity === 5 && entry.item_kind === (kind === "fork_lottery" ? "fork" : "character");
  }

  function problemText(problem: UserProblem) {
    if (problem.code === "range") {
      const date = (value?: number | string) => (typeof value === "string" ? shortDate(value) : String(value ?? ""));
      return app.t("manual.problem.range", { min: date(problem.min), max: date(problem.max) });
    }
    if (problem.code === "occurrence") {
      const list = (problem.occurrences ?? []).map((id) => period(occurrence(id))).join(app.t("manual.listSeparator"));
      return app.t("manual.problem.only", { list });
    }
    if (problem.code === "needs_time") return app.t("manual.problem.needsTime");
    if (problem.code === "format") return app.t(problem.field === "time" ? "manual.problem.format" : "manual.problem.number");
    return "";
  }

  async function apply(change: UserChange, done: string, options: { toast: boolean; afterUndo?: () => void }) {
    try {
      return await app.applyChange(change, done, options);
    } catch (error) {
      showToast(app.t("manual.toast.failed", { reason: app.formatError(error) }));
      return null;
    }
  }

  return { catalog, image, item, occurrence, pool, period, multiYear, isFive, problemText, load, apply };
}

export type ManualStore = ReturnType<typeof useManualStore>;
