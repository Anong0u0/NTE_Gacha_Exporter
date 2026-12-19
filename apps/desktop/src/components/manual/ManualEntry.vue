<script setup lang="ts">
import { EyeOff, RotateCcw, Trash2, Undo2 } from "lucide-vue-next";
import { computed } from "vue";
import { useAppContext } from "../../app/context";
import { closeManualDialog } from "../../app/manualDialog";
import EntryFields from "./EntryFields.vue";
import EntryTimeline from "./EntryTimeline.vue";
import ItemPicker from "./ItemPicker.vue";
import type { ManualStore } from "./manualStore";
import type { Entry } from "./useEntry";

const props = defineProps<{ entry: Entry; store: ManualStore }>();
const app = useAppContext();
const form = computed(() => props.entry.form);
const pitySet = computed(() => Boolean(props.store.catalog.value?.user.current_pity[form.value.pool]));
const record = computed(() => {
  const row = props.entry.focusRecord;
  const user = props.store.catalog.value?.user;
  const id = form.value.editId!;
  const item = form.value.mode === "game"
    ? (user?.edits[id]?.item_id ?? form.value.origin?.item ?? null)
    : (user?.manual.find((entry) => entry.id === id)?.item_id ?? null);
  return row ? { ...row, record_id: id, item_name: props.entry.itemName(item) } : null;
});

function run(action: () => Promise<void>) {
  closeManualDialog();
  void action();
}
</script>

<template>
  <div class="update-dialog-body manual-body manual-entry">
    <ItemPicker :entry="entry" :store="store" />
    <div class="manual-side">
      <EntryFields :entry="entry" :store="store" />
      <EntryTimeline :entry="entry" :store="store" />
    </div>
  </div>
  <footer class="update-dialog-actions">
    <div>
      <button v-if="form.mode === 'manual'" type="button" class="danger" :disabled="!record" data-agent-id="manual-delete" @click="run(() => app.deleteManualRecord(record!))">
        <Trash2 :size="16" />
        <span>{{ app.t("common.delete") }}</span>
      </button>
      <template v-else-if="form.mode === 'game'">
        <button type="button" :disabled="!record" data-agent-id="manual-hide" @click="run(() => app.setRecordHidden(record!, true))">
          <EyeOff :size="16" />
          <span>{{ app.t("records.hide") }}</span>
        </button>
        <button v-if="form.origin?.edited" type="button" :disabled="!record" data-agent-id="manual-revert" @click="run(() => app.revertRecord(record!))">
          <Undo2 :size="16" />
          <span>{{ app.t("records.revert") }}</span>
        </button>
      </template>
      <button v-else-if="form.mode === 'pity' && pitySet" type="button" data-agent-id="manual-pity-auto" @click="run(() => app.resetCurrentPity(form.pool))">
        <RotateCcw :size="16" />
        <span>{{ app.t("records.resetPity") }}</span>
      </button>
    </div>
    <div>
      <button type="button" data-agent-id="manual-cancel" @click="entry.close()">{{ app.t(form.row ? "common.cancel" : "common.close") }}</button>
      <button type="submit" class="primary" :disabled="!entry.ready" data-agent-id="manual-submit">
        {{ app.t(form.mode === "add" ? "manual.add" : "common.save") }}
      </button>
    </div>
  </footer>
</template>
