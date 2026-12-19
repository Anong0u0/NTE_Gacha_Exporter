import type { DisplayRecord, UserData } from "../types";
import { mockScenario, type MockScenario } from "./common";
import { mockLatestFiveCostDistanceForkRecords, mockLatestFiveCrossBannerRecords } from "./records";

const manualRecordsSeed: UserData = {
  manual: [
    { id: "m1", pool_kind: "monopoly_limited", occurrence_id: "limited_mock@2025-12", item_id: "mock_five_2", time: null, pulls: null, roll_points: null, count: null, detail: false },
    { id: "m2", pool_kind: "monopoly_limited", occurrence_id: "limited_mock@2025-12", item_id: "rare_1", time: "2025-12-20", pulls: 64, roll_points: null, count: null, detail: false },
    { id: "m3", pool_kind: "monopoly_limited", occurrence_id: "limited_mock@2026-01", item_id: "common_2", time: "2026-01-08 19:20:00", pulls: null, roll_points: 4, count: null, detail: false, batch: "b1" },
    { id: "m4", pool_kind: "monopoly_limited", occurrence_id: "limited_mock@2026-01", item_id: "common_2", time: "2026-01-08 19:21:00", pulls: null, roll_points: 5, count: null, detail: false, batch: "b1" },
  ],
  edits: { "mock-5": { item_id: null, time: "2026-01-10 18:06:00" } },
  hidden: ["mock-3"],
  five_pulls: { "mock-2": 30 },
  current_pity: { monopoly_limited: { five: 12, four: null } },
};

function historySeed(records: DisplayRecord[], current_pity: UserData["current_pity"] = {}): UserData {
  const hits = records.filter((record) => record.derived.hit_rarity === 5);
  return { manual: [], edits: {}, hidden: [], five_pulls: Object.fromEntries(hits.map((record) => [record.record_id, record.derived.pity_5_before + 1])), current_pity };
}

const seeds: Partial<Record<MockScenario, () => UserData>> = {
  "manual-records": () => structuredClone(manualRecordsSeed),
  "latest-five-cost-distance": () => historySeed(mockLatestFiveCostDistanceForkRecords, { fork_lottery: { five: 12, four: 0 } }),
  "latest-five-cross-banner": () => historySeed(mockLatestFiveCrossBannerRecords),
};

export function mockScenarioUserData(): UserData {
  return seeds[mockScenario()]?.() ?? { manual: [], edits: {}, hidden: [], five_pulls: {}, current_pity: {} };
}
