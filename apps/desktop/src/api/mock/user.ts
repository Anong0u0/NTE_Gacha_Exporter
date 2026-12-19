import type { AppApi, PoolKind, UserData } from "../types";
import { mockRecordsForScenario } from "../mock-data";
import { mockScenarioUserData } from "../mock-data/manual";
import { mockCatalog, mockPoolLabels } from "./userCatalog";
import { applyChange, compare, previewChange, validateChange, type World } from "./userEngine";
import { mockTableImport } from "./userImport";

let userData: UserData | undefined;
export const mockUserData = () => (userData ??= mockScenarioUserData());

export function mockWorld(locale?: string): World {
  const games = [...mockRecordsForScenario()].sort((a, b) => compare(a.time ?? "", b.time ?? "") || a.source_order - b.source_order);
  const gameFrom: Partial<Record<PoolKind, string>> = {};
  for (const record of games) if (record.time) gameFrom[record.pool_kind] ??= record.time;
  return { catalog: mockCatalog(locale, gameFrom), games, labels: mockPoolLabels(locale) };
}

type MockUserApi = Pick<AppApi, "userCatalog" | "userPreview" | "userApply" | "tableImportPreview">;

export const mockUserApi: MockUserApi = {
  async userCatalog(_profileName, locale) {
    return { ...mockWorld(locale).catalog, user: structuredClone(mockUserData()) };
  },
  async userPreview(_profileName, change, locale, lastId) {
    return previewChange(change, mockUserData(), mockWorld(locale), lastId ?? null);
  },
  async userApply(_profileName, change, locale) {
    const w = mockWorld(locale);
    const problems = validateChange(change, mockUserData(), w);
    if (problems.length) throw new Error(`invalid change: ${problems.map((problem) => `${problem.field} ${problem.code}`).join(", ")}`);
    let next = Math.max(0, ...mockUserData().manual.map((record) => Number(record.id.match(/^m(\d+)$/)?.[1] ?? 0)));
    return applyChange(mockUserData(), change, w, () => `m${(next += 1)}`);
  },
  async tableImportPreview(_profileName, request, locale) {
    return mockTableImport(request, mockUserData(), mockWorld(locale));
  },
};
