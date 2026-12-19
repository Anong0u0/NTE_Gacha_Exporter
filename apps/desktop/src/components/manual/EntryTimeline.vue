<script setup lang="ts">
import { Hourglass, Pencil, TriangleAlert } from "lucide-vue-next";
import { computed, nextTick, ref, watch } from "vue";
import type { DisplayRecord, PityView } from "../../api";
import { useAppContext } from "../../app/context";
import { pityLabel, pityView } from "../../app/viewHelpers";
import PullTotal from "./PullTotal.vue";
import type { ManualStore } from "./manualStore";
import { shortDate, shortName } from "./manualText";
import type { Entry } from "./useEntry";

type Line =
  | { key: string; cut: true }
  | { key: string; cut: false; record: DisplayRecord; role: "me" | "dup" | "last" | ""; five: boolean; before: PityView | null; count: number };

const props = defineProps<{ entry: Entry; store: ManualStore }>();
const app = useAppContext();
const seat = ref<HTMLElement | null>(null);
const form = computed(() => props.entry.form);
const preview = computed(() => props.entry.current);
const pity = computed(() => form.value.mode === "pity");
const cut = computed(() => props.store.pool(form.value.pool)?.game_from ?? null);
const fork = computed(() => form.value.pool === "fork_lottery");

const fromTo = (before: number | string, after: number | string) => (before === after ? String(after) : `${before}→${after}`);

function isOld(record: DisplayRecord) {
  if (!cut.value) return false;
  const at = record.time ? (record.time.length === 10 ? `${record.time} 00:00:00` : record.time) : (record.banner_occurrence.active_from ?? "");
  return at < cut.value;
}

const lines = computed<Line[]>(() => {
  const out: Line[] = [];
  let past = !cut.value;
  let previous: Extract<Line, { cut: false }> | null = null;
  for (const item of preview.value?.timeline ?? []) {
    if (item.row.kind !== "record") continue;
    const record = item.row.record;
    const role = item.role === "focus" ? "me" : item.role === "last" ? "last" : item.role === "same" ? "dup" : item.role === "five" ? "" : null;
    if (role === null) continue;
    if (!past && isOld(record)) {
      out.push({ key: "cut", cut: true });
      past = true;
      previous = null;
    }
    const five = record.derived.hit_rarity === 5;
    if (role === "dup" && !five && previous?.role === "dup" && previous.record.item_id === record.item_id) {
      previous.count += 1;
      continue;
    }
    previous = { key: record.record_id, cut: false, record, role, five, before: item.before, count: 1 };
    out.push(previous);
  }
  if (!past) out.push({ key: "cut", cut: true });
  return out;
});

const chips = computed(() => ({
  me: app.t(form.value.mode === "add" ? "manual.chip.add" : "manual.chip.edit"),
  dup: app.t("manual.chip.same"),
  last: app.t(form.value.last?.added ? "manual.chip.added" : "manual.chip.saved"),
}));

function when(record: DisplayRecord) {
  return record.time ? record.time.slice(0, 16) : props.store.period(record.banner_occurrence);
}

const changes = computed(() => preview.value?.effects ?? []);
const pityChanged = computed(() => !pity.value && preview.value && preview.value.current_pity.before !== preview.value.current_pity.after);

watch(
  () => lines.value.map((line) => (line.cut ? "cut" : `${line.key}:${line.role}`)).join(),
  () =>
    void nextTick(() => {
      const box = seat.value;
      const target = box?.querySelector<HTMLElement>(".tl.me") ?? box?.querySelector<HTMLElement>(".tl.last");
      if (box && target) box.scrollTop = target.offsetTop - box.clientHeight / 2 + target.offsetHeight / 2;
    }),
);
</script>

<template>
  <div ref="seat" class="manual-timeline" :class="{ dim: entry.dim }" data-agent-id="manual-timeline">
    <div class="tl tail" :class="{ me: pity }" data-role="tail">
      <span class="five-wall-thumb"><Hourglass :size="22" /></span>
      <span class="tl-name">
        <b>{{ app.t("manual.currentPity") }}</b>
        <small>{{ app.t(fork ? "manual.field.fourPity" : "manual.field.gift") }} {{ entry.pityRow?.four ?? "-" }}/{{ store.pool(form.pool)?.ten_pull_size }}</small>
      </span>
      <span v-if="pity" class="derived-chip st-ok">{{ chips.me }}</span>
      <button
        v-else-if="!form.row"
        type="button"
        class="ghost"
        :title="app.t('manual.title.pity')"
        :aria-label="app.t('manual.title.pity')"
        data-agent-id="manual-pity-edit"
        @click="entry.startPity(form.pool, false)"
      >
        <Pencil :size="16" />
      </button>
      <span v-if="preview" class="five-wall-pity now">{{ fromTo(preview.current_pity.before, preview.current_pity.after) }}</span>
    </div>
    <template v-for="line in lines" :key="line.key">
      <div v-if="line.cut" class="tl-cut"><span>{{ app.t("manual.cut", { date: cut ? shortDate(cut, store.multiYear.value) : "" }) }}</span></div>
      <div v-else class="tl" :class="line.role" :data-role="line.role || null" :data-item-id="line.record.item_id">
        <span class="five-wall-thumb" :class="line.five ? '' : `rarity-${line.record.rarity}`">
          <img v-if="store.image(line.record.item_id)" :src="store.image(line.record.item_id)" alt="" />
          <span v-if="line.count > 1" class="five-wall-quantity">{{ line.count }}</span>
        </span>
        <span class="tl-name">
          <b>{{ shortName(line.record.item_name) }}</b>
          <small>{{ when(line.record) }}</small>
        </span>
        <span v-if="line.role" class="derived-chip" :class="line.role === 'dup' ? 'st-have' : 'st-ok'">{{ chips[line.role] }}</span>
        <span v-if="line.five" class="five-wall-pity" :class="app.fiveWallPityTone(pityView(line.record), form.pool)">
          {{ fromTo(pityLabel(line.before ?? pityView(line.record)), pityLabel(pityView(line.record))) }}
        </span>
        <span v-else-if="line.record.derived.counts_as_pull" class="tl-n">{{ app.t("manual.progress", { n: line.record.derived.pity_5_after }) }}</span>
      </div>
    </template>
    <div class="tl-end"><span>{{ app.t("manual.opened", { date: store.catalog.value ? shortDate(store.catalog.value.opened) : "" }) }}</span></div>
  </div>
  <div class="manual-effects" :class="{ dim: entry.dim }">
    <div v-if="preview && (changes.length || pityChanged)" class="manual-changes" :class="{ warn: preview.warn }" :data-warn="preview.warn">
      <TriangleAlert v-if="preview.warn" :size="16" />
      <span>{{ app.t("manual.changes") }}</span>
      <span v-for="effect in changes" :key="effect.record_id" class="manual-change">
        <img v-if="store.image(effect.item_id)" :src="store.image(effect.item_id)" alt="" />
        {{ shortName(effect.item_name) }} <b>{{ pityLabel(effect.before) }}→{{ pityLabel(effect.after) }}</b>
      </span>
      <span v-if="pityChanged" class="manual-change">
        <Hourglass :size="15" />
        {{ app.t("manual.currentPity") }} <b>{{ preview.current_pity.before }}→{{ preview.current_pity.after }}</b>
      </span>
    </div>
    <PullTotal v-if="preview" :before="preview.total_pulls.before" :after="preview.total_pulls.after" />
  </div>
</template>
