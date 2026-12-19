import { onBeforeUnmount, onMounted, type Ref } from "vue";

export function useModalKeys(dialogEl: Ref<HTMLElement | null>, close: () => void) {
  function onKeydown(event: KeyboardEvent) {
    if (!dialogEl.value) return;
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    }
    if (event.key !== "Tab") return;
    const focusable = [...dialogEl.value.querySelectorAll<HTMLElement>("button:not(:disabled), input:not(:disabled):not([tabindex='-1']), textarea")]
      .filter((element) => element.offsetParent);
    const [from, to] = event.shiftKey ? [focusable[0], focusable.at(-1)] : [focusable.at(-1), focusable[0]];
    if (document.activeElement !== from) return;
    event.preventDefault();
    to?.focus();
  }
  onMounted(() => document.addEventListener("keydown", onKeydown));
  onBeforeUnmount(() => document.removeEventListener("keydown", onKeydown));
}
