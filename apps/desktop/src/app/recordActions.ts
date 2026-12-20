import type { Ref } from "vue";

import { api, type DisplayRecord, type PoolKind, type UserChange } from "../api";
import type { I18nKey } from "./i18n";
import { focusRecord } from "./recordFocus";
import { showToast, type ToastAction } from "./toast";

type RecordActionDeps = {
  activeProfileName: Ref<string>;
  locale: Ref<string>;
  runTask(done: string, task: () => Promise<unknown>): Promise<void>;
  refreshAll(): Promise<void>;
  t(key: I18nKey, params?: Record<string, string | number | boolean | null | undefined>): string;
};

export function createRecordActions(deps: RecordActionDeps) {
  async function save(profileName: string, change: UserChange) {
    const result = await api.userApply(profileName, change, deps.locale.value);
    await deps.refreshAll();
    return result;
  }

  function undoAction(profileName: string, undo: UserChange, afterUndo?: () => void): ToastAction {
    const run = () =>
      deps.runTask(deps.t("records.toastUndone"), async () => {
        await save(profileName, undo);
        afterUndo?.();
      });
    return { label: deps.t("records.undo"), run };
  }

  async function applyChange(change: UserChange, done: string, options: { toast?: boolean; afterUndo?: () => void } = {}) {
    const profileName = deps.activeProfileName.value;
    const result = await save(profileName, change);
    if (options.toast !== false) showToast(done, [undoAction(profileName, result.undo, options.afterUndo)]);
    return result;
  }

  function applyWithUndo(change: UserChange, done: string) {
    return deps.runTask(done, () => applyChange(change, done));
  }

  function setRecordHidden(record: DisplayRecord, hidden: boolean) {
    const done = deps.t(hidden ? "records.toastHidden" : "records.toastUnhidden", { name: record.item_name });
    return applyWithUndo({ kind: "set_hidden", record_id: record.record_id, hidden }, done);
  }

  function deleteManualRecord(record: DisplayRecord) {
    const done = deps.t("records.toastDeleted", { name: record.item_name });
    const back = () => focusRecord(record.record_id, record.pool_kind);
    return deps.runTask(done, async () => {
      const profileName = deps.activeProfileName.value;
      const { undo } = await save(profileName, { kind: "delete_manual", id: record.matched_manual_id ?? record.record_id });
      const batch = undo.kind === "put_manual" ? undo.record.batch : null;
      const peers = batch ? (await api.userCatalog(profileName, deps.locale.value)).user.manual.filter((manual) => manual.batch === batch) : [];
      const restore = undoAction(profileName, undo, back);
      if (!peers.length) {
        showToast(done, [restore]);
        return;
      }
      const doneAll = deps.t("records.toastDeletedCount", { count: peers.length + 1 });
      const deleteAll = () =>
        deps.runTask(doneAll, async () => {
          const rest = await save(profileName, { kind: "batch", changes: peers.map((manual) => ({ kind: "delete_manual", id: manual.id })) });
          showToast(doneAll, [undoAction(profileName, { kind: "batch", changes: [rest.undo, undo] }, back)]);
        });
      showToast(done, [restore, { label: deps.t("records.deleteBatch", { count: peers.length }), run: deleteAll }]);
    });
  }

  function revertRecord(record: DisplayRecord) {
    const name = record.original?.item_name ?? record.item_name;
    return applyWithUndo(
      { kind: "edit_game", record_id: record.record_id, item_id: null, time: null, five_pulls: null },
      deps.t("records.toastReverted", { name }),
    );
  }

  function resetCurrentPity(poolKind: PoolKind) {
    return applyWithUndo({ kind: "set_current_pity", pool_kind: poolKind, value: null }, deps.t("records.toastPityReset"));
  }

  return { applyChange, setRecordHidden, deleteManualRecord, revertRecord, resetCurrentPity };
}
