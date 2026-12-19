<script setup lang="ts">
import { Calendar } from "lucide-vue-next";
import { computed, ref } from "vue";
import { useAppContext } from "../../app/context";
import type { ManualStore } from "./manualStore";
import type { Entry, EntryForm } from "./useEntry";

const props = defineProps<{ entry: Entry; store: ManualStore }>();
const app = useAppContext();
const calendar = ref<HTMLInputElement | null>(null);
const form = computed(() => props.entry.form);
const catalog = computed(() => props.store.catalog.value!);
const pool = computed(() => props.store.pool(form.value.pool)!);
const fork = computed(() => form.value.pool === "fork_lottery");
const invalid = (field: string) => props.entry.problem?.field === field;

const pullsPlaceholder = computed(() => {
  if (!props.entry.five) return "-";
  const focus = props.entry.focusRecord;
  if (form.value.mode !== "game" || !focus) return "?";
  return app.formatPity(focus);
});
const autoPlaceholder = (field: "five" | "four") => {
  const value = props.entry.pityRow?.[field];
  return form.value[field] === "" && value != null ? app.t("manual.auto", { n: value }) : "";
};

function setDigits(field: keyof Pick<EntryForm, "pulls" | "points" | "five" | "four">, event: Event) {
  const input = event.target as HTMLInputElement;
  const digits = input.value.replace(/\D/g, "");
  const value = field === "four" ? digits : digits.replace(/^0+(?=\d)/, "").replace(/^0$/, field === "five" ? "0" : "");
  input.value = value;
  form.value[field] = value;
}

function onTimeInput() {
  form.value.bad = false;
}

function onTimeChange() {
  if (props.entry.parsed) form.value.when = props.entry.parsed;
  else if (form.value.when.trim()) form.value.bad = true;
}

function openCalendar() {
  calendar.value?.showPicker?.();
}

function pickDate() {
  const day = calendar.value?.value;
  if (!day) return;
  form.value.when = day + (props.entry.parsed?.slice(10) ?? "");
  form.value.bad = false;
}
</script>

<template>
  <div class="manual-fields">
    <template v-if="form.mode === 'pity'">
      <div class="manual-field">
        <label for="manual-five">{{ app.t("manual.field.five") }}</label>
        <div class="manual-number">
          <input id="manual-five" :value="form.five" :placeholder="autoPlaceholder('five')" inputmode="numeric" maxlength="2" autocomplete="off" aria-describedby="manual-help" :aria-invalid="invalid('five')" @input="setDigits('five', $event)" />
          <span>/ {{ pool.hard_pity }}</span>
        </div>
      </div>
      <div class="manual-field">
        <label for="manual-four">{{ app.t(fork ? "manual.field.fourPity" : "manual.field.gift") }}</label>
        <div class="manual-number">
          <input id="manual-four" :value="form.four" :placeholder="autoPlaceholder('four')" inputmode="numeric" maxlength="1" autocomplete="off" aria-describedby="manual-help" :aria-invalid="invalid('four')" @input="setDigits('four', $event)" />
          <span>/ {{ pool.ten_pull_size }}</span>
        </div>
      </div>
    </template>
    <template v-else>
      <div class="manual-field span">
        <label for="manual-when">{{ app.t("manual.field.time") }}<small v-if="entry.timeRequired || form.mode === 'game'">{{ app.t("manual.field.required") }}</small></label>
        <div class="manual-when">
          <input
            id="manual-when"
            v-model="form.when"
            placeholder="2026-05-08 21:14"
            autocomplete="off"
            aria-describedby="manual-help"
            :aria-invalid="invalid('time')"
            @input="onTimeInput"
            @change="onTimeChange"
          />
          <button type="button" class="icon-button" :title="app.t('manual.calendar')" :aria-label="app.t('manual.calendar')" @click="openCalendar">
            <Calendar :size="16" />
          </button>
          <input ref="calendar" class="manual-calendar" type="date" tabindex="-1" aria-hidden="true" :min="catalog.opened" :max="catalog.today" @change="pickDate" />
        </div>
      </div>
      <div class="manual-field">
        <label for="manual-pulls">{{ app.t("manual.field.pulls") }}</label>
        <div class="manual-number">
          <input
            id="manual-pulls"
            :value="form.pulls"
            :placeholder="pullsPlaceholder"
            :disabled="!entry.five"
            inputmode="numeric"
            maxlength="3"
            autocomplete="off"
            aria-describedby="manual-help"
            :aria-invalid="invalid('pulls')"
            @input="setDigits('pulls', $event)"
          />
          <span>{{ app.t("manual.unit.pulls") }}</span>
        </div>
      </div>
      <div class="manual-field">
        <label for="manual-points">{{ app.t("manual.field.rollPoints") }}</label>
        <div class="manual-number">
          <input
            id="manual-points"
            :value="form.points"
            :placeholder="pool.accepts_roll_points ? '' : '-'"
            :disabled="!pool.accepts_roll_points || form.mode === 'game'"
            inputmode="numeric"
            maxlength="2"
            autocomplete="off"
            aria-describedby="manual-help"
            :aria-invalid="invalid('roll_points')"
            @input="setDigits('points', $event)"
          />
        </div>
      </div>
      <p v-if="form.mode === 'game' && form.origin?.edited" class="manual-original span">
        {{ app.t("manual.original", { name: form.origin.name, time: form.origin.time ?? "" }) }}
      </p>
    </template>
    <small id="manual-help" class="manual-help span" :data-field="entry.problem?.field" aria-live="polite">{{ entry.problem?.text ?? "" }}</small>
  </div>
</template>
