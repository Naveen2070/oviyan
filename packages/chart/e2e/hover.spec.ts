// The hover entry in a real browser, through createChart and the lazy hover import.
// Positions come from the hit the page reports, never from layout guesses.
import { expect, test, type Page } from "@playwright/test";

type Ev = { x: number; px: number; py: number; mode: string; nearest: number; hits: { series: number; name: string; px: number; py: number; kind: string }[] } | null;
declare const window: Window & { __make: (o: unknown, t?: unknown) => Promise<string>; __events: Record<string, Ev[]>; __errors: string[] };

const wave = (k: number) => Array.from({ length: 5 }, (_, i) => 2 + k * 3 + i);
const two = {
  series: [
    { type: "line", name: "Alpha", x: [0, 1, 2, 3, 4], y: wave(0) },
    { type: "line", name: "Beta", x: [0, 1, 2, 3, 4], y: wave(1) },
  ],
};

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/hover.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

const make = (page: Page, options: unknown, tooltip?: unknown) => page.evaluate(([o, t]) => window.__make(o, t), [options, tooltip] as const);
const base = (page: Page, id: string) => page.locator(`#${id} canvas`).first();
const overlay = (page: Page, id: string) => page.locator(`#${id} canvas[aria-hidden]:not([role])`);
const last = (page: Page, id: string) => page.evaluate((i) => window.__events[i].filter(Boolean).at(-1) ?? null, id);
const tip = (page: Page, id: string) => page.locator(`#${id} .oviyan-tooltip`);

/** Moves the mouse to a fraction of the base canvas. */
async function move(page: Page, id: string, fx: number, fy: number) {
  const b = (await base(page, id).boundingBox())!;
  await page.mouse.move(b.x + b.width * fx, b.y + b.height * fy);
  return b;
}

/** Whether any device pixel in a box (CSS pixels, canvas space) of the canvas matching `sel` has alpha. */
const painted = (page: Page, sel: string, x: number, y: number, w: number, h: number) =>
  page.evaluate(
    ([sel, x, y, w, h]) => {
      const c = document.querySelector(sel as string) as HTMLCanvasElement;
      const r = window.devicePixelRatio;
      const d = c.getContext("2d")!.getImageData(Math.floor((x as number) * r), Math.floor((y as number) * r), Math.max(1, Math.round((w as number) * r)), Math.max(1, Math.round((h as number) * r))).data;
      for (let i = 3; i < d.length; i += 4) if (d[i] > 0) return true;
      return false;
    },
    [sel, x, y, w, h] as const,
  );

test("moving the mouse draws a crosshair and a dot", async ({ page }) => {
  const id = await make(page, two, {});
  const before = await base(page, id).evaluate((c: HTMLCanvasElement) => c.toDataURL());
  await move(page, id, 0.5, 0.5);
  await expect.poll(() => last(page, id)).not.toBeNull();
  const ev = (await last(page, id))!;
  const h = ev.hits[0];
  await expect(overlay(page, id)).toHaveCount(1);
  const o = `#${id} canvas[aria-hidden]:not([role])`;
  expect(await painted(page, o, h.px - 3, h.py - 3, 6, 6), "dot").toBe(true);
  // the crosshair is a vertical line through the point's x: probe above the dot, away from it
  expect(await painted(page, o, h.px - 1, Math.max(h.py - 40, 1), 2, 4), "crosshair").toBe(true);
  expect(await painted(page, o, h.px + 60, h.py - 3, 6, 6), "nothing away from the dot").toBe(false);
  // the base canvas is untouched
  expect(await base(page, id).evaluate((c: HTMLCanvasElement) => c.toDataURL())).toBe(before);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("the tooltip text lists every series at the nearest x", async ({ page }) => {
  const id = await make(page, two, {});
  await move(page, id, 0.5, 0.5);
  await expect(tip(page, id)).toBeVisible();
  const ev = (await last(page, id))!;
  expect(ev.hits).toHaveLength(2);
  const t = await tip(page, id).innerText();
  expect(t).toContain(`Alpha: ${wave(0)[ev.x]}`);
  expect(t).toContain(`Beta: ${wave(1)[ev.x]}`);
});

test("the box follows the pointer and flips at the right edge", async ({ page }) => {
  const id = await make(page, two, {});
  const frame = (await page.locator(`#${id}`).boundingBox())!;
  const inside = async () => {
    const b = (await tip(page, id).boundingBox())!;
    expect(b.width).toBeGreaterThan(20);
    expect(b.height).toBeGreaterThan(20);
    expect(b.x).toBeGreaterThanOrEqual(frame.x - 0.5);
    expect(b.y).toBeGreaterThanOrEqual(frame.y - 0.5);
    expect(b.x + b.width).toBeLessThanOrEqual(frame.x + frame.width + 0.5);
    expect(b.y + b.height).toBeLessThanOrEqual(frame.y + frame.height + 0.5);
  };
  await move(page, id, 0.3, 0.3);
  await expect(tip(page, id)).toBeVisible();
  await inside();
  const x1 = (await tip(page, id).boundingBox())!.x;
  await move(page, id, 0.5, 0.3);
  await expect.poll(async () => (await tip(page, id).boundingBox())!.x).toBeGreaterThan(x1);
  // the right edge: the box flips to the left of the pointer
  const b = await move(page, id, 0.97, 0.3);
  await expect.poll(async () => (await tip(page, id).boundingBox())!.x).toBeLessThan(b.x + b.width * 0.97);
  await inside();
  // the bottom edge: flips above
  await move(page, id, 0.8, 0.8);
  await inside();
  await move(page, id, 0.97, 0.85);
  await inside();
});

test("grouped vs solo rows", async ({ page }) => {
  const grouped = await make(page, two, { mode: "grouped" });
  const solo = await make(page, two, { mode: "solo" });
  await move(page, grouped, 0.5, 0.5);
  await expect(tip(page, grouped)).toBeVisible();
  const g = (await last(page, grouped))!;
  expect(g.mode).toBe("grouped");
  expect(g.hits).toHaveLength(2);
  // solo: the pointer sits on the first series' point
  const b = (await base(page, solo).boundingBox())!;
  await page.mouse.move(b.x + g.hits[0].px, b.y + g.hits[0].py);
  await expect(tip(page, solo)).toBeVisible();
  const s = (await last(page, solo))!;
  expect(s.mode).toBe("solo");
  expect(s.hits).toHaveLength(1);
  expect(await tip(page, solo).locator("div").count()).toBe(2); // the x line and one row
  expect(await tip(page, grouped).locator("div").count()).toBe(3);
});

test("a bar chart column hover", async ({ page }) => {
  const y = [3, 7, 5, 9, 1];
  const id = await make(page, { series: [{ type: "bar", name: "Sales", y }], xAxis: { categories: ["a", "b", "c", "d", "e"] } }, {});
  await move(page, id, 0.5, 0.8);
  await expect(tip(page, id)).toBeVisible();
  const ev = (await last(page, id))!;
  expect(ev.hits).toHaveLength(1);
  expect(ev.hits[0].kind).toBe("bar");
  const t = await tip(page, id).innerText();
  expect(t).toContain(`Sales: ${y[ev.x]}`);
  expect(t).toContain("abcde"[ev.x]); // the category label is the header
  await expect(overlay(page, id)).toHaveCount(1);
});

test("a mixed chart hit", async ({ page }) => {
  const id = await make(
    page,
    {
      series: [
        { type: "bar", name: "Volume", y: [3, 7, 5, 9, 1] },
        { type: "line", name: "Price", y: [4, 6, 5, 8, 2] },
      ],
      xAxis: { categories: ["a", "b", "c", "d", "e"] },
    },
    {},
  );
  await move(page, id, 0.5, 0.4);
  await expect(tip(page, id)).toBeVisible();
  const ev = (await last(page, id))!;
  expect(ev.hits.map((h) => h.kind).sort()).toEqual(["bar", "line"]);
  const t = await tip(page, id).innerText();
  expect(t).toContain("Volume");
  expect(t).toContain("Price");
});

const zoom = (page: Page, id: string, min: number, max: number) =>
  page.evaluate(([i, min, max]) => (window as unknown as Record<string, { setViewport(r: { min: number; max: number }): void }>)[`__chart_${i}`].setViewport({ min: min as number, max: max as number }), [id, min, max] as const);

// Design: a build clears the overlay at once and the query that follows the draw redraws it under a
// resting pointer, so after a zoom it is never stale and it still follows the next move.
const long = {
  series: [{ type: "line", name: "Wave", x: Array.from({ length: 200 }, (_, i) => i), y: Array.from({ length: 200 }, (_, i) => 50 + 40 * Math.sin(i / 12)) }],
};

test("the overlay disappears after a zoom and returns on the next move", async ({ page }) => {
  const id = await make(page, long, {});
  const b = await move(page, id, 0.5, 0.5);
  const o = `#${id} canvas[aria-hidden]:not([role])`;
  await expect.poll(() => last(page, id)).not.toBeNull();
  const old = (await last(page, id))!;
  await zoom(page, id, 0, 100);
  // the same pointer now sits over other data: the hit is redrawn for it
  await expect.poll(async () => (await last(page, id))!.x).toBeLessThan(old.x - 20);
  const now = (await last(page, id))!;
  const hit = now.hits[0];
  expect(await painted(page, o, hit.px - 3, hit.py - 3, 6, 6)).toBe(true);
  await page.mouse.move(b.x + b.width * 0.8, b.y + b.height * 0.5, { steps: 3 });
  await expect.poll(async () => (await last(page, id))!.x).toBeGreaterThan(now.x + 10);
});

test("no hover entry is requested for a chart without a tooltip", async ({ page }) => {
  const urls: string[] = [];
  page.on("request", (r) => urls.push(r.url()));
  const id = await make(page, two);
  await move(page, id, 0.5, 0.5);
  await page.waitForTimeout(300);
  expect(urls.filter((u) => /hover/i.test(u))).toEqual([]);
  await expect(overlay(page, id)).toHaveCount(0);
  await expect(tip(page, id)).toHaveCount(0);
});

test.describe("touch", () => {
  test.use({ hasTouch: true });
  test("tap pins on a touch-emulated page", async ({ page }) => {
    await page.goto("/e2e/hover.html");
    await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
    const id = await make(page, long, {});
    const b = (await base(page, id).boundingBox())!;
    await page.touchscreen.tap(b.x + b.width * 0.4, b.y + b.height * 0.5);
    await expect(tip(page, id)).toBeVisible();
    const x1 = (await tip(page, id).boundingBox())!.x;
    await page.touchscreen.tap(b.x + b.width * 0.55, b.y + b.height * 0.5);
    await expect.poll(async () => (await tip(page, id).boundingBox())!.x).toBeGreaterThan(x1);
    await expect(tip(page, id)).toBeVisible();
    // a tap outside dismisses
    await page.touchscreen.tap(b.x + b.width / 2, b.y + b.height + 20);
    await expect(tip(page, id)).toBeHidden();
    await expect.poll(() => page.evaluate((i) => window.__events[i].at(-1), id)).toBeNull();
    // a pinned tooltip does not survive a zoom
    await page.touchscreen.tap(b.x + b.width * 0.4, b.y + b.height * 0.5);
    await expect(tip(page, id)).toBeVisible();
    await zoom(page, id, 0, 100);
    await expect(tip(page, id)).toBeHidden();
  });

  // page.touchscreen only taps: a hold needs raw touch events through the protocol
  const touchEv = (cdp: import("@playwright/test").CDPSession, type: "touchStart" | "touchMove" | "touchEnd", x: number, y: number) =>
    cdp.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y, id: 1 }] });
  // min and max only: `seq` still rises by one when the zoom settles in its frame, after the first read
  const viewport = (page: Page, id: string) =>
    page.evaluate((i) => {
      const { min, max } = (window as unknown as Record<string, { getViewport(): { min: number; max: number } }>)[`__chart_${i}`].getViewport();
      return { min, max };
    }, id);

  test("a long press then a move follows the finger; a plain drag pans", async ({ page }) => {
    await page.goto("/e2e/hover.html");
    await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
    const id = await make(page, { ...long, interactive: true } as never, {});
    const cdp = await page.context().newCDPSession(page);
    const b = (await base(page, id).boundingBox())!;
    const y = b.y + b.height * 0.5;
    await zoom(page, id, 50, 100);
    const before = await viewport(page, id);
    await touchEv(cdp, "touchStart", b.x + b.width * 0.3, y);
    await page.waitForTimeout(500);
    await expect(tip(page, id)).toBeVisible();
    const x1 = (await tip(page, id).boundingBox())!.x;
    for (let k = 1; k <= 5; k++) await touchEv(cdp, "touchMove", b.x + b.width * (0.3 + 0.08 * k), y);
    await expect.poll(async () => (await tip(page, id).boundingBox())!.x).toBeGreaterThan(x1);
    expect(await viewport(page, id)).toEqual(before); // the hold took the pointer: no pan
    await touchEv(cdp, "touchEnd", 0, 0);
    await expect(tip(page, id)).toBeHidden();
    // a quick drag pans and shows no tooltip
    await touchEv(cdp, "touchStart", b.x + b.width * 0.3, y);
    for (let k = 1; k <= 5; k++) await touchEv(cdp, "touchMove", b.x + b.width * (0.3 + 0.08 * k), y);
    await touchEv(cdp, "touchEnd", 0, 0);
    await expect.poll(() => viewport(page, id)).not.toEqual(before);
    await expect(tip(page, id)).toBeHidden();
  });
});

test("hovering a scatter dot reports its own point, though x is unsorted", async ({ page }) => {
  const id = await make(page, { series: [{ type: "scatter", name: "Gamma", x: [5, 1, 3], y: [2, 9, 4] }] }, { mode: "solo" });
  // x = 1 is the leftmost dot and, at y = 9, the highest
  await move(page, id, 0.12, 0.12);
  await expect.poll(() => last(page, id)).not.toBeNull();
  await expect(tip(page, id)).toContainText("9");
  const ev = (await last(page, id))!;
  expect(ev.x).toBe(1);
  expect(ev.hits.map((h) => h.kind)).toEqual(["scatter"]);
});

test("the tooltip shows a candle's four values", async ({ page }) => {
  const id = await make(page, { series: [{ type: "candlestick", name: "Price", open: [10, 11, 12], high: [15, 16, 17], low: [8, 9, 7], y: [14, 13, 16] }] }, {});
  await move(page, id, 0.5, 0.5);
  await expect(tip(page, id)).toBeVisible();
  // the pointer is over the middle candle, so its values are the ones shown
  expect((await last(page, id))!.x).toBe(1);
  expect(await tip(page, id).innerText()).toContain("Price: O 11  H 16  L 9  C 13");
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

const grid = { series: [{ type: "heatmap", name: "Load", columns: 2, y: [1, 2, 3, 4], rows: ["Mon", "Tue"] }], xAxis: { categories: ["am", "pm"] } };

test("the tooltip names a heatmap cell's row, column and value", async ({ page }) => {
  const id = await make(page, grid, {});
  await move(page, id, 0.85, 0.62); // the right column, the lower row
  await expect(tip(page, id)).toBeVisible();
  const t = await tip(page, id).innerText();
  expect(t).toContain("pm");
  expect(t).toContain("Tue: 4");
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("wheel and drag over an interactive heatmap scroll the page and change nothing", async ({ page }) => {
  await page.evaluate(() => (document.body.style.height = "3000px"));
  const id = await make(page, { ...grid, interactive: true });
  const before = await base(page, id).evaluate((c: HTMLCanvasElement) => c.toDataURL());
  await base(page, id).scrollIntoViewIfNeeded();
  const b = await move(page, id, 0.5, 0.5);
  const start = await page.evaluate(() => scrollY);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width * 0.8, b.y + b.height * 0.5, { steps: 5 });
  await page.mouse.up();
  await page.mouse.wheel(0, 400);
  await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(start);
  expect(await base(page, id).evaluate((c: HTMLCanvasElement) => c.toDataURL())).toBe(before);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

const pie = { series: [{ type: "pie", names: ["Solar", "Grid"], y: [3, 1] }], legend: false };

test("the tooltip names a pie slice, its value and share", async ({ page }) => {
  const id = await make(page, pie, {});
  await move(page, id, 0.54, 0.5); // just right of the centre: the first slice
  await expect(tip(page, id)).toBeVisible();
  const t = await tip(page, id).innerText();
  expect(t).toContain("Solar");
  expect(t).toContain("(75%)");
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("wheel over an interactive pie scrolls the page", async ({ page }) => {
  await page.evaluate(() => (document.body.style.height = "3000px"));
  const id = await make(page, { ...pie, interactive: true });
  await base(page, id).scrollIntoViewIfNeeded();
  await move(page, id, 0.5, 0.5);
  const start = await page.evaluate(() => scrollY);
  await page.mouse.wheel(0, 400);
  await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(start);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});
