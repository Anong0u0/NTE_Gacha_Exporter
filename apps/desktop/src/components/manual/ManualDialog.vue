<script setup lang="ts">
import { X } from "lucide-vue-next";
import { computed, ref, watch } from "vue";
import { useAppContext } from "../../app/context";
import { useModalKeys } from "../../app/modalKeys";
import { closeManualDialog, manualDialog } from "../../app/manualDialog";
import ManualEntry from "./ManualEntry.vue";
import ManualImport from "./ManualImport.vue";
import { useManualStore } from "./manualStore";
import { useEntry, type EntryForm } from "./useEntry";

const app = useAppContext();
const store = useManualStore(app);
const entry = useEntry(app, store);
const tab = ref<"one" | "many">("one");
const dialogEl = ref<HTMLFormElement | null>(null);
const loaded = computed(() => Boolean(store.catalog.value));
const opening = ref(false);
const titles = { add: "manual.title.add", manual: "manual.title.edit", game: "manual.title.game", pity: "manual.title.pity" } as const;
const title = computed(() => (opening.value ? "" : app.t(tab.value === "many" ? "manual.title.add" : titles[entry.form.mode])));
const tabs = computed(() => !["edit", "pity"].includes(manualDialog.value?.target.mode ?? ""));

watch(
  () => manualDialog.value?.key,
  async (key) => {
    const state = manualDialog.value;
    if (!key || !state) return;
    tab.value = state.target.mode === "import" ? "many" : "one";
    opening.value = true;
    entry.clear();
    try {
      await store.load();
    } catch (error) {
      app.errorText = app.formatError(error);
      return closeManualDialog();
    }
    if (tab.value === "one") await entry.start(state.target, state.draft as EntryForm | null);
    opening.value = false;
  },
  { immediate: true },
);

function setTab(next: "one" | "many") {
  if (next === tab.value) return;
  tab.value = next;
  if (next === "one") void entry.start({ mode: "add" }, null, entry.form.pool);
}

function close() {
  if (tab.value === "one") entry.close();
  else closeManualDialog();
}

// Close only when the press and the release are both on the backdrop, so a text selection dragged out does not close it.
let pressedOutside = false;
function onBackdropDown(event: PointerEvent) {
  pressedOutside = event.target === event.currentTarget;
}
function onBackdropClick(event: MouseEvent) {
  if (pressedOutside && event.target === event.currentTarget) close();
}

useModalKeys(dialogEl, close);
</script>

<template>
  <Teleport to="body">
    <div v-if="manualDialog" class="update-dialog-backdrop manual-backdrop" @pointerdown="onBackdropDown" @click="onBackdropClick">
      <form
        ref="dialogEl"
        class="update-dialog manual-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="manual-dialog-title"
        novalidate
        data-agent-id="manual-dialog"
        @submit.prevent="tab === 'one' && entry.save()"
      >
        <header class="update-dialog-head">
          <h2 id="manual-dialog-title">{{ title }}</h2>
          <div v-if="tabs" class="segmented manual-tabs" role="tablist">
            <button
              v-for="name in ['one', 'many'] as const"
              :key="name"
              type="button"
              role="tab"
              :class="{ active: tab === name }"
              :aria-selected="tab === name"
              :data-agent-id="`manual-tab-${name}`"
              @click="setTab(name)"
            >
              {{ app.t(name === "one" ? "manual.tab.one" : "manual.tab.many") }}
            </button>
          </div>
          <button type="button" class="icon-button" :title="app.t('common.close')" :aria-label="app.t('common.close')" data-agent-id="manual-close" @click="close">
            <X :size="17" />
          </button>
        </header>
        <template v-if="loaded">
          <ManualEntry v-if="tab === 'one'" :entry="entry" :store="store" />
          <ManualImport v-else :store="store" />
        </template>
      </form>
    </div>
  </Teleport>
</template>
