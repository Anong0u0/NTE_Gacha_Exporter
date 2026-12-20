import { expect, test } from "@playwright/test";

test("native assets prefer the requested kind and fall back to the first match", async ({ page }) => {
  await page.goto("/");
  const image = page.locator(".banner-thumb-rail img").first();
  await expect(image).toBeVisible();

  const matches = await image.evaluate(async (el: HTMLImageElement, path) => {
    const { nativeApi }: typeof import("../../src/api/native") = await import(path);
    const icon = el.src + "#icon";
    const banner = el.src + "#banner";
    window.ipc = {
      postMessage(request) {
        const [id, command] = request.split("\n");
        if (command !== "asset_urls") throw new Error(command);
        window.__NTE_REPLY__(JSON.stringify([Number(id), true, [["ref", "icon", icon], ["ref", "banner", banner]]]));
      },
    };
    const resolve = await nativeApi.loadAssetResolver();
    return [resolve("ref", "banner") === banner, resolve("ref", "image") === icon, resolve("unknown", "icon")];
  }, "/src/api/native.ts");
  expect(matches).toEqual([true, true, undefined]);
});

test("returning to the dashboard paints the loaded chart with the rest of the view", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".rarity-pie canvas")).toBeVisible();
  await page.locator('[data-agent-id="nav-records"]').click();

  const painted = await page.locator('[data-agent-id="nav-dashboard"]').evaluate(async (button: HTMLButtonElement) => {
    button.click();
    await new Promise<number>((resolve) => requestAnimationFrame(resolve));
    const chart = document.querySelector<HTMLCanvasElement>(".rarity-pie canvas");
    return chart?.getContext("2d")?.getImageData(0, 0, chart.width, chart.height).data.some(Boolean);
  });
  expect(painted).toBe(true);
});

test("forced colors keep the interaction border visible on pool and banner buttons", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  await page.goto("/");
  await expect(page.locator(".rarity-pie canvas")).toBeVisible();

  for (const selector of [".banner-thumb-rail", ".pool-strip"]) {
    const button = page.locator(`${selector} button`).nth(1);
    const { x, y, width } = (await button.boundingBox())!;
    // Sample the top edge away from rounded corners and hover labels.
    const border = () => page.screenshot({
      animations: "disabled",
      clip: { x: x + 12, y, width: width - 24, height: 2 },
    });
    const idle = await border();
    await button.hover();
    expect(await border()).not.toEqual(idle);
    await button.click();
    await page.mouse.move(1, 1);
    await expect(button).toHaveAttribute("aria-pressed", "true");
    expect(await border()).not.toEqual(idle);
  }
});

test("the progress bar settles at the displayed pity after switching pools mid-animation", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("nte.mockScenario", "latest-five-cost-distance"));
  await page.goto("/");
  const card = page.locator(".summary-metric-card--five-pity");
  const value = card.locator(".summary-metric-value");
  const fill = card.locator(".summary-metric-progress span:visible");
  await expect(value).toBeVisible();

  for (const pool of ["fork_lottery", "monopoly_limited", "fork_lottery"]) {
    await page.locator(`.pool-strip [data-pool-kind="${pool}"]`).press("Enter");
  }

  await expect(value).toHaveText("12/60");
  await expect.poll(() => fill.evaluate((bar) =>
    bar.getBoundingClientRect().width / bar.parentElement!.getBoundingClientRect().width,
  )).toBeCloseTo(12 / 60, 3);
});

test("Space prepares the pool or banner on keydown and selects it only on release", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".rarity-pie canvas")).toBeVisible();

  const reads = await page.evaluateHandle(async (path) => {
    const { api }: typeof import("../../src/api") = await import(path);
    const load = api.dashboardScopeDetail;
    let count = 0;
    api.dashboardScopeDetail = (...args) => {
      count++;
      return load(...args);
    };
    return () => count;
  }, "/src/api/index.ts");

  const readCount = () => reads.evaluate((count) => count());
  for (const [index, selector] of [".banner-thumb-rail", ".pool-strip"].entries()) {
    const button = page.locator(`${selector} button`).nth(1);
    await button.focus();
    expect(await readCount()).toBe(index);
    await page.keyboard.down("Space");
    expect(await readCount()).toBe(index + 1);
    await expect(button).toHaveAttribute("aria-pressed", "false");
    await page.keyboard.up("Space");
    await expect(button).toHaveAttribute("aria-pressed", "true");
    expect(await readCount()).toBe(index + 1);
  }
});
