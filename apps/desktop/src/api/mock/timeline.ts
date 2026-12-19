import type { DisplayRecord, PoolKind, RecordFilter, RecordList, RecordRow } from "../types";
import { mockUserData, mockWorld } from "./user";
import { compare, derivePool, type Derived, type World } from "./userEngine";

export const mockPoolKinds: PoolKind[] = ["monopoly_limited", "monopoly_standard", "fork_lottery"];

export function mockPools(locale?: string): Record<PoolKind, Derived> {
  const w = mockWorld(locale);
  const data = mockUserData();
  const pools = mockPoolKinds.map((kind) => {
    const pool = derivePool(kind, data, w);
    const rows = pool.rows.map((item) => (item.row.kind === "record" && item.entry ? { ...item, row: { kind: "record" as const, record: appRecord(item.row.record, item.entry.dist != null, w) } } : item));
    return [kind, { ...pool, rows }];
  });
  return Object.fromEntries(pools) as Record<PoolKind, Derived>;
}

function appRecord(record: DisplayRecord, hit: boolean, w: World): DisplayRecord {
  const derived = { ...record.derived, pity_5_state: hit ? record.derived.pity_5_state : "exact" as const };
  if (!record.original || record.original.item_id === record.item_id) return { ...record, derived };
  const occ = w.catalog.occurrences.find((item) => item.occurrence_id === record.banner_occurrence.occurrence_id);
  const result = record.derived.hit_rarity !== 5 || !occ ? "unknown" : occ.rate_up_5.includes(record.item_id) ? "up" : "off_rate";
  const mark = record.pool_kind !== "fork_lottery" || result === "unknown" ? null : result === "up" ? "win" : "lose";
  return { ...record, fork_result_mark: mark, derived: { ...derived, rate_up_result: result } };
}

export function mockRecordPage(filter: RecordFilter, locale?: string): RecordList {
  const pools = mockPools(locale);
  const set = mockUserData().current_pity;
  const kinds = filter.pool_kind ? [filter.pool_kind] : mockPoolKinds;
  const showInfoRows = !hasItemConditions(filter);
  const body = kinds
    .flatMap((kind) => pools[kind].rows)
    .filter(({ row }) => (row.kind === "record" ? matchesFilter(row.record, filter) : row.kind === "no_detail" && showInfoRows && matchesBanner(row, filter)))
    .sort((left, right) => compare(left.key, right.key));
  const current = showInfoRows && !filter.banner_occurrence_ids?.length
    ? kinds.flatMap((kind) => pools[kind].rows.filter(({ row }) => row.kind === "current_pity" && set[kind]))
    : [];
  const ordered = (filter.sort_direction ?? "desc") === "desc" ? [...current, ...body.reverse()] : [...body, ...current];

  const head: RecordRow[] = [];
  const pages: RecordRow[][] = [];
  for (const { row } of ordered) {
    if (row.kind === "record") pages.push([row]);
    else (pages.at(-1) ?? head).push(row);
  }
  const offset = filter.offset ?? 0;
  const limit = filter.limit ?? 50;
  return { total: pages.length, rows: [...(offset === 0 ? head : []), ...pages.slice(offset, offset + limit).flat()] };
}

export function mockRecordPosition(filter: RecordFilter, recordId: string, locale?: string) {
  const { rows, total } = mockRecordPage({ ...filter, offset: 0, limit: Number.MAX_SAFE_INTEGER }, locale);
  const at = rows.findIndex((row) => (row.kind === "record" ? row.record.record_id : row.id) === recordId);
  if (at < 0) return null;
  const before = rows.slice(0, at).filter((row) => row.kind === "record").length;
  return Math.max(0, Math.min(before, total - 1));
}

function hasItemConditions(filter: RecordFilter) {
  return Boolean(
    filter.rarities?.length || filter.focused_rarities?.length || filter.rate_up_results?.length || filter.roll_buckets?.length
    || filter.item_kinds?.length || filter.fork_result_marks?.length || filter.fork_pity_badges?.length || filter.origins?.length
    || filter.search?.trim(),
  );
}

function matchesBanner(row: RecordRow, filter: RecordFilter) {
  if (!filter.banner_occurrence_ids?.length) return true;
  return row.kind === "no_detail" && filter.banner_occurrence_ids.includes(row.banner_occurrence.occurrence_id ?? "");
}

function matchesFilter(record: DisplayRecord, filter: RecordFilter) {
  const search = filter.search?.toLowerCase().trim();
  if (
    filter.banner_occurrence_ids?.length
    && (!record.derived.banner_occurrence_id || !filter.banner_occurrence_ids.includes(record.derived.banner_occurrence_id))
  ) return false;
  if (filter.rarities?.length && (record.rarity == null || !filter.rarities.includes(record.rarity))) return false;
  if (filter.focused_rarities?.length && !filter.focused_rarities.some((rarity) => mockMatchesFocusedRarity(record, rarity))) return false;
  if (filter.rate_up_results?.length && !filter.rate_up_results.includes(record.derived.rate_up_result)) return false;
  if (filter.roll_buckets?.length && !filter.roll_buckets.includes(record.roll_bucket)) return false;
  if (filter.item_kinds?.length && !filter.item_kinds.includes(record.item_kind)) return false;
  if (filter.fork_result_marks?.length && (!record.fork_result_mark || !filter.fork_result_marks.includes(record.fork_result_mark))) return false;
  if (filter.fork_pity_badges?.length && (!record.derived.pity_badge || !filter.fork_pity_badges.includes(record.derived.pity_badge))) return false;
  if (filter.origins?.length && !filter.origins.includes(record.origin)) return false;
  if (search && !`${record.item_name} ${record.item_id}`.toLowerCase().includes(search)) return false;
  return true;
}

function mockMatchesFocusedRarity(record: DisplayRecord, rarity: number) {
  if (rarity === 5) return mockIsFocusedFiveStarWallRecord(record);
  if (rarity === 3 || rarity === 4) return record.derived.hit_rarity === rarity;
  return false;
}

export function mockIsFocusedFiveStarWallRecord(record: DisplayRecord) {
  if (record.pool_kind === "fork_lottery") {
    return record.derived.hit_rarity === 5 && record.derived.rate_up_result === "up";
  }
  return record.item_kind === "character" && record.rarity === 5;
}
