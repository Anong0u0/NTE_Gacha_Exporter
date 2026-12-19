<script setup lang="ts">
import { open } from "@tauri-apps/plugin-dialog";
import { ArrowLeft, Crown, FileUp, Square, SquareCheck } from "lucide-vue-next";
import { computed, nextTick, onMounted, ref } from "vue";
import { api, type ImportSource, type PoolKind, type TableImportPreview, type UserChange } from "../../api";
import { useAppContext } from "../../app/context";
import { closeManualDialog } from "../../app/manualDialog";
import { focusRecord } from "../../app/recordFocus";
import { showToast } from "../../app/toast";
import PullTotal from "./PullTotal.vue";
import type { ManualStore } from "./manualStore";
import { diffParts, parseTime, shortName } from "./manualText";

type Row = TableImportPreview["rows"][number];
type Status = Row["status"];

const props = defineProps<{ store: ManualStore }>();
const app = useAppContext();
const EXTENSIONS = ["csv", "tsv", "txt", "json", "jsonl"];
const FORMATS = EXTENSIONS.join(", ").toUpperCase();
const STATUSES: Status[] = ["new", "have", "check", "odd", "skip"];
const ORDER: Status[] = ["check", "odd", "new", "have", "skip"];
const STATUS_TEXT = {
  all: "common.all",
  new: "manual.status.new",
  have: "manual.status.have",
  check: "manual.status.check",
  odd: "manual.status.odd",
  skip: "manual.status.skip",
} as const;
const typed = ref("");
const source = ref<ImportSource | null>(null);
const result = ref<TableImportPreview | null>(null);
const total = ref<{ before: number; after: number } | null>(null);
const fixes = ref<Record<string, string>>({});
const shift = ref(0);
const suggested = ref<number | null>(null);
const oddAsNew = ref(false);
const filter = ref<Status | "all">("all");
const joining = ref(false);
let sequence = 0;

const segments = computed(() => {
  const counts = result.value?.counts;
  if (!counts) return [];
  return [
    { status: "all" as const, count: counts.all },
    ...STATUSES.filter((status) => counts[status] || status === "new").map((status) => ({ status, count: counts[status] })),
  ];
});
const rows = computed(() => {
  const all = result.value?.rows ?? [];
  return filter.value === "all" ? ORDER.flatMap((status) => all.filter((row) => row.status === status)) : all.filter((row) => row.status === filter.value);
});
const timed = computed(() => result.value?.rows.some((row) => row.time_text) ?? false);
const shiftShown = computed(() => shift.value || (!oddAsNew.value && result.value?.counts.odd ? suggested.value : null));

async function run() {
  if (!source.value) {
    result.value = null;
    return;
  }
  const sent = (sequence += 1);
  const request = { ...source.value, time_shift_hours: shift.value, odd_as_new: oddAsNew.value, fixes: fixes.value };
  let next: TableImportPreview;
  let sum: typeof total.value;
  try {
    next = await api.tableImportPreview(app.activeProfileName, request, app.locale);
    sum = next.counts.new ? (await api.userPreview(app.activeProfileName, next.changes, app.locale)).total_pulls : null;
  } catch (error) {
    showToast(app.formatError(error));
    return;
  }
  if (sent !== sequence) return;
  if (!shift.value) suggested.value = next.suggested_shift_hours;
  result.value = next;
  total.value = sum;
  if (filter.value !== "all" && !next.counts[filter.value]) filter.value = "all";
}

async function setSource(next: ImportSource | null) {
  if (next && (await importData(next))) return;
  source.value = next;
  fixes.value = {};
  shift.value = 0;
  oddAsNew.value = false;
  filter.value = "all";
  suggested.value = null;
  await run();
  if (suggested.value) {
    shift.value = suggested.value;
    await run();
  }
  if (!source.value) void nextTick(focusPaste);
}

function focusPaste() {
  document.getElementById("manual-paste")?.focus();
}

onMounted(focusPaste);

function onInput(event: Event) {
  if ((event as InputEvent).inputType === "insertFromPaste") void paste();
}

function paste() {
  return setSource(typed.value.trim() ? { text: typed.value, path: null } : null);
}

async function importData(next: ImportSource) {
  try {
    const report = await api.importData(app.activeProfileName, next, app.locale);
    if (!report) return false;
    closeManualDialog();
    await app.finishImport(report);
  } catch (error) {
    showToast(app.formatError(error));
  }
  return true;
}

async function pickFile() {
  const path = await open({
    title: app.t("manual.import.file"),
    multiple: false,
    filters: [{ name: FORMATS, extensions: EXTENSIONS }],
  });
  if (typeof path !== "string") return;
  await setSource({ text: "", path });
}

function again() {
  typed.value = "";
  void setSource(null);
}

const fullName = (row: Row, id: string) => (/[·•]/.test(row.item_text) ? (props.store.item(id)?.name ?? id) : shortName(props.store.item(id)?.name ?? id));

function setFix(row: Row, itemId: string) {
  const text = row.item_text;
  const next = { ...fixes.value };
  for (const other of result.value?.rows ?? []) if (other.item_text === text) next[String(other.line)] = itemId;
  fixes.value = next;
  void run();
}

function toggleShift() {
  shift.value = shift.value ? 0 : (suggested.value ?? 0);
  void run();
}

function toggleOdd() {
  oddAsNew.value = !oddAsNew.value;
  void run();
}

function lastPool(changes: UserChange): PoolKind | null {
  const last = changes.kind === "batch" ? changes.changes.at(-1) : changes;
  if (last?.kind === "put_manual") return last.record.pool_kind;
  return result.value?.rows.filter((row) => row.status === "new" && row.note === "pulls").at(-1)?.record?.pool_kind ?? null;
}

async function join() {
  if (!result.value?.counts.new) return;
  joining.value = true;
  const { changes } = result.value;
  const saved = await props.store.apply(changes, app.t("manual.toast.joined", { n: result.value.counts.new }), { toast: true });
  joining.value = false;
  if (!saved) return;
  closeManualDialog();
  const pool = lastPool(changes);
  if (saved.focus && pool) focusRecord(saved.focus, pool);
}

function skip(row: Row) {
  fixes.value = { ...fixes.value, [String(row.line)]: "" };
  void run();
}

function poolText(row: Row) {
  if (!row.record) return "-";
  const occ = props.store.occurrence(row.record.occurrence_id);
  const up = occ ? shortName(props.store.item(occ.rate_up_5[0])?.name ?? "") : "";
  return app.kindLabels[row.record.pool_kind] + (up ? ` · ${up}` : "");
}

const NOTE_TEXT = { gift: "records.rollGift", sleep: "records.rollSleep", hidden: "records.originHidden", pulls: "manual.import.pullsNote", replaces: "manual.import.replaces" } as const;

function itemText(row: Row) {
  const item = props.store.item(row.item_id);
  const count = row.record?.count && row.record.count > 1 ? ` x${row.record.count}` : "";
  const key = row.note && NOTE_TEXT[row.note];
  return `${item?.name ?? row.item_id}${count}${key ? ` (${app.t(key)})` : ""}`;
}

function whenText(row: Row) {
  return row.record?.time ?? (row.record?.pulls ? app.t("manual.import.pullsCell", { n: row.record.pulls }) : row.time_text || "-");
}

function checkText(row: Row) {
  if (row.problem) return props.store.problemText(row.problem) || app.t("manual.import.noTime");
  if (!row.time_text) return app.t("manual.import.noTime");
  if (!parseTime(row.time_text)) return app.t("manual.import.notDate");
  const { opened, today } = props.store.catalog.value!;
  return props.store.problemText({ field: "time", code: "range", min: opened, max: today });
}

const fixLabel = computed(() => app.t("manual.import.fixTo", { name: "\u0000" }).split("\u0000"));
</script>

<template>
  <div v-if="!result" class="update-dialog-body manual-body manual-paste">
    <textarea
      id="manual-paste"
      v-model="typed"
      :aria-label="app.t('manual.import.paste')"
      :placeholder="app.t('manual.import.placeholder')"
      data-agent-id="manual-import-text"
      @input="onInput"
    ></textarea>
    <div class="manual-example">
      <span><Crown :size="14" />{{ app.t("manual.import.onlyFive") }}</span>
      <div class="record-table">
        <div class="record-header"><span>{{ app.t("manual.import.itemName") }}</span><span>{{ app.t("manual.field.pulls") }}</span></div>
        <div class="record-line"><span>{{ app.t("manual.import.example1") }}</span><span>64</span></div>
        <div class="record-line"><span>{{ app.t("manual.import.example2") }}</span><span>71</span></div>
      </div>
    </div>
  </div>
  <div v-else class="update-dialog-body manual-body manual-preview">
    <div class="toolbar dense manual-status-bar">
      <div class="segmented" role="group" :aria-label="app.t('manual.import.filter')">
        <button
          v-for="segment in segments"
          :key="segment.status"
          type="button"
          :class="{ active: filter === segment.status }"
          :aria-pressed="filter === segment.status"
          :data-status="segment.status"
          @click="filter = segment.status"
        >
          {{ app.t(STATUS_TEXT[segment.status]) }}<b :class="`st-${segment.status}`">{{ segment.count }}</b>
        </button>
      </div>
      <button v-if="shiftShown" type="button" class="manual-toggle" :aria-pressed="Boolean(shift)" data-agent-id="manual-import-shift" @click="toggleShift">
        <SquareCheck v-if="shift" :size="16" /><Square v-else :size="16" />
        <span>{{ app.t("manual.import.shift", { hours: `${shiftShown > 0 ? "+" : "−"}${Math.abs(shiftShown)}` }) }}</span>
      </button>
      <button v-else-if="result.counts.odd || oddAsNew" type="button" class="manual-toggle" :aria-pressed="oddAsNew" data-agent-id="manual-import-odd" @click="toggleOdd">
        <SquareCheck v-if="oddAsNew" :size="16" /><Square v-else :size="16" />
        <span>{{ app.t("manual.import.oddAsNew") }}</span>
      </button>
      <span class="grow"></span>
      <PullTotal v-if="total" :before="total.before" :after="total.after" />
    </div>
    <div class="record-table manual-rows" data-agent-id="manual-import-rows">
      <div class="record-header">
        <span>{{ app.t("common.status") }}</span><span>{{ app.t(timed ? "common.time" : "manual.field.pulls") }}</span>
        <span>{{ app.t("common.banner") }}</span><span>{{ app.t("common.item") }}</span><span>{{ app.t("manual.import.rarity") }}</span>
      </div>
      <div v-for="row in rows" :key="row.line" class="record-line" :data-status="row.status" :data-line="row.line">
        <span><span class="derived-chip" :class="`st-${row.status}`">{{ app.t(STATUS_TEXT[row.status]) }}</span></span>
        <span v-if="row.status === 'check' && row.item_id">
          <span v-if="whenText(row) !== '-'" class="typo">{{ whenText(row) }}</span><small>{{ checkText(row) }}</small>
        </span>
        <span v-else>{{ whenText(row) }}</span>
        <span>{{ poolText(row) }}</span>
        <span v-if="row.item_id && row.status === 'check'" class="manual-fixes">
          <span>{{ itemText(row) }}</span>
          <button type="button" class="ghost" data-skip @click="skip(row)">{{ app.t("manual.import.skip") }}</button>
        </span>
        <span v-else-if="row.item_id">{{ itemText(row) }}</span>
        <span v-else class="manual-fixes">
          <span class="typo">
            <template v-if="row.suggestions.length">
              <template v-for="(part, index) in diffParts(row.item_text, fullName(row, row.suggestions[0])).a" :key="index"><mark v-if="index === 1 && part">{{ part }}</mark><template v-else>{{ part }}</template></template>
            </template>
            <template v-else>{{ row.item_text || "-" }}</template>
          </span>
          <button v-for="id in row.suggestions" :key="id" type="button" :data-fix="id" @click="setFix(row, id)">
            <span>{{ fixLabel[0] }}<template v-for="(part, index) in diffParts(row.item_text, fullName(row, id)).b" :key="index"><mark v-if="index === 1 && part">{{ part }}</mark><template v-else>{{ part }}</template></template>{{ fixLabel[1] }}</span>
          </button>
          <button v-if="row.status === 'check'" type="button" class="ghost" data-skip @click="setFix(row, '')">{{ app.t("manual.import.skip") }}</button>
        </span>
        <span class="record-rarity" :class="row.item_id ? `rarity-${store.item(row.item_id)?.rarity}` : ''">{{ row.item_id ? `${store.item(row.item_id)?.rarity}★` : "-" }}</span>
      </div>
    </div>
  </div>
  <footer class="update-dialog-actions">
    <div>
      <button v-if="result" type="button" class="manual-link" data-agent-id="manual-import-again" @click="again">
        <ArrowLeft :size="16" />
        <span>{{ app.t("manual.import.again") }}</span>
      </button>
    </div>
    <div>
      <template v-if="!result">
        <small class="manual-formats">{{ FORMATS }}</small>
        <button type="button" data-agent-id="manual-import-file" @click="pickFile">
          <FileUp :size="16" />
          <span>{{ app.t("manual.import.file") }}</span>
        </button>
        <button type="button" class="primary" :disabled="!typed.trim()" data-agent-id="manual-import-next" @click="paste">{{ app.t("manual.import.next") }}</button>
      </template>
      <template v-else>
        <button type="button" @click="closeManualDialog">{{ app.t("common.cancel") }}</button>
        <button type="button" class="primary" :disabled="!result.counts.new || joining" data-agent-id="manual-import-join" @click="join">
          {{ app.t("manual.import.join", { n: result.counts.new }) }}
        </button>
      </template>
    </div>
  </footer>
</template>
