// The same behaviour, required of every framework wrapper. The host box is 320x180.
import { expect, test, type Page } from "@playwright/test";
import type { Contract, Props } from "./adapter.ts";

declare const window: Window & { contract: Contract };

const line: Props = { series: [{ type: "line", y: [1, 5, 3, 8, 2] }] };
const bar: Props = { series: [{ type: "bar", y: [3, 7, 5] }], xAxis: { categories: ["a", "b", "c"] } };
const mismatch: Props = { series: [{ type: "line", x: [0, 1], y: [1, 2, 3] }] };

test.beforeEach(async ({ page }, info) => {
  await page.goto(info.project.metadata.page as string);
  await page.waitForFunction(() => window.contract !== undefined);
});

const mount = (page: Page, props: Props, handler = 1) =>
  page.evaluate(([p, h]) => window.contract.mount(p, h), [props, handler] as const);
const set = (page: Page, props: Props | "same", handler = 1) =>
  page.evaluate(([p, h]) => window.contract.set(p, h), [props, handler] as const);
const errors = (page: Page) => page.evaluate(() => window.contract.errors);

const look = (page: Page) =>
  page.evaluate(() => {
    const canvases = document.querySelectorAll<HTMLCanvasElement>("#host canvas");
    const canvas = canvases[0];
    const data = canvas?.width ? canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data : [];
    let painted = 0;
    let ink = 0; // changes when any pixel changes
    for (let i = 0; i < data.length; i++) {
      ink = (ink * 31 + data[i]) | 0;
      if (i % 4 === 3 && data[i] > 0) painted++;
    }
    const box = canvas?.getBoundingClientRect();
    return {
      canvases: canvases.length,
      label: canvas?.getAttribute("aria-label") ?? null,
      width: box?.width ?? 0,
      height: box?.height ?? 0,
      painted,
      ink,
    };
  });

/** Mounts and waits for the first picture (the engine loads asynchronously). */
async function drawn(page: Page, props: Props, handler = 1) {
  await mount(page, props, handler);
  await expect.poll(async () => (await look(page)).painted).toBeGreaterThan(500);
}

test("draws a line chart that fills its box", async ({ page }) => {
  await drawn(page, line);
  expect(await look(page)).toMatchObject({ canvases: 1, width: 320, height: 180, label: "line chart" });
  expect(await errors(page)).toEqual([]);
});

test("draws two series", async ({ page }) => {
  await drawn(page, { series: [{ type: "line", y: [1, 2, 1] }, { type: "line", y: [8, 9, 8] }] });
  expect((await look(page)).label).toBe("line chart, 2 series");
  expect(await errors(page)).toEqual([]);
});

test("forwards maxPoints", async ({ page }) => {
  await mount(page, { ...line, maxPoints: 3 }); // the line has five points
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toContain(10);
  expect((await look(page)).painted).toBe(0);
  await set(page, { ...line, maxPoints: 5 });
  await expect.poll(async () => (await look(page)).painted).toBeGreaterThan(500);
});

/** The second series needs a second y axis. */
const onTwoAxes: Props = {
  series: [
    { type: "line", y: [1, 5, 3, 8, 2] },
    { type: "line", y: [20, 50, 30, 80, 20], yAxis: 1 },
  ],
};
const units = [{ unit: "V" }, { unit: "A" }];

test("forwards yAxis", async ({ page }) => {
  await mount(page, onTwoAxes);
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toContain(19);
  await set(page, { ...onTwoAxes, yAxis: units });
  await expect.poll(async () => (await look(page)).painted).toBeGreaterThan(500);
  // a chart that cannot draw reports again on every redraw (a resize observation can add one
  // before the fix arrives), so only the code and the silence after the fix are checked
  const reported = await errors(page);
  expect(reported.every((e) => e.code === 19)).toBe(true);
  const before = await page.evaluate(() => window.contract.draws());
  await set(page, "same");
  expect(await page.evaluate(() => window.contract.draws())).toBe(before);
  expect(await errors(page)).toHaveLength(reported.length);
});

test("forwards colorAxisUnits", async ({ page }) => {
  await drawn(page, { ...onTwoAxes, yAxis: units });
  const before = (await look(page)).ink;
  await set(page, { ...onTwoAxes, yAxis: units, colorAxisUnits: true });
  await expect.poll(async () => (await look(page)).ink).not.toBe(before);
  expect(await errors(page)).toEqual([]);
});

const twoLines: Props = { series: [{ type: "line", y: [1, 2, 1] }, { type: "line", y: [8, 9, 8] }] };

test("shows a legend for two series and removes it", async ({ page }) => {
  await drawn(page, twoLines);
  await expect.poll(async () => (await look(page)).canvases).toBe(2);
  await set(page, { ...twoLines, legend: false });
  await expect.poll(async () => (await look(page)).canvases).toBe(1);
  expect((await look(page)).height).toBe(180);
  expect(await errors(page)).toEqual([]);
});

test("forwards the legend position", async ({ page }) => {
  await drawn(page, { ...twoLines, legend: { position: "right" } });
  await expect.poll(async () => (await look(page)).canvases).toBe(2);
  const beside = await page.evaluate(() => {
    const box = (css: string) => document.querySelector(`#host ${css}`)!.getBoundingClientRect();
    return box('[aria-label="legend"]').left >= box("canvas").right;
  });
  expect(beside).toBe(true);
  expect(await errors(page)).toEqual([]);
});

const three = (extra: Partial<Props> = {}): Props => ({
  series: [
    { type: "line", id: "a", name: "A", y: [1, 2, 1] },
    { type: "line", id: "b", name: "B", y: [8, 9, 8] },
    { type: "line", id: "c", name: "C", y: [4, 5, 4] },
  ],
  ...extra,
});
const entry = (page: Page, i: number) => page.locator('#host [aria-label="legend"] button:not([aria-label^="Scroll legend"])').nth(i);
const pressed = (page: Page) =>
  page.evaluate(() =>
    [...document.querySelectorAll('#host [aria-label="legend"] button:not([aria-label^="Scroll legend"])')].map((b) => b.getAttribute("aria-pressed") === "true"),
  );
const hiddenEvents = (page: Page) => page.evaluate(() => window.contract.hiddenEvents);

test("a legend click hides a series and reports the set once", async ({ page }) => {
  await drawn(page, three());
  await expect(entry(page, 1)).toBeVisible();
  await entry(page, 1).click();
  await expect.poll(() => pressed(page)).toEqual([true, false, true]);
  expect(await hiddenEvents(page)).toEqual([["b"]]);
  await entry(page, 1).click();
  await expect.poll(() => pressed(page)).toEqual([true, true, true]);
  expect(await hiddenEvents(page)).toEqual([["b"], []]);
  expect(await errors(page)).toEqual([]);
});

test("hiddenSeries applies, a host that ignores the event vetoes the toggle, and one that echoes it applies it", async ({ page }) => {
  await drawn(page, three({ hiddenSeries: ["c"] }));
  await expect.poll(() => pressed(page)).toEqual([true, true, false]);
  await entry(page, 0).click();
  await expect.poll(async () => (await hiddenEvents(page)).length).toBe(1);
  expect((await hiddenEvents(page))[0]).toEqual(["c", "a"]);
  await page.waitForTimeout(100);
  expect(await pressed(page)).toEqual([true, true, false]); // ignored: nothing changed
  await set(page, three({ hiddenSeries: ["c", "a"] })); // echoed
  await expect.poll(() => pressed(page)).toEqual([false, true, false]);
  expect(await hiddenEvents(page)).toHaveLength(1); // a host change is no event
});

test("the last shown series cannot be hidden, and a modifier shows only one", async ({ page }) => {
  await drawn(page, three({ defaultHiddenSeries: ["b", "c"] }));
  await expect.poll(() => pressed(page)).toEqual([true, false, false]);
  await entry(page, 0).click({ force: true });
  await page.waitForTimeout(100);
  expect(await pressed(page)).toEqual([true, false, false]);
  expect(await hiddenEvents(page)).toEqual([]);
  await entry(page, 2).click({ modifiers: ["Shift"] });
  await expect.poll(() => pressed(page)).toEqual([false, false, true]);
  expect(await hiddenEvents(page)).toEqual([["a", "b"]]);
});

test("a hidden series stays hidden through a series update", async ({ page }) => {
  await drawn(page, three({ defaultHiddenSeries: ["b"] }));
  await expect.poll(() => pressed(page)).toEqual([true, false, true]);
  await set(page, three({ defaultHiddenSeries: ["b"] })); // new series, an equal inline array
  await page.waitForTimeout(100);
  expect(await pressed(page)).toEqual([true, false, true]);
  await set(page, three({ defaultHiddenSeries: [] })); // only the first value counts
  await page.waitForTimeout(100);
  expect(await pressed(page)).toEqual([true, false, true]);
  expect(await hiddenEvents(page)).toEqual([]);
});

test("draws a time axis", async ({ page }) => {
  const day = [0, 6, 12, 18, 24].map((h) => Date.UTC(2026, 0, 1, h));
  await drawn(page, { series: [{ type: "line", x: day, y: [2, 6, 3, 8, 4] }], xAxis: { type: "time" } });
  expect((await look(page)).label).toBe("line chart");
  expect(await errors(page)).toEqual([]);
});

test("draws a time axis in a time zone and refuses an unknown one", async ({ page }) => {
  // two days across New York's daylight saving change (2026-03-08)
  const x = [0, 12, 24, 36, 48].map((h) => Date.UTC(2026, 2, 7, 12 + h));
  const timed = (tz?: string): Props => ({ series: [{ type: "line", x, y: [2, 6, 3, 8, 4] }], xAxis: { type: "time", tz } });
  await drawn(page, timed());
  const utc = (await look(page)).ink;
  await set(page, timed("America/New_York"));
  await expect.poll(async () => (await look(page)).ink).not.toBe(utc);
  expect(await errors(page)).toEqual([]);
  const zoned = (await look(page)).ink;
  await set(page, timed("Mars/Olympus"));
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toEqual([1002]);
  expect((await look(page)).ink).toBe(zoned); // the last picture stays
});

test("draws a bar chart", async ({ page }) => {
  await drawn(page, bar);
  expect((await look(page)).label).toBe("bar chart");
  expect(await errors(page)).toEqual([]);
});

test("draws a bar chart on a value axis", async ({ page }) => {
  await drawn(page, { series: [{ type: "bar", x: [0, 1, 4], y: [3, 7, 5] }], xAxis: { type: "value" } });
  expect((await look(page)).label).toBe("bar chart");
  expect(await errors(page)).toEqual([]);
});

test("draws bars on a time axis, and still refuses bar series with different x or a line of the wrong length", async ({ page }) => {
  const day = [0, 24, 48].map((h) => Date.UTC(2026, 0, 1, h));
  await drawn(page, { series: [{ type: "bar", x: day, y: [3, 7, 5] }], xAxis: { type: "time" } });
  expect(await errors(page)).toEqual([]);
  await set(page, { series: [{ type: "bar", y: [3, 7] }], xAxis: { type: "value" } }); // a value axis still needs x
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toEqual([1002]);
  await set(page, {
    series: [
      { type: "bar", x: [0, 1, 2], y: [1, 2, 3] },
      { type: "bar", x: [0, 1, 3], y: [1, 2, 3] },
    ],
    xAxis: { type: "value" },
  });
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toContain(21);
  await set(page, { series: [bar.series[0], { type: "line", y: [1, 2] }], xAxis: bar.xAxis });
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toEqual([1002, 21, 1002]); // the web layer checks the length against the categories
});

test("revenue bars with a trend line on a right axis", async ({ page }) => {
  await drawn(page, {
    series: [
      { type: "bar", name: "Revenue", y: [30, 45, 38, 52] },
      { type: "line", name: "Trend", y: [1.2, 1.5, 1.4, 1.9], yAxis: 1 },
    ],
    xAxis: { categories: ["Q1", "Q2", "Q3", "Q4"] },
    yAxis: [{ unit: "USD" }, { unit: "%", side: "right" }],
  });
  expect((await look(page)).label).toBe("bar and line chart, 2 series");
  await expect.poll(async () => (await look(page)).canvases).toBe(2); // the chart and its legend
  expect(await errors(page)).toEqual([]);
});

test("two bar series side by side", async ({ page }) => {
  await drawn(page, {
    series: [
      { type: "bar", name: "2025", y: [3, 7, 5] },
      { type: "bar", name: "2026", y: [4, 6, 8] },
    ],
    xAxis: { categories: ["a", "b", "c"] },
  });
  expect((await look(page)).label).toBe("bar chart, 2 series");
  await expect.poll(async () => (await look(page)).canvases).toBe(2);
  expect(await errors(page)).toEqual([]);
});

test("categories with lines only", async ({ page }) => {
  await drawn(page, {
    series: [
      { type: "line", y: [1, 5, 3] },
      { type: "line", y: [2, 4, 6] },
    ],
    xAxis: { categories: ["a", "b", "c"] },
  });
  expect((await look(page)).label).toBe("line chart, 2 series");
  expect(await errors(page)).toEqual([]);
});

test("changes from a line to a bar chart", async ({ page }) => {
  await drawn(page, line);
  await set(page, bar);
  await expect.poll(async () => (await look(page)).label).toBe("bar chart");
  expect(await look(page)).toMatchObject({ canvases: 1 });
  expect(await errors(page)).toEqual([]);
});

test("redraws nothing for the same props", async ({ page }) => {
  await drawn(page, line);
  const before = await page.evaluate(() => window.contract.draws());
  await set(page, "same");
  await set(page, "same");
  expect(await page.evaluate(() => window.contract.draws())).toBe(before);
});

test("keeps the last picture after a bad update", async ({ page }) => {
  await drawn(page, line);
  const before = (await look(page)).ink;
  await set(page, mismatch);
  expect(await errors(page)).toEqual([{ handler: 1, code: 9 }]);
  expect((await look(page)).ink).toBe(before);
});

test("accepts a fix after a rejected update", async ({ page }) => {
  await drawn(page, line);
  const colored = (color: string): Props => ({ series: [{ type: "line", y: [1, 2], color }], width: 200 });
  await set(page, colored("red"));
  expect(await errors(page)).toEqual([{ handler: 1, code: 1002 }]);
  await set(page, colored("#112233"));
  await expect.poll(async () => (await look(page)).width).toBe(200);
  expect(await errors(page)).toHaveLength(1);
});

test("calls the newest error handler", async ({ page }) => {
  await drawn(page, line, 1);
  await set(page, mismatch, 2);
  expect(await errors(page)).toEqual([{ handler: 2, code: 9 }]);
});

test("follows an explicit size, and its removal", async ({ page }) => {
  await drawn(page, line);
  await set(page, { ...line, width: 200, height: 100 });
  await expect.poll(async () => (await look(page)).width).toBe(200);
  expect((await look(page)).height).toBe(100);
  await set(page, line);
  await expect.poll(async () => (await look(page)).width).toBe(320);
  expect((await look(page)).height).toBe(180);
});

test("uses a default height, with a warning, in a box that has none", async ({ page }) => {
  const warnings: string[] = [];
  page.on("console", (m) => m.type() === "warning" && warnings.push(m.text()));
  await page.evaluate(() => (document.getElementById("host")!.style.height = "auto"));
  await drawn(page, line);
  await page.waitForTimeout(300); // time for any further resizing
  expect(await look(page)).toMatchObject({ width: 320, height: 300 });
  expect(warnings.filter((w) => w.includes("has no height"))).toHaveLength(1);
  expect(await errors(page)).toEqual([]);
});

test("removes its canvas on unmount", async ({ page }) => {
  await drawn(page, line);
  await page.evaluate(() => window.contract.unmount());
  expect((await look(page)).canvases).toBe(0);
});

test("leaves nothing when unmounted while the engine loads", async ({ page }) => {
  await page.evaluate(async (props) => {
    const mounting = window.contract.mount(props, 1);
    await window.contract.unmount();
    await mounting;
    await new Promise((done) => setTimeout(done, 500));
  }, line);
  expect((await look(page)).canvases).toBe(0);
  expect(await errors(page)).toEqual([]);
});

test("frees everything over 30 mount cycles", async ({ page }) => {
  const got = await page.evaluate(async () => {
    const props = { series: [{ type: "line", y: Array.from({ length: 20_000 }, (_, i) => i % 97) }] };
    let early = 0;
    for (let i = 1; i <= 30; i++) {
      await window.contract.mount(props, 1);
      for (let n = 0; n < 100 && !window.contract.memory(); n++) await new Promise(requestAnimationFrame);
      await window.contract.unmount();
      if (i === 5) early = window.contract.memory();
    }
    return { early, late: window.contract.memory(), canvases: document.querySelectorAll("canvas").length };
  });
  expect(got.early).toBeGreaterThan(0);
  expect(got.late).toBe(got.early);
  expect(got.canvases).toBe(0);
});

// --- viewport: the same calls and the same final windows in every wrapper ---

const ramp = Array.from({ length: 100 }, (_, i) => i);
const wide = (extra: Partial<Props> = {}): Props => ({ series: [{ type: "line", x: ramp, y: ramp }], ...extra });
const view = (page: Page) => page.evaluate(() => window.contract.getViewport());
const setView = (page: Page, v: { min: number; max: number }) => page.evaluate((w) => window.contract.setViewport(w), v);
const widthOf = async (page: Page) => {
  const { min, max } = await view(page);
  return max - min;
};

/** The vertical extent in pixels of the series colour (#2C5282), the first palette colour. */
const lineSpan = (page: Page) =>
  page.evaluate(() => {
    const canvas = document.querySelector<HTMLCanvasElement>("#host canvas")!;
    const { data } = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height);
    let top = Infinity;
    let bottom = -Infinity;
    for (let i = 0; i < data.length; i += 4) {
      if (Math.abs(data[i] - 0x2c) + Math.abs(data[i + 1] - 0x52) + Math.abs(data[i + 2] - 0x82) < 40 && data[i + 3] > 200) {
        const y = Math.floor(i / 4 / canvas.width);
        top = Math.min(top, y);
        bottom = Math.max(bottom, y);
      }
    }
    return bottom - top;
  });

test("shows the whole data until a window is set, and reads a window back", async ({ page }) => {
  await drawn(page, wide());
  expect(await view(page)).toMatchObject({ min: 0, max: 99 });
  await setView(page, { min: 40, max: 60 });
  await expect.poll(() => view(page)).toMatchObject({ min: 40, max: 60 });
  expect(await errors(page)).toEqual([]);
});

test("clears the window", async ({ page }) => {
  await drawn(page, wide());
  await setView(page, { min: 40, max: 60 });
  await expect.poll(async () => (await view(page)).min).toBe(40);
  await page.evaluate(() => window.contract.clearViewport());
  await expect.poll(() => view(page)).toMatchObject({ min: 0, max: 99 });
});

test("reports the final window to a subscriber until it unsubscribes", async ({ page }) => {
  await drawn(page, wide());
  const id = await page.evaluate(() => window.contract.listen());
  await setView(page, { min: 40, max: 60 });
  await expect
    .poll(() => page.evaluate(() => window.contract.events.at(-1)))
    .toMatchObject({ id, min: 40, max: 60, final: true });
  await page.evaluate((n) => window.contract.unlisten(n), id);
  const heard = await page.evaluate(() => window.contract.events.length);
  await setView(page, { min: 10, max: 30 });
  await expect.poll(async () => (await view(page)).min).toBe(10);
  expect(await page.evaluate(() => window.contract.events.length)).toBe(heard);
});

test("limits the window to minRange and maxRange", async ({ page }) => {
  await drawn(page, wide({ xAxis: { maxRange: 20 } }));
  await setView(page, { min: 0, max: 99 });
  await expect.poll(() => widthOf(page)).toBeCloseTo(20, 5);
  await set(page, wide({ xAxis: { minRange: 30 } }));
  await setView(page, { min: 50, max: 52 });
  await expect.poll(() => widthOf(page)).toBeCloseTo(30, 5);
});

test("an explicit y range wins over the fit to the window", async ({ page }) => {
  await drawn(page, wide());
  await setView(page, { min: 40, max: 60 });
  await expect.poll(async () => (await view(page)).min).toBe(40);
  await expect.poll(() => lineSpan(page)).toBeGreaterThan(100); // y fits the window: the ramp fills the plot
  await set(page, wide({ yAxis: [{ min: 0, max: 100 }] }));
  await expect.poll(() => lineSpan(page)).toBeLessThan(60); // 20 of 100 units of the plot
});

test("starts at defaultViewport, and a host reset goes back to it", async ({ page }) => {
  await drawn(page, wide({ defaultViewport: { min: 20, max: 40 } }));
  await expect.poll(() => view(page)).toMatchObject({ min: 20, max: 40 });
  await setView(page, { min: 60, max: 80 });
  await expect.poll(async () => (await view(page)).min).toBe(60);
  await setView(page, { min: 20, max: 40 });
  await expect.poll(() => view(page)).toMatchObject({ min: 20, max: 40 });
});

test("an equal request changes neither the window nor seq", async ({ page }) => {
  await drawn(page, wide());
  await setView(page, { min: 40, max: 60 });
  await expect.poll(() => view(page)).toMatchObject({ min: 40, max: 60, seq: 1 });
  await setView(page, { min: 40, max: 60 });
  await page.waitForTimeout(200);
  expect(await view(page)).toMatchObject({ min: 40, max: 60, seq: 1 });
});

test("the framework's own channel carries the window (useViewport, viewport$)", async ({ page }) => {
  await drawn(page, wide());
  expect(await page.evaluate(() => window.contract.watched())).toBeUndefined();
  await setView(page, { min: 40, max: 60 });
  await expect.poll(() => page.evaluate(() => window.contract.watched())).toEqual({ min: 40, max: 60, seq: 1 });
});

test("takes a window set right after mount, before the engine may be ready", async ({ page }) => {
  await page.evaluate(async (props) => {
    await window.contract.mount(props, 1);
    window.contract.setViewport({ min: 30, max: 50 });
  }, wide());
  await expect.poll(() => view(page)).toMatchObject({ min: 30, max: 50 });
  await expect.poll(async () => (await look(page)).painted).toBeGreaterThan(500);
});

test("a bad window reports 1002 and keeps the previous one", async ({ page }) => {
  await drawn(page, wide({ viewport: { min: 40, max: 60 } }));
  await expect.poll(() => view(page)).toMatchObject({ min: 40, max: 60 });
  await set(page, wide({ viewport: { min: Number.NaN, max: 60 } }));
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toEqual([1002]);
  expect(await view(page)).toMatchObject({ min: 40, max: 60 });
});

// --- linked charts: one window for every chart that shares a group id ---

const grouped = (extra: Partial<Props> = {}): Props => ({
  series: [{ type: "line", x: ramp, y: ramp.map((i) => (i * 7) % 13) }],
  group: "g",
  width: 160,
  height: 90,
  ...extra,
});
const many = (page: Page, list: Props[], handler = 1) =>
  page.evaluate(([l, h]) => window.contract.mountMany(l, h), [list, handler] as const);
const windows = (page: Page, count: number) =>
  page.evaluate((n) => Array.from({ length: n }, (_, i) => window.contract.viewAt(i)), count);
const same = (min: number, max: number, n: number) => Array.from({ length: n }, () => expect.objectContaining({ min, max }));

test("six charts of one group end on the window set on one of them", async ({ page }) => {
  await many(page, Array.from({ length: 6 }, () => grouped()));
  await page.evaluate(() => window.contract.setViewportAt(2, { min: 20, max: 60 }));
  await expect.poll(() => windows(page, 6)).toEqual(same(20, 60, 6));
  expect(await errors(page)).toEqual([]);
});

test("a chart that would mix time and non-time in a group is refused, and goes on alone", async ({ page }) => {
  const day = 86_400_000;
  const start = Date.UTC(2026, 0, 1);
  const time = (extra: Partial<Props> = {}): Props =>
    grouped({
      series: [{ type: "line", x: ramp.map((i) => start + i * day), y: ramp }],
      xAxis: { type: "time" },
      ...extra,
    });
  await many(page, [time(), time(), grouped({ viewport: { min: 5, max: 10 } })]);
  await expect.poll(async () => (await errors(page)).map((e) => e.code)).toEqual([1002]);
  const [from, to] = [start + 10 * day, start + 20 * day];
  await page.evaluate(([a, b]) => window.contract.setViewportAt(0, { min: a, max: b }), [from, to]);
  await expect.poll(async () => (await windows(page, 3)).slice(0, 2)).toEqual(same(from, to, 2));
  expect((await windows(page, 3))[2]).toMatchObject({ min: 5, max: 10 });
});

test("a chart that leaves its group keeps its window and stops following", async ({ page }) => {
  await many(page, [grouped(), grouped(), grouped()]);
  await page.evaluate(() => window.contract.setViewportAt(0, { min: 20, max: 60 }));
  await expect.poll(() => windows(page, 3)).toEqual(same(20, 60, 3));
  await many(page, [grouped(), grouped(), grouped({ group: undefined })]);
  await page.evaluate(() => window.contract.setViewportAt(0, { min: 30, max: 70 }));
  await expect.poll(async () => (await windows(page, 3)).map((w) => w.min)).toEqual([30, 30, 20]);
});

test("clearing the window on one chart clears it on the whole group", async ({ page }) => {
  await many(page, [grouped(), grouped()]);
  await page.evaluate(() => window.contract.setViewportAt(0, { min: 20, max: 60 }));
  await expect.poll(() => windows(page, 2)).toEqual(same(20, 60, 2));
  await page.evaluate(() => window.contract.clearViewportAt(1));
  await expect.poll(() => windows(page, 2)).toEqual(same(0, 99, 2));
});

// input: the same gestures on both components
const plot = async (page: Page) => {
  const box = (await page.locator("#host canvas").first().boundingBox())!;
  return { x: (f: number) => box.x + f * box.width, y: box.y + box.height / 2 };
};
const events = (page: Page) => page.evaluate(() => window.contract.events.map((e) => e.final));

test("a wheel turn zooms around the pointer, with one closing final event", async ({ page }) => {
  await drawn(page, wide({ interactive: true }));
  await page.evaluate(() => window.contract.listen());
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await page.mouse.wheel(0, -300);
  await expect.poll(async () => (await events(page)).at(-1)).toBe(true);
  expect(await widthOf(page)).toBeLessThan(99);
  const seen = await events(page);
  expect(seen.filter((f) => f)).toHaveLength(1);
  expect(await errors(page)).toEqual([]);
});

test("a drag pans, and the reset button brings the whole data back", async ({ page }) => {
  await drawn(page, wide({ interactive: true, defaultViewport: { min: 0, max: 99 } }));
  await setView(page, { min: 40, max: 60 });
  await expect.poll(async () => (await view(page)).min).toBe(40);
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await page.mouse.down();
  await page.mouse.move(p.x(0.7), p.y, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await view(page)).min).toBeLessThan(40);
  await page.getByRole("button", { name: "Reset zoom" }).click();
  await expect.poll(() => view(page)).toMatchObject({ min: 0, max: 99 });
});

test("drag: zoom draws a box, and Escape cancels it", async ({ page }) => {
  await drawn(page, wide({ interactive: true, drag: "zoom" }));
  const p = await plot(page);
  await page.mouse.move(p.x(0.4), p.y);
  await page.mouse.down();
  await page.mouse.move(p.x(0.6), p.y, { steps: 4 });
  await page.keyboard.press("Escape");
  await page.mouse.up();
  expect((await view(page)).max).toBe(99);
  await page.mouse.move(p.x(0.4), p.y);
  await page.mouse.down();
  await page.mouse.move(p.x(0.6), p.y, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await view(page)).max - (await view(page)).min).toBeLessThan(40);
});

test("the slider strip appears with slider, and the keys move the window", async ({ page }) => {
  await drawn(page, wide({ interactive: true, slider: true }));
  await expect(page.getByRole("slider", { name: "Window start" })).toBeVisible();
  const p = await plot(page);
  await page.mouse.click(p.x(0.5), p.y);
  await page.keyboard.press("+");
  await expect.poll(async () => (await view(page)).max - (await view(page)).min).toBeLessThan(99);
  await page.keyboard.press("Home");
  await expect.poll(() => view(page)).toMatchObject({ min: 0, max: 99 });
});

/** Bars on a value axis, one per x of `ramp`: enough bars to zoom. */
const barsOn = (extra: Partial<Props> = {}): Props => ({
  series: [{ type: "bar", x: ramp, y: ramp.map((i) => (i * 7) % 13) }],
  xAxis: { type: "value" },
  ...extra,
});

test("a bar chart takes a window and reports it", async ({ page }) => {
  await drawn(page, barsOn());
  await expect.poll(() => view(page)).toMatchObject({ min: -0.5, max: 99.5 });
  const id = await page.evaluate(() => window.contract.listen());
  await setView(page, { min: 20, max: 40 });
  await expect.poll(() => view(page)).toMatchObject({ min: 20, max: 40 });
  await expect
    .poll(() => page.evaluate(() => window.contract.events.at(-1)))
    .toMatchObject({ id, min: 20, max: 40, final: true });
  await page.evaluate(() => window.contract.clearViewport());
  await expect.poll(() => view(page)).toMatchObject({ min: -0.5, max: 99.5 });
  expect(await errors(page)).toEqual([]);
});

test("a bar chart and a line chart in one group end on the same window", async ({ page }) => {
  await many(page, [grouped(), barsOn({ group: "g", width: 160, height: 90 })]);
  await page.evaluate(() => window.contract.setViewportAt(1, { min: 20, max: 60 }));
  await expect.poll(() => windows(page, 2)).toEqual(same(20, 60, 2));
  expect(await errors(page)).toEqual([]);
});

test("a wheel turn zooms an interactive bar chart", async ({ page }) => {
  await drawn(page, barsOn({ interactive: true }));
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await page.mouse.wheel(0, -300);
  await expect.poll(() => widthOf(page)).toBeLessThan(99);
  expect(await errors(page)).toEqual([]);
});

test("more than 10,000 bars log one warning, however often the chart redraws", async ({ page }) => {
  const warnings: string[] = [];
  page.on("console", (m) => m.type() === "warning" && m.text().includes("bars") && warnings.push(m.text()));
  const big = (n: number): Props => ({
    series: [{ type: "bar", x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, () => 1) }],
    xAxis: { type: "value" },
  });
  await drawn(page, big(10_001));
  await set(page, big(10_002));
  await setView(page, { min: 100, max: 400 });
  await expect.poll(async () => (await view(page)).min).toBe(100);
  expect(warnings).toHaveLength(1);
  expect(await errors(page)).toEqual([]);
});

const hoverLines = (tooltip: Props["tooltip"] = {}): Props => ({
  series: [
    { type: "line", name: "a", x: [0, 1, 2, 3, 4], y: [1, 3, 2, 5, 4] },
    { type: "line", name: "b", x: [0, 1, 2, 3, 4], y: [2, 2, 3, 3, 4] },
  ],
  tooltip,
});
const tip = (page: Page) => page.locator("#host .oviyan-tooltip");
const rows = (page: Page) => tip(page).locator("> div").count();
const hovers = (page: Page) => page.evaluate(() => window.contract.hovers);

test("shows a tooltip on hover with the series values", async ({ page }) => {
  await drawn(page, hoverLines());
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await expect(tip(page)).toBeVisible();
  await expect(tip(page)).toContainText("a: ");
  await expect(tip(page)).toContainText("b: ");
  expect(await rows(page)).toBe(3);
  expect((await hovers(page)).at(-1)).toMatchObject({ mode: "grouped", rows: 2 });
  // a re-render with an equal, new tooltip object keeps the box (no re-attach, no clear)
  await set(page, hoverLines());
  await expect(tip(page)).toBeVisible();
  expect(await errors(page)).toEqual([]);
});

test("formats x through formatX", async ({ page }) => {
  await drawn(page, hoverLines({ formatX: true }));
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await expect(tip(page)).toContainText(/^x=\d/);
});

test("solo shows one row", async ({ page }) => {
  await drawn(page, hoverLines({ mode: "solo" }));
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await expect(tip(page)).toBeVisible();
  expect(await rows(page)).toBe(2);
  expect((await hovers(page)).at(-1)).toMatchObject({ mode: "solo", rows: 1 });
});

test("onHover receives null on leave", async ({ page }) => {
  await drawn(page, hoverLines());
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await expect.poll(async () => (await hovers(page)).length).toBeGreaterThan(0);
  await page.mouse.move(2, 2);
  await expect.poll(async () => (await hovers(page)).at(-1)).toBeNull();
  await expect(tip(page)).toBeHidden();
});

test("unmounting while the tooltip is shown removes it and ends with onHover(null)", async ({ page }) => {
  await drawn(page, hoverLines());
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await expect(tip(page)).toBeVisible();
  await page.evaluate(() => window.contract.unmount());
  await expect(tip(page)).toHaveCount(0);
  expect((await hovers(page)).at(-1)).toBeNull();
  expect(await errors(page)).toEqual([]);
});

test("tooltip.render writes the box itself", async ({ page }) => {
  await drawn(page, hoverLines({ render: true }));
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await expect(tip(page)).toHaveText("custom:2");
  expect((await hovers(page)).at(-1)).toMatchObject({ mode: "grouped", rows: 2 });
  expect(await errors(page)).toEqual([]);
});

test("a formatX that throws is contained: the chart keeps drawing and a warning is logged", async ({ page }) => {
  const [thrown, warnings]: string[][] = [[], []];
  page.on("pageerror", (e) => thrown.push(e.message));
  page.on("console", (m) => m.type() === "warning" && warnings.push(m.text()));
  await drawn(page, hoverLines({ formatX: "throw" }));
  const p = await plot(page);
  await page.mouse.move(p.x(0.5), p.y);
  await expect.poll(() => warnings.some((w) => w.includes("tooltip callback threw"))).toBe(true);
  const before = (await look(page)).ink;
  await set(page, { ...hoverLines({ formatX: "throw" }), series: [{ type: "line", y: [5, 1, 4, 2, 8] }] });
  await expect.poll(async () => (await look(page)).ink).not.toBe(before);
  expect(thrown).toEqual([]);
  expect(await errors(page)).toEqual([]);
});

test("the component's handle exports the drawn chart as SVG", async ({ page }) => {
  await drawn(page, line);
  const svg = await page.evaluate(() => window.contract.toSvg("probe"));
  expect(svg).toContain("<polyline");
  expect(svg).toContain('id="probe-clip-0"');
});

test("draws an area series filled", async ({ page }) => {
  await drawn(page, { series: [{ type: "area", y: [3, 9, 4, 12, 7] }] });
  const svg = await page.evaluate(() => window.contract.toSvg("probe"));
  expect(svg).toContain("<polygon");
  expect(svg).toContain("<polyline");
  expect(await errors(page)).toEqual([]);
});

test("draws a scatter series as dots", async ({ page }) => {
  await drawn(page, { series: [{ type: "scatter", x: [3, 1, 2], y: [3, 9, 4] }] });
  const svg = await page.evaluate(() => window.contract.toSvg("probe"));
  expect(svg).toContain('rx="3"');
  expect(svg).not.toContain("<polyline");
  expect(await errors(page)).toEqual([]);
});

test("draws a candlestick series with its own legend mark", async ({ page }) => {
  await drawn(page, { series: [{ type: "candlestick", name: "Price", open: [10, 12], high: [15, 16], low: [8, 9], y: [14, 10] }], legend: true });
  const svg = await page.evaluate(() => window.contract.toSvg("probe"));
  expect(svg).toContain("#0a9e86");
  expect(svg).toContain("#c4262e");
  expect(await errors(page)).toEqual([]);
});

test("draws a heatmap and exports its cells", async ({ page }) => {
  await drawn(page, { series: [{ type: "heatmap", name: "Load", columns: 2, y: [0, 10, 10, 0] }] });
  const svg = await page.evaluate(() => window.contract.toSvg("probe"));
  expect(svg).toContain("#eff3ff");
  expect(svg).toContain("#08519c");
  expect(await errors(page)).toEqual([]);
});

test("draws a pie and exports its slices", async ({ page }) => {
  await drawn(page, { series: [{ type: "pie", names: ["Solar", "Grid"], y: [3, 1] }] });
  const svg = await page.evaluate(() => window.contract.toSvg("probe"));
  expect(svg).toContain('<path fill="#2c5282"');
  expect(svg).toContain('<path fill="#d9621e"');
  expect(await errors(page)).toEqual([]);
});
