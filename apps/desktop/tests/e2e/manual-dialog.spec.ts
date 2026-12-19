import { expect, test, type Page } from "@playwright/test";

import type { UserData } from "../../src/api/types/user";

const dialog = (page: Page) => page.locator('[data-agent-id="manual-dialog"]');
const card = (page: Page, occurrence: string) => dialog(page).locator(`.item-cards button[data-occurrence-id="${occurrence}"]`);
const item = (page: Page, itemId: string) => dialog(page).locator(`.item-cards button[data-item-id="${itemId}"]`).first();
const submit = (page: Page) => page.locator('[data-agent-id="manual-submit"]');
const toast = (page: Page) => page.locator('[data-agent-id="app-toast"]');

function userData(page: Page) {
  return page.evaluate((path) => import(path).then(async ({ api }) => (await api.userCatalog("default")).user), "/src/api/index.ts") as Promise<UserData>;
}

async function openAdd(page: Page) {
  await page.locator('[data-agent-id="nav-records"]').click();
  await page.locator('[data-agent-id="records-add"]').click();
  await expect(dialog(page).locator(".item-cards button").first()).toBeVisible();
}

function openDialog(page: Page, target: object) {
  return page.evaluate(([path, target]) => import(path as string).then((m) => m.openManualDialog(target)), ["/src/app/manualDialog.ts", target] as const);
}

async function trackFocus(page: Page) {
  await page.evaluate((path) => import(path).then(({ recordFocus }) => {
    const shown: unknown[] = [];
    (window as unknown as { shownRecords: unknown[] }).shownRecords = shown;
    const value = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(recordFocus), "value")!;
    Object.defineProperty(recordFocus, "value", {
      configurable: true,
      get() { return value.get!.call(this); },
      set(next) { if (next) shown.push({ ...next }); value.set!.call(this, next); },
    });
  }), "/src/app/recordFocus.ts");
  return () => page.evaluate(() => (window as unknown as { shownRecords: unknown[] }).shownRecords);
}

async function setTime(page: Page, value: string) {
  await page.locator("#manual-when").fill(value);
  await page.locator("#manual-when").press("Tab");
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => window.localStorage.setItem("nte.mockScenario", "default"));
  await page.goto("/");
});

test("adds a 5★ with pulls and a 5★ with only a date", async ({ page }) => {
  const shown = await trackFocus(page);
  await openAdd(page);
  const years = dialog(page).locator(".manual-years");
  await expect(years.locator('[data-year="2026"]')).toHaveClass(/active/);
  await years.locator('[data-year="2025"]').click();
  await expect(years.locator('[data-year="2025"]')).toHaveClass(/active/);
  await expect(years.locator('[data-year="2026"]')).not.toHaveClass(/active/);

  await card(page, "Lottery_AnHunQu@2025-05").click();
  await expect(card(page, "Lottery_AnHunQu@2025-05")).toHaveAttribute("aria-pressed", "true");
  await page.locator("#manual-pulls").fill("64");
  await expect(page.locator('[data-agent-id="manual-timeline"] .tl.me')).toContainText("64");
  await submit(page).click();
  await expect(toast(page)).toContainText("已新增安魂曲 64 抽");
  await expect(page.locator('[data-agent-id="manual-timeline"] .tl.last')).toContainText("剛新增");

  await card(page, "Lottery_Nanali@2025-04").click();
  await setTime(page, "4/30");
  await expect(page.locator("#manual-when")).toHaveValue("2025-04-30");
  await submit(page).click();
  await expect(toast(page)).toContainText("已新增娜娜莉");
  await expect(dialog(page)).toBeVisible();
  await card(page, "Lottery_Nanali@2025-04").click();
  await expect(page.locator("#manual-when")).toHaveValue("2025-04-30");
  await card(page, "Lottery_Xun@2025-05").click();
  await expect(page.locator("#manual-when")).toHaveValue("");
  const manual = (await userData(page)).manual;
  expect(await shown()).toEqual(manual.map(({ id }) => ({ id, poolKind: "monopoly_limited" })));
  expect(manual.map(({ occurrence_id, pulls, time }) => ({ occurrence_id, pulls, time }))).toEqual([
    { occurrence_id: "Lottery_AnHunQu@2025-05", pulls: 64, time: null },
    { occurrence_id: "Lottery_Nanali@2025-04", pulls: null, time: "2025-04-30" },
  ]);
});

test("a 4★ needs a time, and the jump buttons mark the section", async ({ page }) => {
  await openAdd(page);
  const jump = dialog(page).locator(".manual-jump");
  await jump.locator('[data-jump="4"]').click();
  await expect(jump.locator('[data-jump="4"]')).toHaveClass(/active/);
  await expect(jump.locator('[data-jump="5"]')).not.toHaveClass(/active/);
  const green = await dialog(page).locator(".manual-tabs button.active").evaluate((element) => getComputedStyle(element).backgroundColor);
  await expect(jump.locator('[data-jump="4"]')).toHaveCSS("background-color", green);
  await dialog(page).locator('.manual-years [data-year="2025"]').click();
  await expect(jump.locator('[data-jump="5"]')).toHaveClass(/active/);
  await dialog(page).locator('.manual-years [data-year="2026"]').click();
  await jump.locator('[data-jump="4"]').click();

  await item(page, "1019").click();
  await expect(dialog(page).locator('label[for="manual-when"]')).toContainText("必填");
  await expect(submit(page)).toBeDisabled();
  await setTime(page, "2026-01-05 19:02");
  await expect(submit(page)).toBeEnabled();
  await submit(page).click();
  await expect(toast(page)).toContainText("已新增薄荷");
  expect((await userData(page)).manual.at(-1)).toMatchObject({ item_id: "1019", time: "2026-01-05 19:02:00" });
});

test("a date without a year gets the year of the chosen period, or the latest past one", async ({ page }) => {
  const years = await page.evaluate((path) => import(path).then(({ withYear }) => [
    withYear("4/30 21:14", "2027-06-01", "2026-04-23", "2026-05-13"),
    withYear("1月2日", "2027-06-01", "2026-12-20", "2027-01-10"),
    withYear("4/30", "2027-06-01"),
    withYear("12-31", "2027-06-01"),
    withYear("2026-04-30", "2027-06-01"),
  ]), "/src/components/manual/manualText.ts");
  expect(years).toEqual(["2026/4/30 21:14", "2027/1月2日", "2027/4/30", "2026/12-31", "2026-04-30"]);
});

test("a time inside the rerun switches to the rerun", async ({ page }) => {
  await openAdd(page);
  await dialog(page).locator('.manual-years [data-year="2025"]').click();
  await card(page, "Lottery_Sigrid@2025-09").click();
  await setTime(page, "2026-01-05 12:00");
  await expect(card(page, "limited_mock@2026-01")).toHaveAttribute("aria-pressed", "true");
  await expect(dialog(page).locator('.manual-years [data-year="2026"]')).toHaveClass(/active/);
});

test("edits a game record, then the current pity", async ({ page }) => {
  await openAdd(page);
  await card(page, "limited_mock@2026-01").click();
  await expect(dialog(page).locator("h2")).toHaveText("修改遊戲紀錄");
  await expect(page.locator("#manual-pulls")).toHaveAttribute("placeholder", "2+");
  await page.locator("#manual-pulls").fill("70");
  await expect(page.locator('[data-agent-id="manual-total"]')).toHaveAttribute("data-to", "71");
  await submit(page).click();
  await expect(toast(page)).toContainText("已儲存Sigrid");

  await page.locator('[data-agent-id="manual-pity-edit"]').click();
  await expect(dialog(page).locator("h2")).toHaveText("修改目前保底");
  await expect(page.locator("#manual-five")).toHaveValue("");
  await expect(page.locator("#manual-five")).toHaveAttribute("placeholder", "自動 1");
  await page.locator("#manual-five").fill("12");
  await submit(page).click();
  await expect(toast(page)).toContainText("已儲存");

  const data = await userData(page);
  expect(data.five_pulls).toEqual({ "mock-4": 70 });
  expect(data.current_pity.monopoly_limited).toEqual({ five: 12, four: null });
});

test("hides a game record from the dialog", async ({ page }) => {
  await openAdd(page);
  await card(page, "limited_mock@2026-01").click();
  await page.locator('[data-agent-id="manual-hide"]').click();
  await expect(dialog(page)).toBeHidden();
  await expect(toast(page)).toContainText("已隱藏Sigrid");
  expect((await userData(page)).hidden).toEqual(["mock-4"]);
});

test("a row edit shows the saved row on the records page, except a 36+ filled in from the overview", async ({ page }) => {
  const shown = await trackFocus(page);
  await openDialog(page, { mode: "edit", recordId: "mock-4" });
  await page.locator("#manual-pulls").fill("70");
  await submit(page).click();
  await expect(dialog(page)).toBeHidden();
  expect(await shown()).toEqual([]);

  await page.locator('[data-agent-id="nav-records"]').click();
  await openDialog(page, { mode: "edit", recordId: "mock-4" });
  await page.locator("#manual-pulls").fill("71");
  await submit(page).click();
  await expect(dialog(page)).toBeHidden();
  expect(await shown()).toEqual([{ id: "mock-4", poolKind: "monopoly_limited" }]);
});

test("deleting an entry names the item as stored, not as picked in the form", async ({ page }) => {
  await openAdd(page);
  await dialog(page).locator('.manual-jump [data-jump="4"]').click();
  await item(page, "1019").click();
  await setTime(page, "2026-01-05 19:02");
  await submit(page).click();
  await expect(toast(page)).toContainText("已新增薄荷");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();

  await openDialog(page, { mode: "edit", recordId: (await userData(page)).manual[0].id });
  await item(page, "1020").click();
  await page.locator('[data-agent-id="manual-delete"]').click();
  await expect(toast(page)).toContainText("已刪除薄荷");
  expect((await userData(page)).manual).toEqual([]);
});

test("the pool stays when coming back from the import tab", async ({ page }) => {
  await openAdd(page);
  await dialog(page).locator('[data-pool-kind="fork_lottery"]').click();
  await page.locator('[data-agent-id="manual-tab-many"]').click();
  await page.locator('[data-agent-id="manual-tab-one"]').click();
  await expect(dialog(page).locator('[data-pool-kind="fork_lottery"]')).toHaveClass(/active/);
});

test("a failed save shows at the bottom of the dialog", async ({ page }) => {
  await openAdd(page);
  await page.evaluate((path) => import(path).then(({ api }) => {
    api.userApply = async () => {
      throw new Error("disk full");
    };
  }), "/src/api/index.ts");
  await dialog(page).locator('.manual-jump [data-jump="4"]').click();
  await item(page, "1019").click();
  await setTime(page, "2026-01-05 19:02");
  await submit(page).click();
  await expect(toast(page)).toHaveText("未儲存：disk full");
  await expect(dialog(page)).toBeVisible();
});

test("adds in a row and undoes the last one from the toast", async ({ page }) => {
  await openAdd(page);
  await dialog(page).locator('.manual-jump [data-jump="4"]').click();
  await item(page, "1019").click();
  await setTime(page, "2026-01-05 19:02");
  await submit(page).click();
  await expect(toast(page)).toContainText("已新增薄荷");
  await expect(page.locator("#manual-when")).toHaveValue("2026-01-05 19:02");

  await item(page, "1020").click();
  await expect(page.locator('[data-agent-id="manual-timeline"] .tl.last')).toContainText("薄荷");
  await expect(page.locator('[data-agent-id="manual-timeline"] .tl.me')).toContainText("哈尼婭");
  await submit(page).click();
  await expect(toast(page)).toContainText("已新增哈尼婭");
  expect((await userData(page)).manual).toHaveLength(2);

  await toast(page).getByRole("button", { name: "復原" }).click();
  await expect(page.locator('[data-agent-id="topbar-status"]')).toHaveText("已復原");
  expect((await userData(page)).manual.map((record) => record.item_id)).toEqual(["1019"]);
  await expect(dialog(page)).toBeVisible();
});

test("closing with unsaved input can be undone", async ({ page }) => {
  await openAdd(page);
  await dialog(page).locator('.manual-jump [data-jump="4"]').click();
  await item(page, "1019").click();
  await setTime(page, "2026-01-05 19:02");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();
  await expect(toast(page)).toContainText("沒有新增薄荷");

  await toast(page).getByRole("button", { name: "復原" }).click();
  await expect(item(page, "1019")).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("#manual-when")).toHaveValue("2026-01-05 19:02");
});

const sample = [
  "獲得時間\t卡池類型\t卡池\t道具名稱\t數量\t投擲點數",
  "2026-01-09 21:40:00\t限定棋盤\tSigrid\t角色·Sigrid\t1\t3",
  "2026-01-08 19:22:00\t限定棋盤\tSigrid\t道具·Training Log\t1\t2",
  "2026-01-07 20:00:12\t限定棋盤\tSigrid\t角色·哈尼亞\t1\t4",
  "2026-01-07 20:00:12\t限定棋盤\tSigrid\t弧盤·小心頭項\t1\t1",
  "2026-01-07 20:00:12\t限定棋盤\tSigrid\t弧盤·危險遊戲\t1\t集點贈禮",
  "2026-01-06 21:15:40\t限定棋盤\tSigrid\t角色·薄荷\t1\t5",
].join("\n");

test("imports pasted rows after fixing typos", async ({ page }) => {
  const shown = await trackFocus(page);
  await page.locator('[data-agent-id="nav-settings"]').click();
  await page.locator('[data-agent-id="settings-import"]').click();
  await expect(page.locator('[data-agent-id="manual-tab-many"]')).toHaveClass(/active/);
  await expect(page.locator("#manual-paste")).toBeFocused();
  await page.locator("#manual-paste").fill(sample);
  await page.locator('[data-agent-id="manual-import-next"]').click();

  const rows = page.locator('[data-agent-id="manual-import-rows"] .record-line');
  await expect(rows).toHaveCount(6);
  await expect(page.locator('[data-agent-id="manual-import-rows"] .record-line[data-status="check"]')).toHaveCount(2);
  await expect(page.locator('[data-agent-id="manual-import-rows"] .record-line[data-status="have"]')).toHaveCount(2);

  const typo = page.locator('[data-agent-id="manual-import-rows"] .record-line[data-status="check"]');
  await typo.filter({ hasText: "哈尼亞" }).getByRole("button", { name: "改成「角色·哈尼婭」" }).click();
  await typo.filter({ hasText: "小心頭項" }).getByRole("button", { name: "改成「弧盤·小心頭頂」" }).click();
  await expect(page.locator('[data-agent-id="manual-import-rows"] .record-line[data-status="check"]')).toHaveCount(0);
  await expect(page.locator('[data-agent-id="manual-import-join"]')).toHaveText("加入 4 筆");

  await page.locator('[data-agent-id="manual-import-join"]').click();
  await expect(toast(page)).toContainText("已加入 4 筆");
  await expect(dialog(page)).toBeHidden();
  const manual = (await userData(page)).manual;
  expect(await shown()).toEqual([{ id: manual.at(-1)!.id, poolKind: "monopoly_limited" }]);
  const added = manual.map((record) => [record.item_id, record.roll_points]);
  expect(added).toEqual(
    expect.arrayContaining([["1020", 4], ["fork_Kite", 1], ["fork_dustbin", 0], ["1019", 5]]),
  );

  const mint = (await userData(page)).manual.find((record) => record.item_id === "1019")!;
  await page.evaluate(([path, id]) => import(path).then((m) => m.openManualDialog({ mode: "edit", recordId: id })), ["/src/app/manualDialog.ts", mint.id]);
  await expect(item(page, "1019")).toHaveAttribute("aria-pressed", "true");
  await page.locator("#manual-points").fill("6");
  await submit(page).click();
  await expect(dialog(page)).toBeHidden();
  expect((await userData(page)).manual.find((record) => record.id === mint.id)).toMatchObject({ occurrence_id: mint.occurrence_id, roll_points: 6 });
  expect(mint.occurrence_id).toBe("limited_mock@2026-01");
});

const rows = (page: Page) => page.locator('[data-agent-id="manual-import-rows"] .record-line');

test("import leaves out future times and hidden rows, names Slumberland, and holds back what saving refuses", async ({ page }, testInfo) => {
  await openDialog(page, { mode: "import" });
  await page.locator("#manual-paste").fill([
    "獲得時間\t卡池類型\t道具名稱\t數量\t投擲點數\t來源",
    "2026-03-25 12:00:00\t限定棋盤\t角色·薄荷\t1\t3\tgame",
    "2026-01-06 21:15:40\t限定棋盤\t道具·迷迭棋子\t30\t沉眠地\tgame",
    "2026-01-06 21:15:40\t限定棋盤\t弧盤·笑口常開\t1\t2\thidden",
    "2026-01-05 19:02:33\t限定棋盤\t弧盤·「我們。」\t1\t1\tgame",
  ].join("\n"));
  await page.locator('[data-agent-id="manual-import-next"]').click();
  await expect(rows(page).filter({ hasText: "薄荷" })).toHaveAttribute("data-status", "check");
  await expect(rows(page).filter({ hasText: "薄荷" })).toContainText("只限填 2025/4/23~2026/3/20");
  await expect(rows(page).filter({ hasText: "迷迭棋子" })).toContainText("迷迭棋子 x30 (沉眠地)");
  await expect(rows(page).filter({ hasText: "笑口常開" })).toHaveAttribute("data-status", "skip");
  await expect(rows(page).filter({ hasText: "笑口常開" })).toContainText("笑口常開 (已隱藏)");
  await page.locator('[data-agent-id="manual-import-join"]').click();
  await expect(toast(page)).toContainText("已加入 2 筆");
  const added = (await userData(page)).manual;
  expect(added.map((record) => record.roll_points).sort()).toEqual([1, 4294967295]);
  expect(added[0].batch).toBeTruthy();
  expect(added[1].batch).toBe(added[0].batch);

  await openDialog(page, { mode: "import" });
  await page.locator("#manual-paste").fill("道具\t抽數\n安魂曲\t64\n潯\t710");
  await page.locator('[data-agent-id="manual-import-next"]').click();
  const refused = rows(page).filter({ hasText: "潯" });
  await expect(refused).toHaveAttribute("data-status", "check");
  await expect(refused).toContainText("只限填 1~90");
  await expect(rows(page).filter({ hasText: "安魂曲" })).toHaveAttribute("data-status", "new");
  await page.screenshot({ path: testInfo.outputPath("manual-import-1280x720.png"), animations: "disabled" });
  await refused.locator("[data-skip]").click();
  await expect(refused).toHaveAttribute("data-status", "skip");
  await page.locator('[data-agent-id="manual-import-join"]').click();
  await expect(toast(page)).toContainText("已加入 1 筆");
  expect((await userData(page)).manual.at(-1)).toMatchObject({ item_id: "1004", occurrence_id: null, pulls: 64 });
});

test("imports a UTF-16 table selected from the browser", async ({ page }) => {
  await openDialog(page, { mode: "import" });
  const choose = page.waitForEvent("filechooser");
  await page.locator('[data-agent-id="manual-import-file"]').click();
  await (await choose).setFiles({
    name: "records.tsv", mimeType: "text/tab-separated-values",
    buffer: Buffer.from("\uFEFF獲得時間\t卡池類型\t道具名稱\n2026-01-05 19:02:00\t限定棋盤\t角色·薄荷", "utf16le"),
  });
  await expect(rows(page).filter({ hasText: "薄荷" })).toHaveAttribute("data-status", "new");
  await page.locator('[data-agent-id="manual-import-join"]').click();
  await expect(toast(page)).toContainText("已加入 1 筆");
  expect((await userData(page)).manual.at(-1)).toMatchObject({ item_id: "1019", time: "2026-01-05 19:02:00" });
});

test("pasted Public JSON is imported at once instead of read as a table", async ({ page }) => {
  await openDialog(page, { mode: "import" });
  await page.locator("#manual-paste").fill('{"info":{"schema":"nte-gacha-export","schema_version":"2.2"},"nte":{"list":[]}}');
  await page.locator('[data-agent-id="manual-import-next"]').click();
  await expect(dialog(page)).toBeHidden();
  await expect(page.locator('[data-agent-id="topbar-status"]')).toHaveText("匯入完成");
});

test("a row that replaces an own entry says so", async ({ page }) => {
  await page.evaluate((path) => import(path).then(({ api }) => api.userApply("default", {
    kind: "put_manual",
    record: { id: null, pool_kind: "monopoly_limited", occurrence_id: null, item_id: "1019", time: "2026-01-05", pulls: null, roll_points: null, count: null, detail: false },
  })), "/src/api/index.ts");
  await openDialog(page, { mode: "import" });
  await page.locator("#manual-paste").fill("獲得時間\t卡池類型\t道具名稱\n2026-01-05 19:02:00\t限定棋盤\t角色·薄荷");
  await page.locator('[data-agent-id="manual-import-next"]').click();
  await expect(rows(page)).toContainText("角色·薄荷 (換掉自己加的)");
});

test("a table where every row needs a check still shows the time column", async ({ page }) => {
  await openDialog(page, { mode: "import" });
  await page.locator("#manual-paste").fill("獲得時間\t道具名稱\n2026-01-05 19:02:00\t完全不存在");
  await page.locator('[data-agent-id="manual-import-next"]').click();
  await expect(page.locator('[data-agent-id="manual-import-rows"] .record-header')).toContainText("時間");
});

test("errors inside the dialog show on the dialog", async ({ page }) => {
  await openDialog(page, { mode: "import" });
  await page.evaluate((path) => import(path).then(({ api }) => {
    for (const name of ["importData", "tableImportPreview", "userPreview"]) api[name] = async () => {
      throw new Error(`${name} failed`);
    };
  }), "/src/api/index.ts");
  await page.locator("#manual-paste").fill("{}");
  await page.locator('[data-agent-id="manual-import-next"]').click();
  await expect(toast(page)).toHaveText("importData failed");
  await page.evaluate((path) => import(path).then(({ api }) => {
    api.importData = async () => null;
  }), "/src/api/index.ts");
  await page.locator('[data-agent-id="manual-import-next"]').click();
  await expect(toast(page)).toHaveText("tableImportPreview failed");
  await page.locator('[data-agent-id="manual-tab-one"]').click();
  await expect(toast(page)).toHaveText("userPreview failed");
});

test("an edited game record still matches one row with its values from before the edit", async ({ page }) => {
  await page.evaluate((path) => import(path).then(({ api }) =>
    api.userApply("default", { kind: "edit_game", record_id: "mock-3", item_id: null, time: "2026-01-08 19:30:00", five_pulls: null })), "/src/api/index.ts");
  await openDialog(page, { mode: "import" });
  const line = "2026-01-08 19:22:00\t限定棋盤\t道具·Training Log\t1\t2";
  await page.locator("#manual-paste").fill(["獲得時間\t卡池類型\t道具名稱\t數量\t投擲點數", line, line].join("\n"));
  await page.locator('[data-agent-id="manual-import-next"]').click();
  await expect(page.locator('[data-agent-id="manual-import-rows"] .record-line[data-status="have"]')).toHaveCount(1);
  await expect(page.locator('[data-agent-id="manual-import-rows"] .record-line:not([data-status="have"])')).toHaveCount(1);
});

for (const [width, height] of [[1440, 900], [1280, 720]]) {
  test(`fits ${width}×${height} with both columns filled`, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height });
    await openAdd(page);
    await card(page, "limited_mock@2026-01").click();
    await expect(page.locator('[data-agent-id="manual-timeline"] .tl.me')).toBeVisible();

    const layout = await dialog(page).evaluate((root) => {
      const box = root.getBoundingClientRect();
      const outside = [...root.querySelectorAll<HTMLElement>("*")]
        .filter((element) => element.getClientRects().length > 0 && getComputedStyle(element).opacity !== "0")
        .filter((element) => {
          const rect = element.getBoundingClientRect();
          return rect.left < box.left - 0.5 || rect.right > box.right + 0.5;
        })
        .map((element) => element.className || element.tagName);
      const scrollsSideways = [".manual-body", ".item-grid", ".manual-side", ".manual-timeline", ".update-dialog-actions"].filter((selector) => {
        const element = root.querySelector(selector)!;
        return element.scrollWidth > element.clientWidth + 1;
      });
      const gap = (selector: string) => {
        const column = root.querySelector<HTMLElement>(selector)!;
        const style = getComputedStyle(column);
        const bottom = column.getBoundingClientRect().bottom - parseFloat(style.paddingBottom) - parseFloat(style.borderBottomWidth);
        return Math.round(bottom - Math.max(...[...column.children].map((child) => child.getBoundingClientRect().bottom)));
      };
      return {
        inView: box.top >= 0 && box.left >= 0 && box.bottom <= innerHeight && box.right <= innerWidth,
        outside,
        scrollsSideways,
        gaps: { pick: gap(".manual-pick"), side: gap(".manual-side"), timeline: gap(".manual-timeline") },
      };
    });
    await page.screenshot({ path: testInfo.outputPath(`manual-${width}x${height}.png`), animations: "disabled" });
    expect(layout).toEqual({ inView: true, outside: [], scrollsSideways: [], gaps: { pick: 0, side: 0, timeline: 0 } });
  });
}
