import { expect, test, type Page } from "@playwright/test";

const mockScenarioKey = "nte.mockScenario";
const prefsKey = "nte.recordView.v1:default";

async function useScenario(page: Page, scenario: "manual-records" | "empty") {
  await page.addInitScript(
    ({ mockScenarioKey, prefsKey, scenario }) => {
      window.localStorage.setItem(mockScenarioKey, scenario);
      window.localStorage.removeItem(prefsKey);
    },
    { mockScenarioKey, prefsKey, scenario },
  );
  await page.goto("/");
}

async function openRecords(page: Page, poolKind: "monopoly_limited" | "fork_lottery" | "all" = "monopoly_limited") {
  await page.locator('[data-agent-id="nav-records"]').click();
  await page.locator(`[data-record-pool-kind="${poolKind}"]`).click();
  await expect(page.locator(`[data-record-pool-kind="${poolKind}"]`)).toHaveClass(/active/);
}

const row = (page: Page, recordId: string) => page.locator(`.history-line[data-record-id="${recordId}"]`);
const toast = (page: Page) => page.locator('[data-agent-id="app-toast"]');
const dialog = (page: Page) => page.locator('[data-agent-id="manual-dialog"]');
const actionLabels = (line: ReturnType<typeof row>) => line.locator(".row-actions button").evaluateAll((buttons) => buttons.map((button) => button.getAttribute("title")));

function openDialog(page: Page, target: object) {
  return page.evaluate(([path, target]) => import(path as string).then((m) => m.openManualDialog(target)), ["/src/app/manualDialog.ts", target] as const);
}

async function chooseOrigin(page: Page, label: string) {
  const filter = page.locator('[data-agent-id="records-origin-filter"]');
  await filter.locator(".multi-select-trigger").click();
  await filter.locator(".multi-select-option").filter({ hasText: label }).click();
  await page.keyboard.press("Escape");
}

async function expectMarked(page: Page, recordId: string) {
  await expect(row(page, recordId)).toHaveClass(/\bhot\b/);
  await expect(row(page, recordId)).toBeInViewport();
}

test.describe("manual records scenario", () => {
  test.beforeEach(async ({ page }) => {
    await useScenario(page, "manual-records");
  });

  test("records mark manual, edited, hidden rows and user-entered pulls", async ({ page }) => {
    await openRecords(page);

    await expect(row(page, "m3").locator('[data-origin-mark="manual"]')).toHaveAttribute("title", "手動新增");
    await expect(row(page, "mock-5").locator('[data-origin-mark="edited"]')).toHaveAttribute("title", "自己改的，原本是Golden Upgrade Core，2026-01-10 18:05:00");
    await expect(row(page, "mock-5")).toContainText("2026-01-10 18:06:00");
    await expect(row(page, "mock-5").locator(":scope > span").nth(7)).toHaveText("-");
    await expect(row(page, "mock-3")).toHaveClass(/is-hidden/);
    await expect(row(page, "mock-3").locator('[data-origin-mark="hidden"]')).toBeVisible();
    await expect(row(page, "mock-3").locator(":scope > span").first()).toHaveText("-");

    const period = row(page, "m1").locator(".record-period > span");
    await expect(period).toHaveText(["2025-12-03", "2025-12-30"]);
    expect(await period.evaluateAll((days) => days.map((day) => day.getClientRects().length))).toEqual([1, 1]);

    await openRecords(page, "fork_lottery");
    const pullsMark = row(page, "mock-2").locator('[data-origin-mark="pulls"]');
    await expect(pullsMark).toHaveAttribute("title", "自己填的");
    await pullsMark.click();
    await expect(dialog(page).locator("h2")).toHaveText("修改遊戲紀錄");
    await expect(page.locator("#manual-pulls")).toHaveValue("30");
  });

  for (const width of [800, 1000]) {
    test(`paging and filters stay visible at ${width} wide`, async ({ page }) => {
      await page.setViewportSize({ width, height: 600 });
      await openRecords(page, "all");
      const controls = page.locator('[data-agent-id="records-history"] .pager > *, .filter-grid .field, [data-record-pool-kind]');
      expect(await controls.count()).toBeGreaterThan(12);
      for (const control of await controls.all()) await expect(control).toBeInViewport({ ratio: 1 });
    });
  }

  test("a weapon record between two pools names no pool", async ({ page }) => {
    await page.evaluate((path) => import(path).then(({ api }) => api.userApply("default", {
      kind: "put_manual",
      record: { id: null, pool_kind: "fork_lottery", occurrence_id: null, item_id: "fork_dustbin", time: "2025-06-20 12:00:00", pulls: null, roll_points: null, count: null, detail: true },
    })), "/src/api/index.ts");
    await openRecords(page, "fork_lottery");
    await expect(page.locator(".history-line").filter({ hasText: "2025-06-20" })).toContainText("未知卡池");
  });

  test("the pen marks before item names open the edit window", async ({ page }) => {
    await openRecords(page);
    await row(page, "mock-5").locator('[data-origin-mark="edited"]').click();
    await expect(dialog(page).locator("h2")).toHaveText("修改遊戲紀錄");
    await page.locator('[data-agent-id="manual-close"]').click();
    await row(page, "m3").locator('[data-origin-mark="manual"]').click();
    await expect(dialog(page).locator("h2")).toHaveText("修改紀錄");
  });

  test("hover buttons cover the cells under them", async ({ page }) => {
    await openRecords(page);
    await row(page, "mock-5").hover();
    const actions = row(page, "mock-5").locator(".row-actions");
    await expect(actions).toHaveCSS("opacity", "1");
    expect(await actions.evaluate((node) => getComputedStyle(node).backgroundColor)).not.toBe("rgba(0, 0, 0, 0)");
  });

  test("source filter keeps only the chosen origins and drops summary rows", async ({ page }) => {
    await openRecords(page, "all");
    await expect
      .poll(() => page.locator('[data-row-kind="current_pity"]').evaluateAll((rows) => rows.map((row) => (row as HTMLElement).dataset.poolKind)))
      .toEqual(["monopoly_limited"]);
    const filter = page.locator('[data-agent-id="records-origin-filter"]');
    await filter.locator(".multi-select-trigger").click();
    await filter.locator(".multi-select-option").filter({ hasText: "自己加的" }).click();

    await expect(page.locator(".history-line[data-record-id]")).toHaveCount(4);
    await expect(page.locator('.history-line[data-origin="manual"]')).toHaveCount(4);
    await expect(page.locator('[data-row-kind="no_detail"], [data-row-kind="current_pity"]')).toHaveCount(0);

    await filter.locator(".multi-select-option").filter({ hasText: "已隱藏" }).click();
    await expect(page.locator(".history-line[data-record-id]")).toHaveCount(5);
    await expect(row(page, "mock-3")).toBeVisible();
    await expect
      .poll(() => page.evaluate((key) => JSON.parse(window.localStorage.getItem(key) ?? "{}").origins, prefsKey))
      .toEqual(["manual", "hidden"]);
  });

  test("no-detail and current-pity rows, 36+ and ? in 5★ progress", async ({ page }) => {
    await openRecords(page);

    const currentPity = page.locator('[data-row-kind="current_pity"][data-pool-kind="monopoly_limited"]');
    await expect(currentPity).toContainText("目前保底：5★ 12/90，4★ -/10");
    await expect(currentPity.getByRole("button", { name: "改回自動 限定池" })).toHaveCount(1);
    expect(await actionLabels(currentPity)).toEqual(["改回自動", "修改"]);
    await expect(page.locator('[data-row-kind="current_pity"]')).toHaveCount(1);

    const gap = page.locator('[data-row-id="gap:m2"]');
    await expect(gap).toContainText("沒有明細");
    await expect(gap).toContainText("1–63");
    await expect(gap.locator(".five-progress-cell")).toHaveText("1–63");

    await expect(row(page, "m2").locator(".five-progress-cell")).toHaveText("64自己填的");
    await expect(row(page, "m1").locator(".five-progress-cell")).toHaveText("?");
    await expect(row(page, "m3").locator(":scope > span").first()).toHaveText("66");
    const atLeast = row(page, "mock-4").locator(".pulls-fill");
    await expect(atLeast).toHaveText("3+");
    await expect(atLeast).toHaveAttribute("title", /至少 3 抽/);
    await atLeast.click();
    await expect(dialog(page).locator("h2")).toHaveText("修改遊戲紀錄");
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toBeHidden();

    await currentPity.locator('[data-origin-mark="pity"]').click();
    await expect(dialog(page).locator("h2")).toHaveText("修改目前保底");
  });

  test("a 5★ changed to a 4★ loses its UP mark and its 36+", async ({ page }) => {
    await openRecords(page);
    await expect(row(page, "mock-4")).toHaveAttribute("data-rate-up-result", "up");
    await openDialog(page, { mode: "edit", recordId: "mock-4" });
    await dialog(page).locator('.item-cards button[data-item-id="1019"]').first().click();
    await page.locator('[data-agent-id="manual-submit"]').click();
    await expect(dialog(page)).toBeHidden();

    await expect(row(page, "mock-4")).toHaveAttribute("data-item-id", "1019");
    await expect(row(page, "mock-4")).not.toHaveAttribute("data-rate-up-result", "up");
    await expect(row(page, "mock-4").locator(".derived-chip")).toHaveCount(0);
    await expect(row(page, "mock-4").locator(".pulls-fill")).toHaveCount(0);
  });

  test("row actions save at once and undo from the toast", async ({ page }) => {
    await openRecords(page);

    await row(page, "mock-4").getByRole("button", { name: "隱藏 Sigrid" }).click();
    await expect(toast(page)).toContainText("已隱藏Sigrid");
    await expect(row(page, "mock-4")).toHaveClass(/is-hidden/);
    await toast(page).getByRole("button", { name: "復原" }).click();
    await expect(row(page, "mock-4")).not.toHaveClass(/is-hidden/);
    await expect(toast(page)).toHaveCount(0);

    await row(page, "mock-3").getByRole("button", { name: "取消隱藏 道具·Training Log" }).click();
    await expect(toast(page)).toContainText("已取消隱藏道具·Training Log");
    await expect(row(page, "mock-3")).not.toHaveClass(/is-hidden/);

    expect(await actionLabels(row(page, "m3"))).toEqual(["刪除", "修改"]);
    await row(page, "m3").getByRole("button", { name: "刪除 道具·Training Log" }).click();
    await expect(toast(page)).toContainText("已刪除道具·Training Log");
    await expect(toast(page).getByRole("button")).toHaveText(["復原", "同一次貼上的 1 筆也刪除"]);
    await expect(row(page, "m3")).toHaveCount(0);
    await toast(page).getByRole("button", { name: "復原" }).click();
    await expect(row(page, "m3")).toBeVisible();
    await expectMarked(page, "m3");

    await row(page, "m3").getByRole("button", { name: "刪除 道具·Training Log" }).click();
    await toast(page).getByRole("button", { name: "同一次貼上的 1 筆也刪除" }).click();
    await expect(toast(page)).toContainText("已刪除 2 筆");
    await expect(row(page, "m3")).toHaveCount(0);
    await expect(row(page, "m4")).toHaveCount(0);
    await toast(page).getByRole("button", { name: "復原" }).click();
    await expect(row(page, "m3")).toBeVisible();
    await expect(row(page, "m4")).toBeVisible();

    expect(await actionLabels(row(page, "mock-5"))).toEqual(["還原", "隱藏", "修改"]);
    await row(page, "mock-5").getByRole("button", { name: "還原 Golden Upgrade Core" }).click();
    await expect(toast(page)).toContainText("已還原Golden Upgrade Core");
    await expect(row(page, "mock-5").locator('[data-origin-mark="edited"]')).toHaveCount(0);
    await expect(row(page, "mock-5")).toContainText("2026-01-10 18:05:00");
    await toast(page).getByRole("button", { name: "復原" }).click();
    await expect(row(page, "mock-5").locator('[data-origin-mark="edited"]')).toBeVisible();

    const currentPity = page.locator('[data-row-kind="current_pity"][data-pool-kind="monopoly_limited"]');
    await currentPity.getByRole("button", { name: "改回自動 限定池" }).click();
    await expect(toast(page)).toContainText("目前保底已改回自動");
    await expect(currentPity.getByRole("button", { name: "改回自動 限定池" })).toHaveCount(0);
    await toast(page).getByRole("button", { name: "復原" }).click();
    await expect(currentPity).toContainText("5★ 12/90");
  });

  test("undoing a delete widens the filters, turns to the row's page and marks it", async ({ page }) => {
    await openRecords(page, "all");
    await page.locator(".pager select").nth(1).selectOption("5");
    await page.getByRole("button", { name: "下一頁" }).click();
    await row(page, "m1").getByRole("button", { name: "刪除 角色·Nanally" }).click();
    await expect(row(page, "m1")).toHaveCount(0);

    await page.locator('[data-record-pool-kind="fork_lottery"]').click();
    await chooseOrigin(page, "自己改的");
    await page.locator(".search-box input").fill("Rose");
    await expect(page.locator(".history-line[data-record-id]")).toHaveCount(1);
    await toast(page).getByRole("button", { name: "復原" }).click();

    await expect(page.locator('[data-record-pool-kind="all"]')).toHaveClass(/active/);
    await expect(page.locator(".search-box input")).toHaveValue("");
    await expect(page.locator(".pager-range")).toContainText("6-");
    await expectMarked(page, "m1");
  });

  test("saving from the dialog shows the saved row", async ({ page }) => {
    await openRecords(page, "fork_lottery");
    await openDialog(page, { mode: "edit", recordId: "mock-4" });
    await page.locator("#manual-pulls").fill("70");
    await page.locator('[data-agent-id="manual-submit"]').click();
    await expect(dialog(page)).toBeHidden();

    await expect(page.locator('[data-record-pool-kind="all"]')).toHaveClass(/active/);
    await expectMarked(page, "mock-4");
    await expect(row(page, "mock-4").locator(".five-progress-cell")).toHaveText("70自己填的");
  });

  test("saving the current pity keeps the pool filter and marks its row", async ({ page }) => {
    await openRecords(page);
    const currentPity = page.locator('[data-row-kind="current_pity"][data-pool-kind="monopoly_limited"]');
    await openDialog(page, { mode: "pity", poolKind: "monopoly_limited" });
    await page.locator("#manual-five").fill("20");
    await page.locator('[data-agent-id="manual-submit"]').click();
    await expect(dialog(page)).toBeHidden();

    await expect(page.locator('[data-record-pool-kind="monopoly_limited"]')).toHaveClass(/active/);
    await expect(currentPity).toHaveClass(/\bhot\b/);
    await expect(currentPity).toContainText("5★ 20/90");
  });

  test("dashboard shows - for unknown gift progress, 36+ and ? tiles, and no-detail pulls", async ({ page }) => {
    const limited = page.locator('.pool-strip [data-pool-kind="monopoly_limited"]');
    await expect(limited.locator(".pool-pity-line.rarity-4 strong")).toHaveText("-/10");
    await expect(page.locator(".summary-metric-card--four-progress .summary-metric-value")).toHaveText("-");

    const wall = page.locator('[data-agent-id="dashboard-latest-five-wall"]');
    const partial = wall.locator('.five-wall-item[data-pity-state="at_least"]');
    await expect(partial).toHaveJSProperty("tagName", "BUTTON");
    await expect(partial.locator(".five-wall-pity")).toHaveText("3+");
    await expect(partial.locator(".five-wall-pity")).toHaveClass(/partial/);
    await expect(wall.locator('.five-wall-item[data-pity-state="unknown"] .five-wall-pity')).toHaveText("?");
    await expect(wall.locator('.five-wall-item[data-pity-state="unknown"]')).toHaveJSProperty("tagName", "DIV");

    const noDetail = page.locator(".rarity-share-row.rarity-no-detail");
    await expect(noDetail).toContainText("沒有明細");
    // 63 before m2 and 11 missing from the current pity of 12.
    await expect(noDetail).toContainText("74 [92.5%]");

    await partial.click();
    await expect(page.locator('[role="dialog"]')).toBeVisible();
  });

  test("focused 5★ wall shows the least known state of the 5★ it spans", async ({ page }) => {
    await page.locator('.pool-strip [data-pool-kind="fork_lottery"]').click();
    const wall = page.locator('[data-agent-id="dashboard-latest-five-wall"]');
    const up = wall.locator('.five-wall-item[data-record-id="mock-2"] .five-wall-pity');
    await expect(wall.locator(".five-wall-item")).toHaveCount(1);
    await expect(up).toHaveText("31+");
    await expect(up).toHaveClass(/partial/);

    await wall.locator(".latest-item-toggle").click();
    await expect(wall.locator(".five-wall-item")).toHaveCount(2);
    await expect(up).toHaveText("30");
    await expect(up).not.toHaveClass(/partial/);
    await expect(wall.locator('.five-wall-item[data-record-id="mock-fork-off"] .five-wall-pity')).toHaveText("1+");
  });
});

test("empty profile offers update and add, filters keep the plain empty row", async ({ page }) => {
  await useScenario(page, "empty");
  await page.locator('[data-agent-id="nav-records"]').click();

  const empty = page.locator('[data-agent-id="records-empty"]');
  await expect(empty).toContainText("還沒有紀錄");
  await expect(empty.getByRole("button", { name: "更新資料" })).toHaveClass(/primary/);
  await expect(empty.getByRole("button", { name: "新增紀錄" })).toBeVisible();

  await page.locator(".search-box input").fill("x");
  await expect(empty).toHaveCount(0);
  await expect(page.locator(".record-table .empty-row")).toHaveText("目前篩選沒有符合紀錄。");

  await page.locator(".search-box input").fill("");
  await empty.getByRole("button", { name: "新增紀錄" }).click();
  await expect(page.locator('[role="dialog"]')).toBeVisible();
});

test("settings groups data actions into import, export and backup", async ({ page }) => {
  await page.goto("/");
  await page.locator('[data-agent-id="nav-settings"]').click();

  const groups = page.locator(".data-action-panel .data-group");
  await expect(groups).toHaveCount(3);
  await expect(page.getByRole("group", { name: "匯入" }).getByRole("button")).toHaveText(["選擇檔案或貼上"]);
  await expect(page.getByRole("group", { name: "匯出" }).getByRole("button")).toHaveText(["Public JSON", "CSV"]);
  await expect(page.getByRole("group", { name: "備份" }).getByRole("button")).toHaveText(["建立", "還原"]);
  await expect(page.locator(".data-action-panel button.primary")).toHaveCount(0);

  await page.locator('[data-agent-id="settings-import"]').click();
  await expect(page.locator('[role="dialog"]')).toBeVisible();
});

test("paired manual stays editable and deleting it keeps the game pull", async ({ page }) => {
  await useScenario(page, "empty");
  await expect(page.locator('[data-agent-id="nav-records"]')).toBeVisible();
  const report = await page.evaluate(async (path) => {
    const { api } = await import(path);
    const time = "2026-03-02 10:00:20";
    await api.userApply("default", {
      kind: "put_manual",
      record: { id: null, pool_kind: "monopoly_limited", occurrence_id: null, item_id: "1010", time, pulls: 40, roll_points: null, count: null, detail: false },
    }, "zh-Hant");
    const text = JSON.stringify({
      info: { schema: "nte-gacha-export", schema_version: "2.0" },
      nte: { list: [{ record_id: "a", record_type: "monopoly", pool_id: "CardPool_Character", time, item_id: "1010", count: 1, roll_points: 1, source_order: 0 }] },
    });
    return api.importData("default", { text }, "zh-Hant");
  }, "/src/api/index.ts");
  expect(report.manual_matched).toBe(1);
  await openRecords(page);
  const game = page.locator('.history-line[data-origin="game"]');
  await expect(game).toHaveCount(1);
  const paired = game.locator('[data-origin-mark="manual"]');
  await paired.click();
  await expect(page.locator("#manual-pulls")).toHaveValue("40");
  await page.locator('[data-agent-id="manual-close"]').click();
  await game.hover();
  await game.getByTitle("只刪除配對的手動紀錄").click();
  await expect(paired).toHaveCount(0);
  await expect(game).toHaveCount(1);
  await toast(page).getByRole("button").first().click();
  await expect(paired).toBeVisible();
  await expect(game).toHaveCount(1);
});
