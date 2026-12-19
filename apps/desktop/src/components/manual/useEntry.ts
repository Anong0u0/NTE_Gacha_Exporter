import { computed, nextTick, reactive, ref, watch } from "vue";
import { api, type DisplayRecord, type PityView, type PoolKind, type UserChange, type UserPreview } from "../../api";
import type { AppState } from "../../app/useApp";
import { closeManualDialog, openManualDialog, type ManualDialogTarget } from "../../app/manualDialog";
import { focusRecord as showRecord } from "../../app/recordFocus";
import { showToast } from "../../app/toast";
import { pityView } from "../../app/viewHelpers";
import { apiTime, inPeriod, normalizeName, parseTime, shortName, withYear } from "./manualText";
import type { CatalogOccurrence, ManualStore } from "./manualStore";

type EntryMode = "add" | "manual" | "game" | "pity";

export type EntryForm = {
  mode: EntryMode;
  row: boolean;
  pool: PoolKind;
  editId: string | null;
  item: string | null;
  occ: string | null;
  when: string;
  carried: string;
  pulls: string;
  points: string;
  five: string;
  four: string;
  q: string;
  year: string;
  bad: boolean;
  count: number | null;
  detail: boolean;
  origin: { item: string; time: string | null; name: string; edited: boolean; pullsSet: boolean; pullsShown: string } | null;
  last: { id: string; added: boolean } | null;
};

export type Card = { item: string; occ: CatalogOccurrence | null; tag: boolean };
export type Section = { key: "5" | "4" | "3" | "0"; title: string; cards: Card[] };
type Hit = { id: string; item: string; occ: string | null; view: PityView; game: boolean };

const blank = (pool: PoolKind): EntryForm => ({
  mode: "add", row: false, pool, editId: null, item: null, occ: null, when: "", carried: "", pulls: "", points: "", five: "", four: "",
  q: "", year: "", bad: false, count: null, detail: false, origin: null, last: null,
});

function focusField(id: string, select = false) {
  void nextTick(() => {
    const field = document.getElementById(id) as HTMLInputElement | null;
    field?.focus({ preventScroll: true });
    if (select) field?.select();
  });
}

export function useEntry(app: AppState, store: ManualStore) {
  const form = reactive<EntryForm>(blank("monopoly_limited"));
  const preview = ref<UserPreview | null>(null);
  const shown = ref<UserPreview | null>(null);
  const previewKey = ref("");
  const tick = ref(0);
  const saving = ref(false);
  let sequence = 0;

  const parsed = computed(() => {
    const occ = store.occurrence(form.occ);
    return form.when.trim() ? parseTime(withYear(form.when, store.catalog.value!.today, occ?.active_from, occ?.active_until)) : null;
  });
  const half = computed(() => Boolean(form.when.trim()) && !parsed.value);
  const five = computed(() => store.isFive(form.pool, form.item));

  function change(): UserChange {
    if (form.mode === "pity") {
      const value = { five: form.five === "" ? null : +form.five, four: form.four === "" ? null : +form.four };
      return { kind: "set_current_pity", pool_kind: form.pool, value: value.five == null && value.four == null ? null : { five: value.five ?? 0, four: value.four } };
    }
    const time = parsed.value ? apiTime(parsed.value) : null;
    const pulls = five.value && form.pulls ? +form.pulls : null;
    const occ = store.occurrence(form.occ);
    const kept = occ && parsed.value && inPeriod(occ.active_from, occ.active_until, parsed.value.slice(0, 10)) ? form.occ : null;
    if (form.mode === "game" && form.origin) {
      const origin = form.origin;
      return {
        kind: "edit_game", record_id: form.editId!, item_id: form.item === origin.item ? null : form.item, time: time === origin.time ? null : time,
        five_pulls: pulls != null && (origin.pullsSet || form.pulls !== origin.pullsShown) ? pulls : null,
      };
    }
    return {
      kind: "put_manual",
      record: {
        id: form.mode === "manual" ? form.editId : null, pool_kind: form.pool, occurrence_id: five.value ? form.occ : kept, item_id: form.item ?? "",
        time, pulls, roll_points: form.points ? +form.points : null, count: form.count, detail: form.detail,
      },
    };
  }

  const request = computed(() => (half.value ? null : change()));
  const requestKey = computed(() => (request.value ? `${JSON.stringify(request.value)}#${form.last?.id ?? ""}#${tick.value}` : ""));

  async function fetchPreview(next: UserChange) {
    return api.userPreview(app.activeProfileName, next, app.locale, form.last?.id ?? null);
  }

  watch(requestKey, async (key) => {
    if (!key || !request.value || !store.catalog.value) return;
    const sent = (sequence += 1);
    try {
      const result = await fetchPreview(request.value);
      if (sent !== sequence) return;
      preview.value = result;
      previewKey.value = key;
      if (!result.problems.some((problem) => problem.code !== "required")) shown.value = result;
    } catch (error) {
      showToast(app.formatError(error));
    }
  });

  const current = computed(() => (shown.value?.pool_kind === form.pool ? shown.value : null));
  const ready = computed(() =>
    Boolean(preview.value?.ready) && previewKey.value === requestKey.value && !half.value && !saving.value && (form.mode === "pity" || Boolean(form.item)));
  const dim = computed(() => half.value || Boolean(preview.value?.problems.some((problem) => problem.code !== "required")));
  const problem = computed(() => {
    if (form.bad && half.value) return { field: "time", text: app.t("manual.problem.format") };
    const found = preview.value?.problems.find((item) => item.code !== "required");
    return found ? { field: found.field, text: store.problemText(found) } : null;
  });
  const timeRequired = computed(() => Boolean(preview.value?.problems.some((item) => item.field === "time" && item.code === "required")));
  const focusRecord = computed(() => {
    const row = current.value?.timeline.find((entry) => entry.role === "focus" && entry.row.kind === "record")?.row;
    return row?.kind === "record" ? row.record : null;
  });
  const pityRow = computed(() => {
    const row = current.value?.timeline.find((entry) => entry.row.kind === "current_pity")?.row;
    return row?.kind === "current_pity" ? row : null;
  });

  const hits = computed<Hit[]>(() =>
    (current.value?.timeline ?? []).flatMap((entry) => {
      if (entry.row.kind !== "record") return [];
      const record = entry.row.record;
      if (record.derived.hit_rarity !== 5 || !record.derived.counts_as_pull || record.record_id.startsWith("preview")) return [];
      const view = entry.before ?? pityView(record);
      return [{ id: record.record_id, item: record.item_id, occ: record.banner_occurrence.occurrence_id ?? null, view, game: record.origin !== "manual" }];
    }));
  const parts = computed(() => hits.value.filter((hit) => hit.game && hit.view.state === "at_least"));
  const badges = computed(() => {
    const map = new Map<string, PityView>();
    for (const hit of hits.value) if (!map.has(`${hit.item}|${hit.occ}`)) map.set(`${hit.item}|${hit.occ}`, hit.view);
    return map;
  });

  const sections = computed<Section[]>(() => {
    const catalog = store.catalog.value;
    const info = store.pool(form.pool);
    if (!catalog || !info) return [];
    const card = (item: string, occ: CatalogOccurrence | null = null, tag = false): Card => ({ item, occ, tag });
    const fives = catalog.occurrences
      .filter((occ) => occ.pool_kind === form.pool && occ.active_from && occ.active_from.slice(0, 10) <= catalog.today)
      .sort((a, b) => (a.active_from! < b.active_from! ? 1 : -1))
      .flatMap((occ) => occ.rate_up_5.map((item) => card(item, occ)));
    const partOccs = new Set(parts.value.map((hit) => hit.occ));
    const missing = (c: Card) => Boolean(info.game_from && c.occ && (c.occ.active_from! < info.game_from || partOccs.has(c.occ.occurrence_id)));
    const out: Section[] = [];
    if (form.pool === "monopoly_standard") out.push({ key: "5", title: "5★", cards: info.standard_five.map((item) => card(item)) });
    else if (info.game_from) {
      out.push({ key: "5", title: app.t("manual.section.fiveMissing"), cards: fives.filter(missing) });
      out.push({ key: "5", title: app.t("manual.section.fiveFound"), cards: fives.filter((c) => !missing(c)) });
    } else out.push({ key: "5", title: "5★", cards: fives });
    if (form.pool !== "monopoly_standard" && info.standard_five.length) {
      out.push({ key: "5", title: app.t("manual.section.fiveStandard"), cards: info.standard_five.map((item) => card(item)) });
    }
    const kinds = form.pool === "fork_lottery" ? ["fork"] : ["character", "fork"];
    const byRarity = (rarity: number) => catalog.items.filter((item) => item.rarity === rarity && kinds.includes(item.item_kind)).map((item) => card(item.item_id));
    out.push({ key: "4", title: "4★", cards: byRarity(4) }, { key: "3", title: "3★", cards: byRarity(3) });
    if (form.pool !== "fork_lottery") {
      const others = catalog.items.filter((item) => !["character", "fork", "unknown"].includes(item.item_kind));
      out.push({ key: "0", title: app.t("manual.other"), cards: others.map((item) => card(item.item_id, null, true)) });
    }
    return out;
  });

  const years = computed(() =>
    [...new Set(sections.value.flatMap((section) => section.cards).flatMap((c) => (c.occ ? [c.occ.active_from!.slice(0, 4)] : [])))].sort().reverse());
  const year = computed(() => {
    if (years.value.length < 2 || form.q.trim()) return "";
    if (years.value.includes(form.year)) return form.year;
    const start = store.pool(form.pool)?.game_from?.slice(0, 4);
    return start && years.value.includes(start) ? start : years.value[0];
  });
  const visible = computed(() => {
    const query = form.q.trim() ? normalizeName(form.q) : "";
    return sections.value
      .map((section) => ({
        ...section,
        cards: query
          ? section.cards.filter((c) => store.item(c.item)?.search.some((name) => name.includes(query)))
          : section.cards.filter((c) => !year.value || !c.occ || c.occ.active_from!.startsWith(year.value)),
      }))
      .filter((section) => section.cards.length);
  });

  function selected(c: Card) {
    return c.item === form.item && (c.occ ? c.occ.occurrence_id === form.occ : !five.value || !form.occ);
  }

  function showSelected(block: ScrollLogicalPosition = "nearest") {
    void nextTick(() => document.querySelector(".manual-dialog .item-grid [aria-pressed='true']")?.scrollIntoView({ block }));
  }

  function swap() {
    const day = parsed.value?.slice(0, 10);
    const occ = store.occurrence(form.occ);
    if (!day || !occ || inPeriod(occ.active_from, occ.active_until, day)) return;
    const other = store.catalog.value?.occurrences.find((o) =>
      o.pool_kind === form.pool && o.rate_up_5.includes(form.item ?? "") && inPeriod(o.active_from, o.active_until, day));
    if (!other) return;
    form.occ = other.occurrence_id;
    form.year = other.active_from!.slice(0, 4);
    showSelected();
  }
  watch(parsed, swap);

  function firstField() {
    if (form.mode === "pity") return focusField("manual-five", true);
    focusField(five.value ? "manual-pulls" : "manual-when", five.value);
  }

  function reset(keepTime: boolean) {
    const carried = keepTime ? form.when : "";
    Object.assign(form, { ...blank(form.pool), when: carried, carried, year: form.year, last: form.last });
  }

  function pick(c: Card) {
    const occ = c.occ?.occurrence_id ?? null;
    const part = !form.row && occ ? parts.value.find((hit) => hit.item === c.item && hit.occ === occ) : undefined;
    if (part) return startGame(part.id, false);
    if (!form.row && form.mode !== "add") reset(false);
    Object.assign(form, { item: c.item, occ });
    if (!five.value) form.pulls = "";
    if (c.occ && form.when === form.carried && !inPeriod(c.occ.active_from, c.occ.active_until, form.when.slice(0, 10))) form.when = "";
    swap();
    firstField();
  }

  function setPool(kind: PoolKind) {
    if (kind === form.pool) return;
    if (!form.row && form.mode !== "add") reset(false);
    Object.assign(form, { pool: kind, item: null, occ: null, pulls: "", q: "", year: "", last: null });
  }

  async function startGame(id: string, row: boolean) {
    const user = store.catalog.value!.user;
    const edit = user.edits[id];
    const pulls = user.five_pulls[id] ?? null;
    const result = await fetchPreview({ kind: "edit_game", record_id: id, item_id: edit?.item_id ?? null, time: edit?.time ?? null, five_pulls: pulls });
    const row0 = result.timeline.find((entry) => entry.role === "focus" && entry.row.kind === "record")?.row;
    if (row0?.kind !== "record") return;
    const record: DisplayRecord = row0.record;
    const isFive = store.isFive(result.pool_kind, record.item_id);
    const occ = store.occurrence(record.banner_occurrence.occurrence_id);
    const shownPulls = pulls != null ? String(pulls) : isFive && record.derived.pity_5_state === "exact" ? String(record.derived.pity_5_after) : "";
    Object.assign(form, blank(result.pool_kind), {
      mode: "game", row, editId: id, last: row ? null : form.last, item: record.item_id, occ: isFive && occ?.rate_up_5.includes(record.item_id) ? occ.occurrence_id : null,
      when: record.time ?? "", points: record.roll_points == null ? "" : String(record.roll_points), pulls: shownPulls,
      year: occ?.active_from?.slice(0, 4) ?? "",
      origin: {
        item: record.original?.item_id ?? record.item_id, time: record.original ? record.original.time : (record.time ?? null),
        name: record.original?.item_name ?? record.item_name, edited: record.origin === "edited", pullsSet: pulls != null, pullsShown: shownPulls,
      },
    });
    showSelected("center");
    firstField();
  }

  function startPity(kind: PoolKind, row: boolean) {
    const set = store.catalog.value!.user.current_pity[kind];
    Object.assign(form, blank(kind), {
      mode: "pity", row, last: row ? null : form.last,
      five: set ? String(set.five) : "", four: set?.four == null ? "" : String(set.four),
    });
    firstField();
  }

  const fallbackPool = (): PoolKind => (app.recordPoolKind === "all" ? "monopoly_limited" : app.recordPoolKind);

  function clear() {
    preview.value = shown.value = null;
    Object.assign(form, blank(fallbackPool()));
  }

  async function start(target: ManualDialogTarget, draft: EntryForm | null, pool?: PoolKind) {
    preview.value = shown.value = null;
    await open(target, draft, pool);
    tick.value += 1;
  }

  async function open(target: ManualDialogTarget, draft: EntryForm | null, pool?: PoolKind) {
    if (draft) {
      Object.assign(form, draft, { last: null });
      showSelected("center");
      return firstField();
    }
    if (target.mode === "pity") return startPity(target.poolKind, true);
    if (target.mode === "edit") {
      const manual = store.catalog.value!.user.manual.find((record) => record.id === target.recordId);
      if (!manual) return startGame(target.recordId, true);
      const occ = store.occurrence(manual.occurrence_id);
      Object.assign(form, blank(manual.pool_kind), {
        mode: "manual", row: true, editId: manual.id, item: manual.item_id, occ: manual.occurrence_id, when: manual.time ?? "",
        pulls: manual.pulls == null ? "" : String(manual.pulls), points: manual.roll_points == null ? "" : String(manual.roll_points),
        count: manual.count, detail: manual.detail, year: occ?.active_from?.slice(0, 4) ?? "",
      });
      showSelected("center");
      return firstField();
    }
    Object.assign(form, blank(pool ?? fallbackPool()));
    focusField("manual-search");
  }

  const itemName = (id: string | null) => shortName(store.item(id)?.name ?? id ?? "");

  async function save() {
    if (!ready.value || !request.value) return;
    const sent = request.value;
    const name = form.mode === "pity" ? app.t("manual.currentPity") : itemName(form.item);
    const added = form.mode === "add";
    const done = added
      ? form.pulls && five.value ? app.t("manual.toast.addedPulls", { name, n: form.pulls }) : app.t("manual.toast.added", { name })
      : app.t("manual.toast.saved", { name });
    saving.value = true;
    const result = await store.apply(sent, done, { toast: !form.row, afterUndo: refresh });
    saving.value = false;
    if (!result) return;
    if (result.focus && !(form.row && app.activeView === "dashboard")) showRecord(result.focus, form.pool);
    if (form.row) return closeManualDialog();
    await store.load();
    reset(added);
    if (sent.kind !== "set_current_pity" && result.focus) form.last = { id: result.focus, added };
    focusField("manual-search");
  }

  function refresh() {
    form.last = null;
    tick.value += 1;
    void store.load();
  }

  function close() {
    const draft = form.mode === "add" && form.item ? { ...form, last: null } : null;
    closeManualDialog();
    if (draft) showToast(app.t("manual.toast.discarded", { name: itemName(draft.item) }), [{ label: app.t("records.undo"), run: () => openManualDialog({ mode: "add" }, draft) }]);
  }

  return reactive({
    form, parsed, current, preview, ready, dim, problem, timeRequired, focusRecord, pityRow, five, half, badges, visible, years, year, saving,
    selected, pick, setPool, clear, start, startPity, save, close, swap, itemName,
  });
}

export type Entry = ReturnType<typeof useEntry>;
