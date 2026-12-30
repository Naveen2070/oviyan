// Legend toggling in a real browser. Colours are the palette (series 0 #2C5282, series 1 #D9621E, core layout/mod.rs).
import { expect, test, type Locator, type Page } from "@playwright/test";

type Opts = Record<string, unknown>;
declare const window: Window & { __create(box: HTMLElement, o: Opts): { ready: Promise<void> }; __errors: string[]; __events: Record<string, string[][]> };

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/chart.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

const wave = (add: number) => Array.from({ length: 40 }, (_, i) => 20 + add + 10 * Math.sin(i / 5));

/** A 520x240 chart in a new box under `id` that records its hidden-set events; waits for its first picture. */
async function make(page: Page, id: string, options: Opts) {
  await page.evaluate(
    async ([id, options]) => {
      const box = document.createElement("div");
      box.id = id;
      box.style.cssText = "width:520px;height:240px";
      document.body.append(box);
      const events: string[][] = ((window.__events ??= {})[id] = []);
      const h = window.__create(box, { ...options, width: 520, height: 240, onHiddenSeriesChange: (keys: string[]) => events.push(keys) });
      await h.ready;
      for (let i = 0; i < 6; i++) await new Promise(requestAnimationFrame);
    },
    [id, options] as const,
  );
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
}

const two = [
  { type: "line", id: "a", name: "Alpha", y: wave(0) },
  { type: "line", id: "b", name: "Beta", y: wave(10) },
];

/** How many pixels of the plot canvas are near `rgb`. */
const near = (page: Page, id: string, rgb: number[]) =>
  page.evaluate(
    ([id, rgb]) => {
      const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
      const data = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data;
      let n = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i + 3] > 200 && rgb!.every((v, c) => Math.abs(data[i + c]! - v) <= 40)) n++;
      return n;
    },
    [id, rgb] as const,
  );
const BLUE = [0x2c, 0x52, 0x82];
const ORANGE = [0xd9, 0x62, 0x1e];

const entries = (page: Page, id: string): Locator => page.locator(`#${id} [aria-label=legend] button:not([aria-label^="Scroll legend"])`);
const events = (page: Page, id: string) => page.evaluate((id) => window.__events[id], id);

test("a click on an entry removes its series from the plot and dims the entry", async ({ page }) => {
  await make(page, "t1", { series: two });
  expect(await near(page, "t1", BLUE)).toBeGreaterThan(50);
  expect(await near(page, "t1", ORANGE)).toBeGreaterThan(50);
  const legendBefore = await page.locator("#t1 [aria-label=legend] canvas").evaluate((c: HTMLCanvasElement) => c.toDataURL());
  await entries(page, "t1").nth(1).click();
  await expect(entries(page, "t1").nth(1)).toHaveAttribute("aria-pressed", "false");
  await expect.poll(() => near(page, "t1", ORANGE)).toBe(0);
  expect(await near(page, "t1", BLUE)).toBeGreaterThan(50);
  const legendAfter = await page.locator("#t1 [aria-label=legend] canvas").evaluate((c: HTMLCanvasElement) => c.toDataURL());
  expect(legendAfter).not.toBe(legendBefore); // the entry is dimmed
  expect(await events(page, "t1")).toEqual([["b"]]);
  await entries(page, "t1").nth(1).click();
  await expect.poll(() => near(page, "t1", ORANGE)).toBeGreaterThan(50);
  expect(await events(page, "t1")).toEqual([["b"], []]);
});

test("Space toggles and Shift plus Enter shows only that series", async ({ page }) => {
  await make(page, "t2", { series: [...two, { type: "line", id: "c", name: "Gamma", y: wave(20) }] });
  await entries(page, "t2").nth(1).focus();
  await page.keyboard.press("Space");
  expect(await events(page, "t2")).toEqual([["b"]]);
  await entries(page, "t2").nth(2).focus();
  await page.keyboard.press("Shift+Enter");
  await expect(entries(page, "t2").nth(0)).toHaveAttribute("aria-pressed", "false");
  await expect(entries(page, "t2").nth(1)).toHaveAttribute("aria-pressed", "false");
  await expect(entries(page, "t2").nth(2)).toHaveAttribute("aria-pressed", "true");
  expect(await events(page, "t2")).toEqual([["b"], ["a", "b"]]);
  // the same click on the one shown series shows all again
  await page.keyboard.press("Shift+Enter");
  await expect(entries(page, "t2").nth(0)).toHaveAttribute("aria-pressed", "true");
});

test("the last shown entry is disabled and cannot be hidden; the canvas is hidden from readers; labels carry the unit", async ({ page }) => {
  await make(page, "t3", {
    series: [
      { type: "line", id: "a", name: "Volts", y: wave(0) },
      { type: "line", id: "b", name: "Amps", yAxis: 1, y: wave(10) },
    ],
    yAxis: [{ unit: "V" }, { unit: "A" }],
    defaultHiddenSeries: ["b"],
  });
  await expect(entries(page, "t3").nth(0)).toHaveAttribute("aria-disabled", "true");
  await expect(entries(page, "t3").nth(0)).toHaveAttribute("aria-label", "Volts (V)");
  await expect(page.locator("#t3 [aria-label=legend] canvas")).toHaveAttribute("aria-hidden", "true");
  await entries(page, "t3").nth(0).click({ force: true }); // aria-disabled: Playwright would wait for it to enable
  await expect(entries(page, "t3").nth(0)).toHaveAttribute("aria-pressed", "true");
  expect(await events(page, "t3")).toEqual([]);
});

test("a frame keeps the same buttons, and so the focus", async ({ page }) => {
  await make(page, "t4", { series: two });
  await entries(page, "t4").nth(0).focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(100);
  await expect(entries(page, "t4").nth(0)).toBeFocused();
});

test("with legend.toggle off there are no buttons and no pointer cursor", async ({ page }) => {
  await make(page, "t5", { series: two, legend: { toggle: false } });
  await expect(entries(page, "t5")).toHaveCount(0);
  await expect(page.locator("#t5 [aria-label=legend] canvas")).not.toHaveAttribute("aria-hidden", "true");
  expect(await page.locator("#t5 [aria-label=legend] canvas").evaluate((c) => getComputedStyle(c).cursor)).not.toBe("pointer");
});

test("a scrolled 32-series legend hits the right item, and every focused entry is inside the view", async ({ page }) => {
  const series = Array.from({ length: 32 }, (_, i) => ({ type: "line", id: `s${i}`, name: `Sensor ${i + 1}`, y: wave(i) }));
  await make(page, "t6", { series });
  await expect(entries(page, "t6")).toHaveCount(32);
  const down = page.locator('#t6 [aria-label="Scroll legend down"]');
  await down.click();
  await page.waitForTimeout(400);
  const view = page.locator("#t6 [aria-label=legend] > div");
  const top = await view.evaluate((e) => e.scrollTop);
  expect(top).toBeGreaterThan(0);
  const target = entries(page, "t6").nth(20);
  await target.scrollIntoViewIfNeeded();
  await target.click();
  expect(await events(page, "t6")).toEqual([["s20"]]);
  // Tab to an entry far down: it stays fully inside the scroll view
  await entries(page, "t6").nth(31).focus();
  const inside = await page.evaluate(() => {
    const view = document.querySelector("#t6 [aria-label=legend] > div")!.getBoundingClientRect();
    const b = document.activeElement!.getBoundingClientRect();
    return b.top >= view.top - 1 && b.bottom <= view.bottom + 1;
  });
  expect(inside).toBe(true);
});

test.describe("touch", () => {
  test.use({ hasTouch: true });

  test("a swipe over the legend scrolls it and does not toggle; a tap on an entry does", async ({ page }) => {
    const series = Array.from({ length: 32 }, (_, i) => ({ type: "line", id: `s${i}`, name: `Sensor ${i + 1}`, y: wave(i) }));
    await make(page, "t8", { series });
    const view = page.locator("#t8 [aria-label=legend] > div");
    await view.scrollIntoViewIfNeeded();
    const box = (await view.boundingBox())!;
    const x = box.x + box.width / 2;
    const cdp = await page.context().newCDPSession(page);
    const touch = (type: "touchStart" | "touchMove" | "touchEnd", y: number) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y }] });
    // a finger starts on an entry and drags up 60 px in small paced steps, well past the tap slop
    const startY = box.y + box.height - 12;
    await touch("touchStart", startY);
    for (let d = 4; d <= 60; d += 4) {
      await page.waitForTimeout(16);
      await touch("touchMove", startY - d);
    }
    await touch("touchEnd", startY - 60);
    await expect.poll(() => view.evaluate((e) => e.scrollTop)).toBeGreaterThan(0);
    expect(await events(page, "t8")).toEqual([]);
    // a tap on the first visible entry toggles it
    await view.evaluate((e) => (e.scrollTop = 0));
    const first = (await entries(page, "t8").nth(0).boundingBox())!;
    const at = { x: first.x + first.width / 2, y: first.y + first.height / 2 };
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [at] });
    await page.waitForTimeout(30);
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await expect.poll(() => events(page, "t8")).toEqual([["s0"]]);
  });
});

test("a name with markup is shown as text", async ({ page }) => {
  const name = "<img src=x onerror=window.__hit=1>";
  await make(page, "t7", { series: [{ type: "line", id: "a<b", name, y: wave(0) }, { type: "line", y: wave(5) }] });
  await expect(entries(page, "t7").nth(0)).toHaveAttribute("aria-label", name);
  expect(await page.evaluate(() => (window as unknown as { __hit?: number }).__hit)).toBeUndefined();
  expect(await page.locator("#t7 img").count()).toBe(0);
});

test("a click on a pie's legend entry hides the slice", async ({ page }) => {
  await make(page, "slices", { series: [{ type: "pie", names: ["Solar", "Grid"], y: [3, 1] }] });
  expect(await near(page, "slices", ORANGE)).toBeGreaterThan(0);
  await entries(page, "slices").nth(1).click();
  await expect(entries(page, "slices").nth(1)).toHaveAttribute("aria-pressed", "false");
  await expect.poll(() => near(page, "slices", ORANGE)).toBe(0);
  expect(await page.evaluate(() => window.__events.slices)).toEqual([["Grid"]]);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});
