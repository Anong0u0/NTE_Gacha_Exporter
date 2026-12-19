import { ref } from "vue";
import type { PoolKind } from "../api";

export type ManualDialogTarget =
  | { mode: "add" }
  | { mode: "import" }
  | { mode: "edit"; recordId: string }
  | { mode: "pity"; poolKind: PoolKind };

export type ManualDialogState = { target: ManualDialogTarget; draft: object | null; key: number };

export const manualDialog = ref<ManualDialogState | null>(null);
let openCount = 0;

export function openManualDialog(target: ManualDialogTarget, draft: object | null = null) {
  openCount += 1;
  manualDialog.value = { target, draft, key: openCount };
}

export function closeManualDialog() {
  manualDialog.value = null;
}
