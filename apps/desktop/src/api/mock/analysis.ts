import type {
  DashboardSelection,
  DashboardSelectionDetail,
  DisplayRecord,
  FiveStarRecord,
  ImportReport,
  PityState,
  PoolKind,
  PoolKindSummary,
  PullRarityBucketKey,
} from "../types";
import {
  mockBannersForScenario,
  mockEmptyPoolSummary,
  mockProfile,
  mockRecordsForScenario,
  mockSummaryForScenario,
  mockTimeStats,
  type MockRecord,
} from "../mock-data";
import { mockIsFocusedFiveStarWallRecord, mockPoolKinds, mockPools } from "./timeline";

function mockPoolSummaries(pools: ReturnType<typeof mockPools>): PoolKindSummary[] {
  return [...mockSummaryForScenario(), mockEmptyPoolSummary("monopoly_standard", "Standard Board", 90)].map((summary) => {
    const pool = pools[summary.pool_kind];
    return { ...summary, total_pulls: pool.total, current_pity: pool.now, current_ten_pull_progress: pool.four };
  });
}

export function mockPoolKindDetail(poolKind: PoolKind, locale?: string) {
  const detail = mockSelectionDetail({ kind: "pool_kind", pool_kind: poolKind }, locale);
  return { summary: detail.summary, five_star_history: detail.five_star_history, five_star_wall_history: detail.five_star_wall_history };
}

export async function mockOverview(locale?: string) {
  const pools = mockPools(locale);
  const records = mockPoolKinds.flatMap((kind) => pools[kind].rows.flatMap(({ row }) => (row.kind === "record" ? [row.record] : [])));
  const banners = mockBannersForScenario();
  return {
    profile: mockProfile,
    last_run: mockReport("default", "raw_jsonl", "sample.raw.jsonl"),
    total_records: records.length,
    pool_kinds: mockPoolSummaries(pools),
    banner_occurrences: banners,
    time_stats: mockTimeStats,
    rarity_distribution: [
      { rarity: 5, count: 3, percent: 0.016 },
      { rarity: 4, count: 18, percent: 0.099 },
      { rarity: 3, count: 161, percent: 0.885 },
    ],
    item_ranking: [
      { item_id: "common_2", item_name: "Training Log", item_asset_refs: {}, rarity: 3, reward_count: 1, count: 44 },
      { item_id: "rare_1", item_name: "Sigrid", item_asset_refs: records.find((record) => record.item_id === "rare_1")?.item_asset_refs ?? {}, rarity: 5, reward_count: 1, count: 2 },
    ],
  };
}

export function mockSelectionDetail(selection: DashboardSelection, locale?: string): DashboardSelectionDetail {
  const pools = mockPools(locale);
  const pool = pools[selection.pool_kind];
  const poolSummaries = mockPoolSummaries(pools);
  const banners = mockBannersForScenario();
  const poolKindRecords = pool.rows.flatMap(({ row }) => (row.kind === "record" ? [row.record] : []));
  const noDetailPulls = pool.rows.reduce((total, { row }) => {
    const inScope = row.kind === "no_detail" && (selection.kind === "pool_kind" || row.banner_occurrence.occurrence_id === selection.occurrence_id);
    return total + (inScope ? row.pulls : 0);
  }, 0);
  const records = poolKindRecords.filter((record) =>
    selection.kind === "pool_kind"
      ? true
      : record.derived.banner_occurrence_id === selection.occurrence_id,
  );
  const baseSummary =
    selection.kind === "pool_kind"
      ? poolSummaries.find((item) => item.pool_kind === selection.pool_kind)
      : banners.find((banner) => banner.occurrence_id === selection.occurrence_id);
  const label =
    selection.kind === "pool_kind"
      ? (baseSummary as PoolKindSummary | undefined)?.label
      : banners.find((banner) => banner.occurrence_id === selection.occurrence_id)?.title;
  const poolKind = selection.pool_kind;
  const fallback = poolSummaries.find((item) => item.pool_kind === poolKind) ?? poolSummaries[0];
  const countableRecords = records.filter((record) => record.derived.counts_as_pull);
  const fiveStarRecords = countableRecords.filter((record) => record.derived.hit_rarity === 5);
  const fiveStarWallRecords = records.filter((record) => mockIsFiveStarWallRecord(record, poolKind)).reverse();
  const fiveStarDistances = mockFiveStarDistances(poolKindRecords, poolKind);
  const fiveStarRecord = (record: DisplayRecord): FiveStarRecord => ({
    record,
    pity_distance: record.derived.pity_5_before + 1,
    five_star_distance: fiveStarDistances.get(record.record_id)?.five_star_distance ?? record.derived.pity_5_before + 1,
    focused_distance: fiveStarDistances.get(record.record_id)?.focused_distance ?? null,
    focused_state: fiveStarDistances.get(record.record_id)?.focused_state ?? null,
    pity_state: record.derived.pity_5_state,
    result: record.derived.rate_up_result,
    guarantee_before: record.derived.guarantee_5_before,
    guarantee_after: record.derived.guarantee_5_after,
  });
  const fiveStarHistory = fiveStarRecords.map(fiveStarRecord);
  const exactPities = fiveStarHistory.filter((hit) => hit.pity_state === "exact").map((hit) => hit.pity_distance);
  const fourStarRecords = countableRecords.filter((record) => record.derived.hit_rarity === 4);
  const average4StarPity = mockAverage4StarPity(countableRecords);
  const summary: PoolKindSummary = {
    ...fallback,
    label: label ?? fallback.label,
    total_pulls: selection.kind === "pool_kind" ? pool.total : (baseSummary?.total_pulls ?? countableRecords.length + noDetailPulls),
    hit_count: fiveStarRecords.length,
    five_star_item_count: countableRecords.filter((record) => record.rarity === 5).length,
    up_count: countableRecords.filter((record) => record.rarity === 5 && record.derived.rate_up_result === "up").length,
    off_rate_count: countableRecords.filter((record) => record.rarity === 5 && record.derived.rate_up_result === "off_rate").length,
    not_applicable_rate_up_count: countableRecords.filter((record) => record.rarity === 5 && record.derived.rate_up_result === "not_applicable").length,
    unknown_rate_up_count: countableRecords.filter((record) => record.rarity === 5 && record.derived.rate_up_result === "unknown").length,
    four_star_count: fourStarRecords.length,
    average_4star_pity: average4StarPity,
    average_5star_pity: exactPities.length ? exactPities.reduce((total, value) => total + value, 0) / exactPities.length : null,
    min_5star_pity: exactPities.length ? Math.min(...exactPities) : null,
    max_5star_pity: exactPities.length ? Math.max(...exactPities) : null,
    latest_5star: fiveStarRecords.at(-1) ?? null,
    latest_5star_any: fiveStarWallRecords[0] ?? null,
  };
  const rarityCounts = new Map<number, number>();
  for (const record of countableRecords) {
    if (record.rarity != null) rarityCounts.set(record.rarity, (rarityCounts.get(record.rarity) ?? 0) + 1);
  }
  const knownTotal = [...rarityCounts.values()].reduce((total, count) => total + count, 0);
  const rarity_distribution = [...rarityCounts.entries()]
    .sort(([left], [right]) => right - left)
    .map(([rarity, count]) => ({ rarity, count, percent: knownTotal ? count / knownTotal : 0 }));
  const hitRarityCounts = new Map<number, number>();
  for (const record of countableRecords) {
    if (record.derived.hit_rarity === 5 && record.derived.rate_up_result !== "up") continue;
    if (record.derived.hit_rarity === 5 || record.derived.hit_rarity === 4 || record.derived.hit_rarity === 3) {
      hitRarityCounts.set(record.derived.hit_rarity, (hitRarityCounts.get(record.derived.hit_rarity) ?? 0) + 1);
    }
  }
  const knownHitTotal = [...hitRarityCounts.values()].reduce((total, count) => total + count, 0);
  const hit_rarity_distribution = [...hitRarityCounts.entries()]
    .sort(([left], [right]) => right - left)
    .map(([rarity, count]) => ({ rarity, count, percent: knownHitTotal ? count / knownHitTotal : 0 }));
  const pullRarityCounts = new Map<PullRarityBucketKey, number>();
  for (const record of countableRecords) {
    const key = mockPullRarityBucketKey(record, poolKind);
    pullRarityCounts.set(key, (pullRarityCounts.get(key) ?? 0) + 1);
  }
  pullRarityCounts.set("no_detail", noDetailPulls);
  const pullTotal = countableRecords.length + noDetailPulls;
  const pull_rarity_distribution = mockPullRarityBucketOrder(poolKind)
    .map((key) => {
      const count = pullRarityCounts.get(key) ?? 0;
      return {
        key,
        rarity: mockPullRarityBucketRarity(key),
        count,
        percent: pullTotal ? count / pullTotal : 0,
      };
    })
    .filter((bucket) => bucket.count > 0);
  const itemCounts = new Map<string, { item_id: string; item_name: string; item_asset_refs: Record<string, unknown>; rarity?: number | null; reward_count: number; count: number }>();
  for (const record of countableRecords) {
    const reward_count = record.count ?? 1;
    const key = `${record.item_id}\0${reward_count}`;
    const entry = itemCounts.get(key) ?? {
      item_id: record.item_id,
      item_name: record.item_name,
      item_asset_refs: record.item_asset_refs,
      rarity: record.rarity,
      reward_count,
      count: 0,
    };
    entry.count += 1;
    itemCounts.set(key, entry);
  }
  const item_ranking = [...itemCounts.values()]
    .sort(
      (left, right) =>
        right.count - left.count ||
        (right.rarity ?? 0) - (left.rarity ?? 0) ||
        left.item_name.localeCompare(right.item_name) ||
        left.reward_count - right.reward_count,
    );

  return {
    summary,
    five_star_history: fiveStarHistory,
    five_star_wall_history: fiveStarWallRecords.map(fiveStarRecord),
    rarity_distribution,
    hit_rarity_distribution,
    pull_rarity_distribution,
    item_ranking,
  };
}

const pityRank: Record<PityState, number> = { exact: 0, at_least: 1, unknown: 2 };

function mockFiveStarDistances(records: MockRecord[], poolKind: PoolKind) {
  const distances = new Map<string, { five_star_distance: number; focused_distance: number | null; focused_state: PityState | null }>();
  let fallbackPull = 0;
  let currentPull = 0;
  let lastFiveStarPull: number | null = null;
  let currentFiveStarDistance: number | null = null;
  let lastFocusedPull: number | null = null;
  let currentFocused: [number, PityState] | null = null;
  let spanned: PityState = "exact";

  for (const record of records) {
    if (record.derived.counts_as_pull) {
      fallbackPull += 1;
      currentPull = record.derived.pull_no_in_pool_kind ?? fallbackPull;
    }
    const effectivePull = currentPull || record.derived.pull_no_in_pool_kind || record.derived.pity_5_before + 1;
    if (record.derived.hit_rarity === 5 && pityRank[record.derived.pity_5_state] > pityRank[spanned]) spanned = record.derived.pity_5_state;
    if (!mockIsFiveStarWallRecord(record, poolKind)) continue;

    const fiveStarDistance: number =
      effectivePull === lastFiveStarPull
        ? currentFiveStarDistance ?? 0
        : effectivePull - (lastFiveStarPull ?? 0);
    lastFiveStarPull = effectivePull;
    currentFiveStarDistance = fiveStarDistance;

    let focused: [number, PityState] | null = null;
    if (mockIsFocusedFiveStarWallRecord(record)) {
      focused = effectivePull === lastFocusedPull ? currentFocused ?? [0, "exact"] : [effectivePull - (lastFocusedPull ?? 0), spanned];
      if (effectivePull !== lastFocusedPull) spanned = "exact";
      lastFocusedPull = effectivePull;
      currentFocused = focused;
    }

    distances.set(record.record_id, {
      five_star_distance: fiveStarDistance,
      focused_distance: focused?.[0] ?? null,
      focused_state: focused?.[1] ?? null,
    });
  }

  return distances;
}

function mockIsFiveStarWallRecord(record: MockRecord, poolKind: PoolKind) {
  if (record.origin === "hidden") return false;
  return poolKind === "fork_lottery" ? record.derived.hit_rarity === 5 : record.rarity === 5;
}

function mockPullRarityBucketKey(record: MockRecord, poolKind: PoolKind): PullRarityBucketKey {
  if (record.rarity === 5) {
    if (poolKind === "monopoly_limited" || poolKind === "monopoly_standard") {
      return record.item_kind === "character" ? "five_character" : "five_item";
    }
    if (poolKind === "fork_lottery" && record.derived.hit_rarity === 5) {
      if (record.derived.rate_up_result === "up") return "five_up";
      if (record.derived.rate_up_result === "off_rate") return "five_non_up";
      return "five_item";
    }
    return "five_item";
  }
  if (record.rarity === 4) {
    if (poolKind === "monopoly_limited" || poolKind === "monopoly_standard") {
      return record.item_kind === "character" ? "four_character" : "four_item";
    }
    return record.derived.hit_rarity === 4 ? "four_hit" : "four_item";
  }
  if (record.rarity === 3) return "three";
  return "unknown";
}

function mockPullRarityBucketOrder(poolKind: PoolKind): PullRarityBucketKey[] {
  if (poolKind === "monopoly_standard" || poolKind === "monopoly_limited") {
    return ["five_character", "five_item", "four_character", "four_item", "three", "no_detail", "unknown"];
  }
  return ["five_up", "five_non_up", "five_item", "four_hit", "four_item", "three", "no_detail", "unknown"];
}

function mockPullRarityBucketRarity(key: PullRarityBucketKey) {
  if (key.startsWith("five_")) return 5;
  if (key.startsWith("four_")) return 4;
  if (key === "three") return 3;
  return null;
}

function mockAverage4StarPity(records: MockRecord[]) {
  const intervals: number[] = [];
  let current = 0;
  for (const record of [...records].sort(
    (left, right) =>
      (left.derived.pull_no_in_banner_occurrence ?? 0)
      - (right.derived.pull_no_in_banner_occurrence ?? 0),
  )) {
    current += 1;
    if (record.derived.hit_rarity === 4 || record.derived.hit_rarity === 5) {
      intervals.push(current);
      current = 0;
    }
  }
  return intervals.length ? intervals.reduce((total, value) => total + value, 0) / intervals.length : null;
}

export function mockReport(profileName: string, sourceKind: string, sourcePath: string): ImportReport {
  const recordCount = mockRecordsForScenario().length;
  return {
    profile_name: profileName,
    source_kind: sourceKind,
    source_path: sourcePath,
    records_seen: recordCount,
    records_inserted: recordCount,
    records_skipped: 0,
    manual_added: 0,
    manual_replaced: 0,
    user_entries_added: 0,
    completed_at: String(Date.now()),
  };
}
