import type {
  DisplayRecord,
  ManualRecord,
  PityState,
  PityView,
  PoolKind,
  RecordRow,
  RollBucket,
  UserCatalog,
  UserChange,
  UserData,
  UserPreview,
  UserProblem,
} from "../types";
import { mockBanner, mockDerived } from "../mock-data/common";
import { pityLabel } from "../../app/viewHelpers";
import { inPeriod } from "../../components/manual/manualText";

type Catalog = Omit<UserCatalog, "user">;
type Occurrence = Catalog["occurrences"][number];
export type World = { catalog: Catalog; games: DisplayRecord[]; labels: Record<PoolKind, string> };

export type Entry = {
  id: string;
  manual: boolean;
  key: string;
  seq: number;
  base: DisplayRecord;
  time: string | null;
  occ: string | null;
  hidden: boolean;
  gift: "gift" | "sleep" | null;
  full: boolean;
  pulls: number | null;
  hit: number | null;
  no?: number;
  pity?: number;
  state?: PityState;
  known?: number;
  dist?: number;
  part?: boolean;
  unknown?: boolean;
};

export type Derived = {
  rows: { key: string; row: RecordRow; entry?: Entry }[];
  hits: Entry[];
  total: number;
  now: number;
  known: number;
  four: number | null;
  auto(five?: number | null): number | null;
  hard: number;
  hasGame: boolean;
};

export const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
const pool = (w: World, kind: PoolKind) => w.catalog.pools.find((item) => item.pool_kind === kind)!;
export const itemOf = (w: World, id: string) => w.catalog.items.find((item) => item.item_id === id);
const occOf = (w: World, id: string | null) => (id ? w.catalog.occurrences.find((occ) => occ.occurrence_id === id) : undefined);

function hitOf(kind: PoolKind, rarity: number | null | undefined, itemKind: string) {
  if (rarity === 3) return 3;
  if (rarity !== 4 && rarity !== 5) return null;
  return itemKind === (kind === "fork_lottery" ? "fork" : "character") ? rarity : null;
}

const pityView = (entry: Entry): PityView => ({ value: entry.dist ?? entry.pity ?? 0, state: entry.state ?? "exact" });

function secondBefore(time: string) {
  return new Date(Date.parse(`${time.replace(" ", "T")}Z`) - 1000).toISOString().slice(0, 19).replace("T", " ");
}

function occurrenceOnDay(w: World, kind: PoolKind, time: string) {
  if (kind === "monopoly_standard") return undefined;
  const found = w.catalog.occurrences.filter((occ) => occ.pool_kind === kind && inPeriod(occ.active_from, occ.active_until, time.slice(0, 10)));
  return found.length === 1 ? found[0] : undefined;
}

export const ROLL_SLEEP = 4_294_967_295;
const giftOf = (points: number | null) => (points === 0 ? "gift" : points === ROLL_SLEEP ? "sleep" : null);

function manualBase(m: ManualRecord, w: World): DisplayRecord {
  const item = itemOf(w, m.item_id);
  const occ = occOf(w, m.occurrence_id) ?? (m.time ? occurrenceOnDay(w, m.pool_kind, m.time) : undefined);
  const fork = m.pool_kind === "fork_lottery";
  const sourceId = occ?.occurrence_id.split("@")[0] ?? (fork ? "ForkLottery_" : m.pool_kind);
  const bannerType = fork ? "fork" : m.pool_kind === "monopoly_standard" ? "standard" : "limited";
  return {
    record_id: m.id,
    source_order: 0,
    record_type: fork ? "fork" : "monopoly",
    time: m.time,
    pool_kind: m.pool_kind,
    pool_id: sourceId,
    pool_label: w.labels[m.pool_kind],
    banner_source: mockBanner(sourceId, m.pool_kind, bannerType, occ ? sourceId : fork ? null : w.labels[m.pool_kind]),
    banner_occurrence: {
      occurrence_id: occ?.occurrence_id ?? null,
      source_id: sourceId,
      resolution_source: occ ? "catalog" : "unresolved",
      active_from: occ?.active_from ?? null,
      active_until: occ?.active_until ?? null,
    },
    item_id: m.item_id,
    item_name: item?.name ?? m.item_id,
    item_asset_refs: item?.asset_refs ?? {},
    item_kind: item?.item_kind ?? "unknown",
    rarity: item?.rarity ?? null,
    count: m.count,
    roll_points: m.roll_points,
    roll_label: m.roll_points == null || giftOf(m.roll_points) ? null : String(m.roll_points),
    roll_bucket: giftOf(m.roll_points) ?? (m.roll_points != null && m.roll_points >= 1 && m.roll_points <= 6 ? (String(m.roll_points) as RollBucket) : "not_applicable"),
    fork_result_mark: null,
    secondary_item_asset_refs: {},
    origin: "manual",
    original: null,
    pulls_set_by_user: m.pulls != null,
    detail: m.detail,
    derived: mockDerived(m.id, {
      sourceId,
      occurrenceId: occ?.occurrence_id ?? sourceId,
      poolKind: m.pool_kind,
      pullNoInPoolKind: null,
      pullNoInSource: null,
      pity5Before: 0,
      pity5After: 0,
      tenPullProgressAfter: null,
      hitRarity: null,
      rateUpResult: "unknown",
      guarantee5Before: false,
      guarantee5After: false,
      ruleId: m.pool_kind,
    }),
  };
}

function gameBase(record: DisplayRecord, data: UserData, w: World): DisplayRecord {
  const edit = data.edits[record.record_id];
  const pulls = data.five_pulls[record.record_id];
  const item = edit?.item_id ? itemOf(w, edit.item_id) : undefined;
  return {
    ...record,
    ...(item
      ? { item_id: item.item_id, item_name: item.name, item_asset_refs: item.asset_refs, item_kind: item.item_kind, rarity: item.rarity }
      : {}),
    time: edit?.time ?? record.time ?? null,
    origin: data.hidden.includes(record.record_id) ? "hidden" : edit || pulls != null ? "edited" : "game",
    original: edit ? { item_id: record.item_id, item_name: record.item_name, time: record.time ?? null } : null,
    pulls_set_by_user: pulls != null,
  };
}

function manualKey(m: ManualRecord, five: boolean, w: World, cut: string | null) {
  if (m.time) {
    const [day, clock] = m.time.split(" ");
    const last = !m.detail && five ? "~" : "";
    return clock ? `${day} ${`${clock}:00`.slice(0, 8)}${last}` : last ? day + last : `${day} 00:00:00`;
  }
  const occ = occOf(w, m.occurrence_id);
  if (!occ?.active_from) return "";
  const now = `${w.catalog.today} 23:59:59`;
  const until = occ.active_until ?? now;
  if (cut && occ.active_from < cut && until > cut) return secondBefore(cut);
  return until < now ? until : now;
}

function entries(kind: PoolKind, data: UserData, w: World, cut: string | null): Entry[] {
  const manual = data.manual
    .map((m, seq) => ({ m, seq }))
    .filter(({ m }) => m.pool_kind === kind)
    .map(({ m, seq }): Entry => {
      const base = manualBase(m, w);
      const hit = hitOf(kind, base.rarity, base.item_kind);
      return {
        id: m.id, manual: true, key: manualKey(m, hit === 5, w, cut), seq, base, time: m.time, occ: m.occurrence_id,
        hidden: false, gift: giftOf(m.roll_points), full: m.detail, pulls: m.pulls, hit,
      };
    })
    .sort((a, b) => compare(a.key, b.key) || (a.time ? a.seq - b.seq : b.seq - a.seq));
  const game = w.games
    .filter((record) => record.pool_kind === kind)
    .map((record, seq): Entry => {
      const base = gameBase(record, data, w);
      const gift = record.roll_bucket === "gift" || record.roll_bucket === "sleep" ? record.roll_bucket : null;
      return {
        id: record.record_id, manual: false, key: base.time ?? "", seq, base, time: base.time ?? null,
        occ: base.banner_occurrence.occurrence_id ?? null, hidden: base.origin === "hidden", gift, full: true,
        pulls: data.five_pulls[record.record_id] ?? null, hit: hitOf(kind, base.rarity, base.item_kind),
      };
    });
  return [...manual, ...game].sort((a, b) => compare(a.key, b.key));
}

function display(entry: Entry): DisplayRecord {
  const counts = !entry.gift && !entry.hidden;
  const pity = counts ? (entry.dist ?? entry.pity ?? 0) : 0;
  return {
    ...entry.base,
    derived: {
      ...entry.base.derived,
      counts_as_pull: counts,
      global_pull_no: counts ? (entry.no ?? null) : null,
      pull_no_in_pool_kind: counts ? (entry.no ?? null) : null,
      pity_5_before: Math.max(0, pity - 1),
      pity_5_after: pity,
      pity_5_state: entry.state ?? "exact",
      hit_rarity: entry.hit,
    },
  };
}

export function derivePool(kind: PoolKind, data: UserData, w: World): Derived {
  const info = pool(w, kind);
  const cut = info.game_from;
  const mono = kind !== "fork_lottery";
  const rows: Derived["rows"] = [];
  const hits: Entry[] = [];
  let n = 0;
  let count = 0;
  let sinceFour = 0;
  let sinceGift: number | null = null;
  let whole = true;
  let edge = false;
  let seen = false;
  let buffer: Entry[] = [];
  let last: Entry | null = null;

  const close = (distance: number, hit?: Entry) => {
    const gap = distance - count;
    const state: PityState = hit ? (hit.part ? "at_least" : hit.unknown ? "unknown" : "exact") : edge ? "at_least" : "exact";
    if (gap && hit) {
      rows.push({
        key: buffer[0]?.key ?? hit.key,
        row: {
          kind: "no_detail", id: `gap:${hit.id}`, pool_kind: kind, pulls: gap, pull_no_from: n + 1, pull_no_to: n + gap,
          banner_occurrence: hit.base.banner_occurrence, banner_source: hit.base.banner_source, time: hit.time,
        },
      });
    }
    if (gap && sinceGift != null && !buffer.some((entry) => entry.gift === "gift")) sinceGift += gap;
    let index = n + (hit || edge ? gap : 0);
    for (const entry of buffer) {
      if (!entry.gift && !entry.hidden) {
        index += 1;
        Object.assign(entry, { no: index, pity: index - n, state });
      }
    }
    if (hit) {
      Object.assign(hit, { known: count, dist: distance });
      hits.push(hit);
    }
    for (const entry of buffer) rows.push({ key: entry.key, row: { kind: "record", record: display(entry) }, entry });
    n += distance;
    buffer = [];
    count = 0;
    whole = true;
    edge = false;
  };

  for (const entry of entries(kind, data, w, cut)) {
    buffer.push(entry);
    if (entry.hidden) continue;
    if (entry.gift) {
      if (entry.gift === "gift") sinceGift = 0;
      continue;
    }
    if (!entry.manual && !seen) {
      seen = true;
      edge = !(whole && last?.full);
    }
    count += 1;
    if (sinceGift != null) sinceGift += 1;
    whole &&= entry.full;
    last = entry;
    if (!entry.full) sinceFour = 0;
    else sinceFour = entry.hit != null && entry.hit >= 4 ? 0 : sinceFour + 1;
    if (entry.hit !== 5) continue;
    if (entry.manual) entry.unknown = entry.pulls == null && !whole;
    else entry.part = edge && entry.pulls == null;
    close(Math.max(entry.pulls ?? 0, count), entry);
  }

  const known = count;
  const open = edge;
  const giftBase = sinceGift;
  const counted = n + count;
  const tail = last as Entry | null;
  const four = sinceFour;
  const sure = !open && !hits.some((hit) => hit.part || hit.unknown);
  const auto = (five?: number | null) => {
    const more = Math.max(five ?? 0, known) - known;
    if (mono) return giftBase != null ? (giftBase + (open ? 0 : more)) % 10 : sure ? (counted + more) % 10 : null;
    return !more && tail?.full ? Math.min(four, 9) : null;
  };
  const set = data.current_pity[kind];
  const now = Math.max(set?.five ?? 0, count);
  close(now);
  const currentFour = set?.four ?? auto(set?.five);
  rows.push({
    key: "9999",
    row: { kind: "current_pity", id: `current:${kind}`, pool_kind: kind, five: now, hard_pity: info.hard_pity, four: currentFour },
  });
  return { rows, hits, total: n, now, known, four: currentFour, auto, hard: info.hard_pity, hasGame: Boolean(cut) };
}

function changePool(change: UserChange, data: UserData, w: World): PoolKind {
  switch (change.kind) {
    case "put_manual":
      return change.record.pool_kind;
    case "delete_manual":
      return data.manual.find((m) => m.id === change.id)?.pool_kind ?? "monopoly_limited";
    case "edit_game":
    case "set_hidden":
      return w.games.find((record) => record.record_id === change.record_id)?.pool_kind ?? "monopoly_limited";
    case "set_current_pity":
      return change.pool_kind;
    case "batch":
      return change.changes.length ? changePool(change.changes[0], data, w) : "monopoly_limited";
  }
}

function recordProblems(
  w: World,
  kind: PoolKind,
  record: { item_id: string; occurrence_id: string | null; time: string | null; pulls: number | null; roll_points: number | null },
  game: { low: number } | null,
): UserProblem[] {
  const item = itemOf(w, record.item_id);
  if (!item) return [{ field: "item", code: "required" }];
  const five = hitOf(kind, item.rarity, item.item_kind) === 5;
  const hard = pool(w, kind).hard_pity;
  const low = game?.low ?? 1;
  const problems: UserProblem[] = [];
  if (five && record.pulls != null && (record.pulls < low || record.pulls > hard)) problems.push({ field: "pulls", code: "range", min: low, max: hard });
  if (kind !== "fork_lottery" && record.roll_points != null && !giftOf(record.roll_points) && (record.roll_points < 1 || record.roll_points > 6)) {
    problems.push({ field: "roll_points", code: "range", min: 1, max: 6 });
  }
  const time = record.time;
  if (!time) {
    if (!five || game) problems.push({ field: "time", code: "required" });
    return problems;
  }
  if (!/^\d{4}-\d\d-\d\d( \d\d:\d\d:\d\d)?$/.test(time)) return [...problems, { field: "time", code: "format" }];
  const day = time.slice(0, 10);
  const occ = occOf(w, record.occurrence_id);
  if (day < w.catalog.opened || day > w.catalog.today) {
    problems.push({ field: "time", code: "range", min: w.catalog.opened, max: w.catalog.today });
  } else if (occ && !inPeriod(occ.active_from, occ.active_until, day)) {
    const periods = w.catalog.occurrences.filter((o: Occurrence) => o.pool_kind === kind && o.rate_up_5.includes(record.item_id));
    problems.push({ field: "time", code: "occurrence", occurrences: periods.map((o) => o.occurrence_id) });
  } else if (game && time.length < 19) {
    problems.push({ field: "time", code: "needs_time" });
  }
  return problems;
}

export function validateChange(change: UserChange, data: UserData, w: World): UserProblem[] {
  switch (change.kind) {
    case "batch":
      return change.changes.flatMap((item) => validateChange(item, data, w));
    case "set_current_pity": {
      if (!change.value) return [];
      const base = derivePool(change.pool_kind, { ...data, current_pity: {} }, w);
      const problems: UserProblem[] = [];
      const { five, four } = change.value;
      if (five > 0 && (five < base.known || five >= base.hard)) problems.push({ field: "five", code: "range", min: base.known, max: base.hard - 1 });
      if (four != null && (four < 0 || four > 9)) problems.push({ field: "four", code: "range", min: 0, max: 9 });
      return problems;
    }
    case "put_manual":
      return recordProblems(w, change.record.pool_kind, change.record, null);
    case "edit_game": {
      const game = w.games.find((record) => record.record_id === change.record_id);
      if (!game) return [{ field: "item", code: "required" }];
      const hit = derivePool(game.pool_kind, data, w).hits.find((entry) => entry.id === change.record_id);
      return recordProblems(
        w,
        game.pool_kind,
        { item_id: change.item_id ?? game.item_id, occurrence_id: null, time: change.time ?? game.time ?? null, pulls: change.five_pulls, roll_points: null },
        { low: Math.max(1, hit?.known ?? 1) },
      );
    }
    default:
      return [];
  }
}

export function applyChange(data: UserData, change: UserChange, w: World, nextId: () => string): { undo: UserChange; focus: string | null } {
  switch (change.kind) {
    case "put_manual": {
      const id = change.record.id ?? nextId();
      const index = data.manual.findIndex((m) => m.id === id);
      const old = index >= 0 ? data.manual[index] : null;
      const record: ManualRecord = { ...change.record, id };
      if (old) data.manual[index] = record;
      else data.manual.push(record);
      const undo: UserChange[] = [old ? { kind: "put_manual", record: old } : { kind: "delete_manual", id }];
      const pity = data.current_pity[record.pool_kind];
      if (!old && pity && derivePool(record.pool_kind, data, w).hits.at(-1)?.id === id) {
        delete data.current_pity[record.pool_kind];
        undo.push({ kind: "set_current_pity", pool_kind: record.pool_kind, value: pity });
      }
      return { undo: undo.length > 1 ? { kind: "batch", changes: undo.reverse() } : undo[0], focus: id };
    }
    case "delete_manual": {
      const index = data.manual.findIndex((m) => m.id === change.id);
      if (index < 0) return { undo: { kind: "batch", changes: [] }, focus: null };
      const [old] = data.manual.splice(index, 1);
      return { undo: { kind: "put_manual", record: old }, focus: null };
    }
    case "edit_game": {
      const id = change.record_id;
      const edit = data.edits[id];
      const pulls = data.five_pulls[id];
      if (change.item_id == null && change.time == null) delete data.edits[id];
      else data.edits[id] = { item_id: change.item_id, time: change.time };
      if (change.five_pulls == null) delete data.five_pulls[id];
      else data.five_pulls[id] = change.five_pulls;
      return { undo: { kind: "edit_game", record_id: id, item_id: edit?.item_id ?? null, time: edit?.time ?? null, five_pulls: pulls ?? null }, focus: id };
    }
    case "set_hidden": {
      const was = data.hidden.includes(change.record_id);
      data.hidden = data.hidden.filter((id) => id !== change.record_id);
      if (change.hidden) data.hidden.push(change.record_id);
      return { undo: { kind: "set_hidden", record_id: change.record_id, hidden: was }, focus: null };
    }
    case "set_current_pity": {
      const kind = change.pool_kind;
      const old = data.current_pity[kind] ?? null;
      let value = change.value;
      if (value) {
        const base = derivePool(kind, { ...data, current_pity: {} }, w);
        const five = Math.max(value.five, base.known);
        value = five === base.known && (value.four ?? base.auto(five)) === base.auto(five) ? null : { five, four: value.four };
      }
      if (value) data.current_pity[kind] = value;
      else delete data.current_pity[kind];
      return { undo: { kind: "set_current_pity", pool_kind: kind, value: old }, focus: value ? `current:${kind}` : null };
    }
    case "batch": {
      const results = change.changes.map((item) => applyChange(data, item, w, nextId));
      return { undo: { kind: "batch", changes: results.map((r) => r.undo).reverse() }, focus: results.map((r) => r.focus).filter(Boolean).at(-1) ?? null };
    }
  }
}

function poolsOf(change: UserChange, data: UserData, w: World): PoolKind[] {
  return change.kind === "batch" ? [...new Set(change.changes.flatMap((item) => poolsOf(item, data, w)))] : [changePool(change, data, w)];
}

function sameAs(focus: Entry | undefined, w: World) {
  const occ = occOf(w, focus?.occ ?? null);
  const time = focus?.time ?? "";
  const day = time.slice(0, 10);
  return (entry: Entry) => {
    if (!focus || focus.gift || entry.id === focus.id || entry.base.item_id !== focus.base.item_id) return false;
    const at = entry.time ?? "";
    if (day) return at.startsWith(day) && (time.length < 11 || at.length < 11 || at.slice(11, 16) === time.slice(11, 16));
    return Boolean(occ) && (entry.occ === focus.occ || (Boolean(at) && inPeriod(occ!.active_from, occ!.active_until, at.slice(0, 10))));
  };
}

export function previewChange(change: UserChange, data: UserData, w: World, lastId: string | null = null): UserPreview {
  const kind = changePool(change, data, w);
  const problems = validateChange(change, data, w);
  const after = structuredClone(data);
  let next = 0;
  const { focus } = problems.some((problem) => problem.field === "item")
    ? { focus: null }
    : applyChange(after, change, w, () => `preview${next++ || ""}`);
  const before = derivePool(kind, data, w);
  const now = derivePool(kind, after, w);
  const pity = change.kind === "set_current_pity";
  const was = new Map(before.hits.map((hit) => [hit.id, pityView(hit)]));
  const focusEntry = now.rows.find((row) => row.entry?.id === focus)?.entry;
  const same = sameAs(focusEntry, w);
  const timeline: UserPreview["timeline"] = [];
  for (const { row, entry } of [...now.rows].reverse()) {
    if (!entry) {
      timeline.push({ row, role: pity && row.kind === "current_pity" ? "focus" : "other", before: null });
      continue;
    }
    if (entry.hidden) continue;
    const role = entry.id === focus ? "focus" : entry.id === lastId ? "last" : entry.dist != null ? "five" : same(entry) ? "same" : null;
    if (!role) continue;
    const old = was.get(entry.id);
    const changed = old && entry.dist != null && pityLabel(old) !== pityLabel(pityView(entry));
    timeline.push({ row, role, before: changed ? old : null });
  }
  const effects = now.hits
    .filter((hit) => hit.id !== focus && was.has(hit.id) && pityLabel(was.get(hit.id)!) !== pityLabel(pityView(hit)))
    .map((hit) => ({
      record_id: hit.id,
      item_id: hit.base.item_id,
      item_name: hit.base.item_name,
      before: was.get(hit.id)!,
      after: pityView(hit),
      from_game: !hit.manual,
    }));
  const pools = poolsOf(change, data, w);
  const total = (source: UserData) => pools.reduce((sum, item) => sum + (item === kind ? (source === data ? before : now).total : derivePool(item, source, w).total), 0);
  return {
    problems,
    ready: problems.length === 0,
    pool_kind: kind,
    timeline,
    effects,
    current_pity: { before: before.now, after: now.now },
    total_pulls: { before: total(data), after: total(after) },
    warn: effects.some((effect) => effect.from_game && effect.before.state !== "at_least") || (!pity && before.now !== now.now && now.hasGame),
  };
}
