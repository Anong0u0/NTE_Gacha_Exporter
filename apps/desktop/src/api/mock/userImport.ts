import type { ManualRecordInput, PoolKind, TableImportPreview, TableImportRequest, UserChange, UserData } from "../types";
import { apiTime, normalizeName, parseTime, shiftTime, shortName } from "../../components/manual/manualText";
import { derivePool, itemOf, ROLL_SLEEP, validateChange, type Entry, type World } from "./userEngine";

type Column = "time" | "pool" | "banner" | "item" | "pulls" | "roll_points" | "count" | "origin";
type Row = TableImportPreview["rows"][number] & {
  date: string | null;
  pool: PoolKind;
  occ: string | null;
  gift: "gift" | "sleep" | null;
  pulls: number | null;
  points: number | null;
  qty: number;
  over: string | null;
  fill: string | null;
};

const HEAD: Record<Column, string[]> = {
  time: ["獲得時間", "获得时间", "時間", "时间", "日期", "time", "date", "acquisition time"],
  pool: ["卡池類型", "卡池类型", "pool type", "pool_group"],
  banner: ["卡池", "卡池名稱", "卡池名称", "pool", "pool_name", "banner", "banner_name"],
  item: ["道具名稱", "道具名称", "道具", "名稱", "名称", "角色", "item name", "item_name", "item", "name"],
  pulls: ["抽數", "抽数", "花了幾抽", "pulls", "pity"],
  roll_points: ["投擲點數", "投掷点数", "點數", "点数", "roll result", "roll_points", "rolls"],
  count: ["數量", "数量", "quantity", "count"],
  origin: ["來源", "来源", "source", "ソース", "origin"],
};
const KIND: Record<string, PoolKind> = {
  限定棋盤: "monopoly_limited", 限定棋盘: "monopoly_limited", 限定池: "monopoly_limited", "limited board": "monopoly_limited",
  標準棋盤: "monopoly_standard", 标准棋盘: "monopoly_standard", 常駐池: "monopoly_standard", 常驻池: "monopoly_standard", "standard board": "monopoly_standard",
  弧盤研募: "fork_lottery", 弧盘研募: "fork_lottery", 武器池: "fork_lottery", "arc research": "fork_lottery",
};
const GIFT = ["集點贈禮", "集点赠礼", "points gift"];
const SLEEP = ["沉眠地", "slumberland"];
const HOURS = Array.from({ length: 14 }, (_, i) => [i + 1, -i - 1]).flat();

function splitLine(line: string, separator: string) {
  const out: string[] = [];
  let cell = "";
  let quoted = false;
  for (const char of line) {
    if (char === '"') quoted = !quoted;
    else if (char === separator && !quoted) {
      out.push(cell);
      cell = "";
    } else cell += char;
  }
  return [...out, cell].map((value) => value.trim());
}

function distance(a: string, b: string) {
  let previous = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i += 1) {
    const current = [i];
    for (let j = 1; j <= b.length; j += 1) current[j] = Math.min(current[j - 1] + 1, previous[j] + 1, previous[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    previous = current;
  }
  return previous[b.length];
}

function suggest(query: string, names: Map<string, string>) {
  const limit = query.length < 2 ? 0 : query.length < 5 ? 1 : 2;
  const best = new Map<string, number>();
  for (const [name, id] of names) {
    const d = distance(query, name);
    if (d <= limit && d < (best.get(id) ?? 9)) best.set(id, d);
  }
  const min = Math.min(...best.values());
  return [...best].filter(([, d]) => d === min).slice(0, 3).map(([id]) => id);
}

function columnsOf(table: string[][]) {
  const found: Partial<Record<Column, number>> = {};
  table[0].forEach((header, index) => {
    for (const [column, names] of Object.entries(HEAD) as [Column, string[]][]) {
      if (names.includes(header.toLowerCase())) found[column] ??= index;
    }
  });
  if (found.item != null) return { found, header: true };
  table[0].forEach((_, index) => {
    const sample = table.slice(0, 20).map((cells) => cells[index] ?? "");
    const most = (test: (value: string) => boolean) => sample.filter(test).length > sample.length / 2;
    const column: Column = most((value) => parseTime(value) != null) ? "time"
      : most((value) => Boolean(KIND[value.toLowerCase()])) ? "pool"
        : most((value) => /^\d{1,2}$/.test(value)) ? "pulls" : "item";
    found[column] ??= index;
  });
  return { found, header: false };
}

export function mockTableImport(request: TableImportRequest, data: UserData, w: World): TableImportPreview {
  let lines = request.text.replace(/\r/g, "").split("\n").map((line, index) => ({ line: index + 1, text: line })).filter((line) => line.text.trim());
  const isHeader = (text: string) => (text.includes("\t") ? text.split("\t") : splitLine(text, ",")).some((cell) => HEAD.item.includes(cell.trim().toLowerCase()));
  const headerAt = lines.findIndex((line) => isHeader(line.text));
  if (headerAt > 0) lines = lines.slice(headerAt);
  const separator = lines[0]?.text.includes("\t") ? "\t" : ",";
  const table = lines.map((line) => splitLine(line.text, separator));
  const { found, header } = table.length ? columnsOf(table) : { found: {}, header: false };
  const body = header ? lines.slice(1) : lines;
  const cellsOf = header ? table.slice(1) : table;
  const names = new Map(w.catalog.items.flatMap((item) => item.search.map((name) => [name, item.item_id] as [string, string])));
  const games = (kind: PoolKind) => w.games.filter((record) => record.pool_kind === kind && record.time);

  const rows: Row[] = body.map((line, index) => {
    const cells = cellsOf[index];
    const get = (column: Column) => (found[column] != null ? (cells[found[column]!] ?? "") : "");
    const raw = get("item");
    const timeText = get("time");
    let date = timeText ? parseTime(timeText) : "";
    if (date && date.length > 10 && request.time_shift_hours) date = shiftTime(date, request.time_shift_hours);
    const fixed = request.fixes[String(line.line)];
    const itemId = names.get(normalizeName(raw)) ?? (fixed || null);
    const row: Row = {
      line: line.line, item_text: raw, time_text: timeText, status: "new", note: null, item_id: itemId, suggestions: [], record: null, problem: null,
      date, pool: "monopoly_limited", occ: null, gift: null, pulls: null, points: null, qty: 1, over: null, fill: null,
    };
    if (fixed === "") return Object.assign(row, { status: "skip", item_id: null });
    if (!itemId) {
      row.status = "check";
      row.suggestions = raw ? suggest(normalizeName(raw), names) : [];
      return row;
    }
    const item = itemOf(w, itemId)!;
    const points = get("roll_points").toLowerCase();
    row.gift = GIFT.includes(points) ? "gift" : SLEEP.includes(points) ? "sleep" : null;
    row.qty = +get("count") || 1;
    row.points = /^\d$/.test(points) ? +points : null;
    row.pulls = /^\d+$/.test(get("pulls")) ? +get("pulls") : null;
    const top = item.rarity === 5 && (item.item_kind === "character" || item.item_kind === "fork");
    row.pool = KIND[get("pool").toLowerCase()] ?? KIND[get("banner").toLowerCase()]
      ?? (!top ? "monopoly_limited" : item.item_kind === "fork" ? "fork_lottery"
        : w.catalog.pools.find((pool) => pool.pool_kind === "monopoly_standard")?.standard_five.includes(itemId) ? "monopoly_standard" : "monopoly_limited");
    if (get("origin").toLowerCase() === "hidden") return Object.assign(row, { status: "skip", note: "hidden" });
    if (date === null || (!date && !top) || (date && date.slice(0, 10) > w.catalog.today)) {
      row.status = "check";
      return row;
    }
    const banner = get("banner");
    const cut = w.catalog.pools.find((pool) => pool.pool_kind === row.pool)?.game_from ?? null;
    const candidates = w.catalog.occurrences.filter((occ) =>
      occ.pool_kind === row.pool
      && (date ? date >= occ.active_from!.slice(0, date.length) && date <= (occ.active_until ?? "9999") : occ.active_from!.slice(0, 10) <= w.catalog.today)
      && (occ.rate_up_5.includes(itemId) || occ.rate_up_5.some((up) => banner && shortName(itemOf(w, up)?.name ?? "") === banner)));
    const old = candidates.filter((occ) => cut && occ.active_from! < cut);
    row.occ = row.pool === "monopoly_standard" ? null
      : candidates.length === 1 ? candidates[0].occurrence_id : !date && cut && old.length === 1 ? old[0].occurrence_id : null;
    row.note = row.gift;
    return row;
  });

  type Candidate = { time: string; entry: Entry };
  const have = new Map<string, Candidate[]>();
  const taken = new Set<string>();
  const keyOf = (pool: PoolKind, item: string, gift: boolean) => `${pool}|${item}|${gift}`;
  const add = (key: string, candidate: Candidate) => have.set(key, [...(have.get(key) ?? []), candidate]);
  for (const pool of w.catalog.pools) {
    for (const { entry } of derivePool(pool.pool_kind, data, w).rows) {
      if (!entry || entry.hidden) continue;
      const gift = entry.gift != null;
      add(keyOf(pool.pool_kind, entry.base.item_id, gift), { time: entry.time ?? "", entry });
      const original = entry.manual ? undefined : w.games.find((record) => record.record_id === entry.id);
      if (original && (original.item_id !== entry.base.item_id || original.time !== entry.time)) {
        add(keyOf(pool.pool_kind, original.item_id, gift), { time: original.time ?? "", entry });
      }
    }
  }
  const take = (row: Row, test: (candidate: Candidate) => boolean) => {
    const found = (have.get(keyOf(row.pool, row.item_id!, row.gift != null)) ?? []).find((candidate) => !taken.has(candidate.entry.id) && test(candidate));
    if (found) taken.add(found.entry.id);
    return found ?? null;
  };
  const open = rows.filter((row) => row.status === "new");
  for (const row of open) {
    if (!row.date) continue;
    const date = row.date;
    const hit = take(row, (c) => Boolean(c.time) && (c.time.startsWith(date) || date.startsWith(c.time)))
      ?? take(row, (c) => !c.time && (!c.entry.occ || c.entry.occ === row.occ));
    if (!hit) continue;
    if (hit.entry.manual && hit.time.length < date.length) {
      row.over = hit.entry.id;
      row.pulls ??= hit.entry.pulls;
      row.note = "replaces";
    } else row.status = "have";
  }
  for (const row of open) {
    if (row.status !== "new" || !row.date || row.over || request.odd_as_new) continue;
    const days = games(row.pool).map((record) => record.time!.slice(0, 10)).sort();
    const day = row.date.slice(0, 10);
    if (days.length && day >= days[0] && day <= days.at(-1)!) row.status = "odd";
  }
  for (const exact of [true, false]) {
    for (const row of open) {
      if (row.date || row.status !== "new" || row.fill) continue;
      const hit = take(row, (c) => !exact || c.entry.dist === row.pulls)?.entry;
      if (!hit) continue;
      if (hit.part && row.pulls != null && row.pulls >= (hit.known ?? 0)) {
        row.fill = hit.id;
        row.note = "pulls";
      } else row.status = "have";
    }
  }

  const odd = rows.filter((row) => row.status === "odd");
  const at = (row: Row, time: string) => games(row.pool).some((record) => record.item_id === row.item_id && record.time!.startsWith(time));
  const aligned = rows.some((row) => row.status === "have" && (row.date?.length ?? 0) > 15 && at(row, row.date!));
  const suggested = request.time_shift_hours || !odd.length || odd.some((row) => row.date!.length < 16) || aligned
    ? null
    : (HOURS.find((hours) => odd.every((row) => at(row, shiftTime(row.date!, hours)))) ?? null);

  const detail = rows.some((row) => row.status === "new" && itemOf(w, row.item_id!)?.rarity === 3);
  const batch = `b${Date.now().toString(36)}`;
  const changeOf = (row: Row): UserChange => row.fill
    ? { kind: "edit_game", record_id: row.fill, item_id: data.edits[row.fill]?.item_id ?? null, time: data.edits[row.fill]?.time ?? null, five_pulls: row.pulls }
    : { kind: "put_manual", record: row.record! };
  for (const row of rows) {
    if (!row.item_id || row.status === "check") continue;
    const record: ManualRecordInput = {
      id: row.over, pool_kind: row.pool, occurrence_id: row.occ, item_id: row.item_id, time: row.date ? apiTime(row.date) : null,
      pulls: row.pulls, roll_points: row.gift === "gift" ? 0 : row.gift === "sleep" ? ROLL_SLEEP : row.points, count: row.qty, detail, batch,
    };
    row.record = record;
    const problem = row.status === "new" ? validateChange(changeOf(row), data, w)[0] : undefined;
    if (problem) Object.assign(row, { status: "check", problem });
  }
  const fresh = rows.filter((row) => row.status === "new");
  if (fresh.length && fresh[0].date && fresh.at(-1)!.date && fresh[0].date > fresh.at(-1)!.date!) fresh.reverse();
  const changes = fresh.map(changeOf);
  const counts = { all: rows.length, new: 0, have: 0, check: 0, odd: 0, skip: 0 };
  for (const row of rows) counts[row.status] += 1;
  return {
    rows: rows.map(({ line, item_text, time_text, status, note, item_id, suggestions, record, problem }) => ({ line, item_text, time_text, status, note, item_id, suggestions, record, problem })),
    counts,
    suggested_shift_hours: suggested,
    changes: { kind: "batch", changes },
  };
}
