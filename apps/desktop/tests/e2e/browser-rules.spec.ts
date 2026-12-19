import { expect, test } from "@playwright/test";

const apiPath = "/src/api/index.ts";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => window.localStorage.setItem("nte.mockScenario", "default"));
  await page.goto("/");
});

test("editing a game hit validates the new item and position before saving", async ({ page }) => {
  const result = await page.evaluate(async (path) => {
    const { api }: typeof import("../../src/api") = await import(path);
    const edit = { kind: "edit_game", record_id: "mock-5", item_id: "rare_1", time: null, five_pulls: 1 } as const;
    await api.userApply("default", { ...edit, record_id: "mock-4", item_id: "common_2", five_pulls: null });
    const third = await api.userPreview("default", edit);
    const refused = await api.userApply("default", edit).then(() => false, () => true);
    const original = (await api.userCatalog("default")).user.edits["mock-5"];
    await api.userApply("default", { ...edit, five_pulls: 3 });
    const moved = { ...edit, time: "2026-01-08 18:00:00" };
    const first = await api.userPreview("default", moved);
    const applied = await api.userApply("default", moved);
    const saved = (await api.userCatalog("default")).user;
    await api.userApply("default", applied.undo);
    const restored = (await api.userCatalog("default")).user;
    return { third, refused, original, first, saved, restored };
  }, apiPath);
  expect(result.third.ready).toBe(false);
  expect(result.third.problems).toContainEqual({ field: "pulls", code: "range", min: 3, max: 90 });
  expect(result.refused).toBe(true);
  expect(result.original).toBeUndefined();
  expect(result.first.ready).toBe(true);
  expect(result.saved.five_pulls["mock-5"]).toBe(1);
  expect(result.restored.five_pulls["mock-5"]).toBe(3);
});

test("a timed banner ends at the cutoff, a date-only hit still belongs to that day", async ({ page }) => {
  const { atCutoff, dateOnly, rows } = await page.evaluate(async (path) => {
    const { api }: typeof import("../../src/api") = await import(path);
    const record = {
      id: null, pool_kind: "monopoly_limited", occurrence_id: "Lottery_Nanali@2025-04", item_id: "1010",
      time: "2025-05-13", pulls: null, roll_points: null, count: null, detail: false,
    } as const;
    const atCutoff = await api.userPreview("default", { kind: "put_manual", record: { ...record, time: "2025-05-13 06:00:00" } });
    const dateOnly = await api.userPreview("default", { kind: "put_manual", record });
    await api.userApply("default", { kind: "put_manual", record });
    const { rows } = await api.recordPage("default", { origins: ["manual"] });
    return { atCutoff, dateOnly, rows };
  }, apiPath);
  expect(atCutoff.problems).toContainEqual(expect.objectContaining({ field: "time", code: "occurrence" }));
  expect(atCutoff.ready).toBe(false);
  expect(dateOnly.ready).toBe(true);
  expect(rows).toMatchObject([{ kind: "record", record: { item_id: "1010", derived: { rate_up_result: "up" } } }]);
});

test("a numeric zero and a named gift have different pull totals", async ({ page }) => {
  const { rows, total_pulls, saved } = await page.evaluate(async (path) => {
    const { api }: typeof import("../../src/api") = await import(path);
    const preview = await api.tableImportPreview("default", {
      text: [
        "道具名稱,卡池類型,獲得時間,投擲點數",
        "薄荷,限定棋盤,2026-01-05 10:00:00,0",
        "薄荷,限定棋盤,2026-01-05 10:01:00,集點贈禮",
      ].join("\n"),
      path: null, time_shift_hours: 0, odd_as_new: false, fixes: {},
    });
    await api.userApply("default", preview.changes);
    const saved = await api.poolKindDetail("default", "monopoly_limited");
    return { rows: preview.rows, total_pulls: preview.total_pulls, saved: saved.summary.total_pulls };
  }, apiPath);
  expect(rows.map((row) => row.record?.roll_points)).toEqual([null, 0]);
  expect(total_pulls).toEqual({ before: 3, after: 4 });
  expect(saved).toBe(4);
});

test("an imported profile survives renaming and stays isolated across profiles and tabs", async ({ page, context }) => {
  const imported = await page.evaluate(async (path) => {
    const { api }: typeof import("../../src/api") = await import(path);
    const text = JSON.stringify({
      info: { schema: "nte-gacha-export", schema_version: "2.2" },
      nte: { list: [{
        record_id: "added", record_type: "monopoly", source_order: 1, pool_id: "CardPool_Character",
        lottery_id: "Lottery_Nanali", item_id: "1010", time: "2025-05-01 11:00:00", count: 1, roll_points: 1,
      }] },
    });
    const first = await api.importData("default", { text, path: null });
    const repeated = await api.importData("default", { text, path: null });
    return [first?.records_inserted, repeated?.records_inserted, (await api.dashboardOverview("default")).total_records];
  }, apiPath);
  expect(imported).toEqual([1, 0, 5]);
  const other = await context.newPage();
  await other.goto("/");
  const total = await other.evaluate(async (path) => {
    const { api }: typeof import("../../src/api") = await import(path);
    return (await api.dashboardOverview("default")).total_records;
  }, apiPath);
  expect(total).toBe(4);

  const profiles = await page.evaluate(async (path) => {
    const { api }: typeof import("../../src/api") = await import(path);
    await api.createProfile("second");
    await api.renameProfile("default", "renamed");
    const [a, b] = await Promise.all([api.dashboardOverview("renamed"), api.dashboardOverview("second")]);
    await api.deleteProfile("renamed");
    await api.createProfile("renamed");
    const recreated = await api.dashboardOverview("renamed");
    return [a.total_records, a.profile.active, b.total_records, b.profile.active, recreated.total_records];
  }, apiPath);
  expect(profiles).toEqual([5, true, 0, false, 0]);
});
