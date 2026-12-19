import { ref } from "vue";
import type { PoolKind } from "../api";

export const recordFocus = ref<{ id: string; poolKind: PoolKind } | null>(null);

export function focusRecord(id: string, poolKind: PoolKind) {
  recordFocus.value = { id, poolKind };
}
