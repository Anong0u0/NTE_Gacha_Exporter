import { nextTick, ref, watch, type Ref } from "vue";

import { api, type PoolKind, type RecordFilter } from "../api";
import type { ViewId } from "./navigation";
import type { PoolKindFilter } from "./options";
import { recordFocus } from "./recordFocus";

type RecordJumpDeps = {
  activeView: Ref<ViewId>;
  activeProfileName: Ref<string>;
  locale: Ref<string>;
  recordPoolKind: Ref<PoolKindFilter>;
  search: Ref<string>;
  pageSize: Ref<number>;
  pageIndex: Ref<number>;
  currentRecordFilter(): RecordFilter;
  withApplyingRecordPrefs(callback: () => void): void;
  clearRecordConditions(): void;
  normalizeRecordFilterSelection(): void;
  saveRecordViewPrefs(): void;
  loadRecords(): Promise<void>;
};

export function createRecordJump(deps: RecordJumpDeps) {
  const hotRecordId = ref<string | null>(null);

  watch(recordFocus, (focus) => {
    if (focus) void jumpToRecord(focus.id, focus.poolKind);
  });

  async function jumpToRecord(id: string, poolKind: PoolKind) {
    recordFocus.value = null;
    hotRecordId.value = null;
    deps.withApplyingRecordPrefs(() => {
      deps.activeView.value = "records";
      if (deps.recordPoolKind.value !== "all" && deps.recordPoolKind.value !== poolKind) deps.recordPoolKind.value = "all";
    });
    deps.normalizeRecordFilterSelection();
    const position = () => api.recordPosition(deps.activeProfileName.value, deps.currentRecordFilter(), id, deps.locale.value);
    let index = await position();
    if (index == null && deps.search.value) {
      deps.withApplyingRecordPrefs(() => {
        deps.search.value = "";
      });
      index = await position();
    }
    if (index == null) {
      deps.withApplyingRecordPrefs(deps.clearRecordConditions);
      index = await position();
    }
    if (index != null) {
      const page = Math.floor(index / deps.pageSize.value);
      deps.withApplyingRecordPrefs(() => {
        deps.pageIndex.value = page;
      });
    }
    deps.saveRecordViewPrefs();
    await deps.loadRecords();
    if (index == null) return;
    hotRecordId.value = id;
    await nextTick();
    const key = CSS.escape(id);
    document.querySelector(`[data-agent-id="records-history"] :is([data-record-id="${key}"], [data-manual-id="${key}"], [data-row-id="${key}"])`)?.scrollIntoView({ block: "center" });
  }

  return { hotRecordId };
}
