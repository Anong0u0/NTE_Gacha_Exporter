import { ref } from "vue";

export type ToastAction = { label: string; run: () => void | Promise<void> };
export type Toast = { id: number; text: string; actions: ToastAction[] };

export const toast = ref<Toast | null>(null);
let nextId = 0;

export function showToast(text: string, actions: ToastAction[] = []) {
  nextId += 1;
  toast.value = { id: nextId, text, actions };
}

export function hideToast() {
  toast.value = null;
}
