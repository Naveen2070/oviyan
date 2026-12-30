// Mixed charts in a real browser. Colours are the palette (series 0 #2C5282, series 1 #D9621E, core layout/mod.rs).
import { expect, test, type Page } from "@playwright/test";

type Opts = Record<string, unknown>;
type Handle = { ready: Promise<void>; setViewport(v: { min: number; max: number }): void; getViewport(): { min: number; max: number } };
declare const window: Window & { __create(box: HTMLElement, o: Opts): Handle; __errors: string[]; __h: Record<string, Handle> };

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/chart.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

/** Makes a 520x220 chart in a new box under `id`, waits for its first picture. */
async function make(page: Page, id: string, options: Opts) {
  await page.evaluate(
    async ([id, options]) => {
      const box = document.createElement("div");
      box.id = id;
      box.style.cssText = "width:520px;height:220px";
      document.body.append(box);
      const h = window.__create(box, { ...options, width: 520, height: 220 });
      (window.__h ??= {})[id] = h;
      await h.ready;
      for (let i = 0; i < 6; i++) await new Promise(requestAnimationFrame);
    },
    [id, options] as const,
  );
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
}

const frames = (page: Page) => page.evaluate(async () => { for (let i = 0; i < 6; i++) await new Promise(requestAnimationFrame); });

/** Scans the chart's first canvas: columns/rows holding a colour (as [r,g,b]), plus a hash of every pixel. */
const scan = (page: Page, id: string, rgb: [number, number, number][] = []) =>
  page.evaluate(
    ([id, rgb]) => {
      const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
      const r = devicePixelRatio;
      const { data } = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height);
      const near = (i: number, c: number[]) =>
        data[i + 3] > 200 && Math.abs(data[i] - c[0]) + Math.abs(data[i + 1] - c[1]) + Math.abs(data[i + 2] - c[2]) < 40;
      let hash = 0;
      for (let i = 0; i < data.length; i++) hash = (hash * 31 + data[i]) | 0;
      const out = rgb.map((c) => {
        const cols = new Set<number>();
        let top = Infinity;
        for (let i = 0; i < data.length; i += 4)
          if (near(i, c)) {
            cols.add((i / 4) % canvas.width);
            top = Math.min(top, Math.floor(i / 4 / canvas.width));
          }
        // runs of columns, in CSS pixels
        const runs: [number, number][] = [];
        for (const x of [...cols].sort((a, b) => a - b)) {
          const last = runs[runs.length - 1];
          if (last && last[1] === x) last[1] = x + 1;
          else runs.push([x, x + 1]);
        }
        return { runs: runs.map(([a, b]) => [a / r, b / r]), top: top / r };
      });
      // the y axis: the column with most axis-grey pixels
      const counts = new Map<number, number>();
      for (let i = 0; i < data.length; i += 4) if (near(i, [0x4a, 0x55, 0x68])) counts.set((i / 4) % canvas.width, (counts.get((i / 4) % canvas.width) ?? 0) + 1);
      const axis = [...counts.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? 0;
      return { out, hash, axis: axis / r, width: canvas.width / r };
    },
    [id, rgb] as const,
  );

const BLUE: [number, number, number] = [0x2c, 0x52, 0x82];
const ORANGE: [number, number, number] = [0xd9, 0x62, 0x1e];
const names = ["a", "b", "c", "d", "e", "f"];

test("a mixed chart draws bars and a line", async ({ page }) => {
  // the line stays low (20), so it crosses inside every bar (40 to 80)
  await make(page, "m1", {
    series: [
      { type: "bar", y: [40, 60, 50, 80, 55, 70] },
      { type: "line", y: [20, 21, 20, 21, 20, 21] },
    ],
    xAxis: { categories: names },
  });
  const { out } = await scan(page, "m1", [BLUE, ORANGE]);
  const [bars, line] = out;
  expect(bars.runs.length).toBe(6);
  expect(line.runs.length).toBeGreaterThan(0);
  // the line spans the plot, from the first bar to the last
  expect(line.runs[0][0]).toBeLessThan(bars.runs[1][0]);
  expect(line.runs[line.runs.length - 1][1]).toBeGreaterThan(bars.runs[4][1]);
  // the line colour is present in the middle of a bar, so the line is over the bars, not under them
  const mid = (bars.runs[3][0] + bars.runs[3][1]) / 2;
  const hit = await page.evaluate((mid) => {
    const c = document.querySelector<HTMLCanvasElement>("#m1 canvas")!;
    const r = devicePixelRatio;
    const d = c.getContext("2d")!.getImageData(Math.floor(mid * r), 0, 1, c.height).data;
    const rows = { blue: [] as number[], orange: [] as number[] };
    for (let y = 0; y < c.height; y++) {
      const [R, B, A] = [d[4 * y], d[4 * y + 2], d[4 * y + 3]];
      if (A > 200 && B - R > 40) rows.blue.push(y);
      if (A > 200 && R - B > 100 && R > 180) rows.orange.push(y);
    }
    return rows;
  }, mid);
  expect(hit.orange.length).toBeGreaterThan(0);
  expect(Math.min(...hit.blue)).toBeLessThan(Math.min(...hit.orange)); // bar above the line
  expect(Math.max(...hit.blue)).toBeGreaterThan(Math.max(...hit.orange)); // and below it
});

/** The whole extent on a category axis is [-0.5, n - 0.5]; with a wider line on value axes, the line's. */
test("a request equal to the whole extent draws what no request draws", async ({ page }) => {
  const same = async (id: string, options: Opts, extent: { min: number; max: number }) => {
    await make(page, `${id}-none`, options);
    await make(page, `${id}-whole`, { ...options, viewport: extent });
    const [a, b] = [await scan(page, `${id}-none`), await scan(page, `${id}-whole`)];
    expect(a.hash).toBe(b.hash);
  };
  const bars = { type: "bar", y: [40, 60, 50, 80, 55, 70] };
  await same("cat", { series: [bars, { type: "line", y: [20, 21, 20, 21, 20, 21] }], xAxis: { categories: names } }, { min: -0.5, max: 5.5 });
  await same(
    "wide",
    {
      series: [
        { type: "bar", x: [0, 1, 2, 3, 4], y: [40, 60, 50, 80, 55] },
        { type: "line", x: [0, 10], y: [20, 30] },
      ],
      xAxis: { type: "value" },
    },
    { min: -0.5, max: 10 },
  );
});

test("zoom keeps y fitted and bars clamped", async ({ page }) => {
  await make(page, "z", {
    series: [
      { type: "bar", y: [80, 90, 70, 85, 20, 10, 20, 15, 12, 18] },
      { type: "line", y: [40, 45, 35, 42, 10, 5, 10, 7, 6, 9] },
    ],
    xAxis: { categories: ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"] },
  });
  const whole = await scan(page, "z", [BLUE]);
  await page.evaluate(() => window.__h.z.setViewport({ min: 4.2, max: 9.5 }));
  await expect.poll(async () => (await scan(page, "z")).hash).not.toBe(whole.hash);
  await frames(page);
  const zoomed = await scan(page, "z", [BLUE]);
  const [bars] = zoomed.out;
  // the tallest visible bar (20) now reaches the top, as the tallest (90) did before: y refitted
  expect(Math.abs(bars.top - whole.out[0].top)).toBeLessThanOrEqual(2);
  // the bar cut by the window edge stops at the y axis, the last one stays inside the canvas
  expect(bars.runs[0][0]).toBeGreaterThanOrEqual(zoomed.axis - 1);
  expect(bars.runs[bars.runs.length - 1][1]).toBeLessThanOrEqual(zoomed.width);
  expect(bars.runs.length).toBeGreaterThanOrEqual(5);
  expect(bars.runs.length).toBeLessThanOrEqual(6);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("a single bar with a legend shows the legend", async ({ page }) => {
  await make(page, "l", { series: [{ type: "bar", name: "Revenue", y: [3, 7, 5] }], xAxis: { categories: ["a", "b", "c"] }, legend: true });
  const legend = page.locator("#l [aria-label=legend] canvas");
  await expect(legend).toHaveCount(1);
  await expect(page.locator("#l [aria-label=legend] canvas")).toHaveAttribute("aria-label", /Revenue/);
  // the legend mark of a bar is a filled block of the series colour
  const blue = await page.evaluate(() => {
    const c = document.querySelector<HTMLCanvasElement>("#l [aria-label=legend] canvas")!;
    const d = c.getContext("2d")!.getImageData(0, 0, c.width, c.height).data;
    let n = 0;
    for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 200 && d[i + 2] - d[i] > 40) n++;
    return n / devicePixelRatio ** 2;
  });
  expect(blue).toBeGreaterThan(60); // 12 x 8 = 96 px
});

/** Pixels of the chart canvas by column: see-through series blue (the fill) and solid series blue (the line). */
const fill = (page: Page, id: string) =>
  page.evaluate((id) => {
    const c = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
    const { data } = c.getContext("2d")!.getImageData(0, 0, c.width, c.height);
    const blue = (i: number) => Math.abs(data[i] - 0x2c) < 12 && Math.abs(data[i + 1] - 0x52) < 12 && Math.abs(data[i + 2] - 0x82) < 12;
    let count = 0;
    let left = c.width;
    for (let i = 0; i < data.length; i += 4)
      if (blue(i) && data[i + 3] > 40 && data[i + 3] < 90) {
        count++;
        left = Math.min(left, (i / 4) % c.width);
      }
    // the middle column, top to bottom: f fill, l line
    const x = Math.floor(c.width / 2);
    let middle = "";
    for (let y = 0; y < c.height; y++) {
      const i = 4 * (y * c.width + x);
      if (blue(i)) middle += data[i + 3] > 200 ? "l" : data[i + 3] > 40 && data[i + 3] < 90 ? "f" : "";
    }
    return { count, left: left / devicePixelRatio, middle };
  }, id);

test("an area chart fills under its line, inside the plot, until it is hidden", async ({ page }) => {
  await make(page, "a1", { series: [{ type: "area", name: "a", y: [2, 4, 3] }, { type: "line", name: "b", y: [1, 1.5, 1] }] });
  const drawn = await fill(page, "a1");
  expect(drawn.count).toBeGreaterThan(1000);
  // nothing filled above the line, the fill below it
  expect(drawn.middle).toMatch(/^l+f+$/);
  expect(await page.evaluate(() => (window.__h.a1 as unknown as { getLegendItems(): { kind: string }[] }).getLegendItems()[0]!.kind)).toBe("area");

  const { axis } = await scan(page, "a1");
  await page.evaluate(() => window.__h.a1.setViewport({ min: 0.5, max: 1.5 }));
  await frames(page);
  const zoomed = await fill(page, "a1");
  expect(zoomed.count).toBeGreaterThan(1000);
  expect(zoomed.left).toBeGreaterThanOrEqual(axis);

  await page.locator('#a1 [aria-label=legend] button:not([aria-label^="Scroll legend"])').first().click();
  await frames(page);
  expect((await fill(page, "a1")).count).toBe(0);
});

test("a scatter chart draws a dot per point, zooms and hides", async ({ page }) => {
  // ten points, x in no order (fewer than six cannot be zoomed)
  await make(page, "s1", {
    series: [{ type: "scatter", name: "a", x: [9, 1, 5, 3, 7, 0, 2, 4, 6, 8], y: [2, 4, 3, 5, 2, 3, 4, 2, 5, 3] }, { type: "line", name: "b", x: [0, 9], y: [1, 1] }],
  });
  const blue = async () => (await scan(page, "s1", [BLUE])).out[0]!.runs;
  // the legend mark is outside the plot canvas: only the dots are blue, nothing between them
  const dots = await blue();
  expect(dots.length).toBe(10);
  for (const [from, to] of dots) expect(to - from).toBeLessThanOrEqual(7);

  const { axis } = await scan(page, "s1");
  await page.evaluate(() => window.__h.s1.setViewport({ min: 3.5, max: 9 }));
  await frames(page);
  const zoomed = await blue();
  expect(zoomed.length).toBe(6);
  expect(zoomed[0]![0]).toBeGreaterThanOrEqual(axis - 4);

  await page.locator('#s1 [aria-label=legend] button:not([aria-label^="Scroll legend"])').first().click();
  await frames(page);
  expect(await blue()).toEqual([]);
});

// candlestick colours: rising #0A9E86, falling #C4262E
const UP: [number, number, number] = [0x0a, 0x9e, 0x86];
const DOWN: [number, number, number] = [0xc4, 0x26, 0x2e];
// twelve candles, rising and falling in turn: enough that a zoom is not refused
const twelve = (f: (i: number) => number) => Array.from({ length: 12 }, (_, i) => f(i));
const candles = { type: "candlestick", name: "Price", open: twelve(() => 12), high: twelve(() => 17), low: twelve(() => 8), y: twelve((i) => (i % 2 ? 10 : 15)) };
const flat = { type: "line", name: "Mean", y: twelve(() => 9) };
/** Every candle's width, left to right, whatever its colour. */
const widths = async (page: Page, id: string) => {
  const { out } = await scan(page, id, [UP, DOWN]);
  return [...out[0].runs, ...out[1].runs].sort((a, b) => a[0] - b[0]).map(([a, b]) => b - a);
};
const whole = (w: number[]) => Math.max(...w) - Math.min(...w) <= 1;

test("candles draw in both colours and end candles stay whole", async ({ page }) => {
  await make(page, "c1", { series: [candles, flat] });
  const { out } = await scan(page, "c1", [UP, DOWN]);
  expect(out[0].runs.length).toBe(6);
  expect(out[1].runs.length).toBe(6);
  const before = await widths(page, "c1");
  expect(whole(before), String(before)).toBe(true);
  // zoom in, then back to the whole extent: the same picture, so nothing was cut
  const start = await scan(page, "c1");
  const extent = await page.evaluate(() => window.__h.c1.getViewport());
  await page.evaluate(() => window.__h.c1.setViewport({ min: 2, max: 9 }));
  await expect.poll(async () => (await scan(page, "c1")).hash).not.toBe(start.hash);
  await page.evaluate((v) => window.__h.c1.setViewport(v), extent);
  await expect.poll(async () => (await scan(page, "c1")).hash).toBe(start.hash);
});

test("hiding the line keeps the end candles whole, hiding the candles removes them", async ({ page }) => {
  await make(page, "c2", { series: [candles, flat], legend: true });
  const entry = page.locator('#c2 [aria-label=legend] button:not([aria-label^="Scroll legend"])');
  await entry.nth(1).click();
  await frames(page);
  const w = await widths(page, "c2");
  expect(w).toHaveLength(12);
  expect(whole(w), String(w)).toBe(true);
  await entry.nth(1).click();
  await entry.nth(0).click();
  await expect.poll(async () => (await widths(page, "c2")).length).toBe(0);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

// heatmap colours: the two ends of the sequential scale and its middle
const LOW: [number, number, number] = [0xef, 0xf3, 0xff];
const HIGH: [number, number, number] = [0x08, 0x51, 0x9c];
const MID: [number, number, number] = [0x7c, 0xa2, 0xce];
// only the end values, so the middle colour can come from the colour key alone
const heat = { type: "heatmap", name: "Load", columns: 2, y: [0, 10, 10, 0], rows: ["a", "b"] };

test("heatmap cells take the scale's colours and the key is drawn", async ({ page }) => {
  await make(page, "h1", { series: [heat] });
  await make(page, "h2", { series: [heat], legend: false });
  const { out } = await scan(page, "h1", [LOW, HIGH, MID]);
  expect(out[0].runs.length).toBeGreaterThan(0);
  expect(out[1].runs.length).toBeGreaterThan(0);
  expect(out[2].runs.length).toBe(1);
  expect((await scan(page, "h2", [MID])).out[0].runs.length).toBe(0);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("setViewport changes no pixel of a heatmap", async ({ page }) => {
  await make(page, "h3", { series: [heat] });
  const before = await scan(page, "h3");
  await page.evaluate(() => window.__h.h3.setViewport({ min: 0, max: 0.5 }));
  await frames(page);
  expect((await scan(page, "h3")).hash).toBe(before.hash);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

// a large grid is drawn as one image: it must be the picture that filling each cell gives
test("a large heatmap has the same pixels with and without the image shortcut", async ({ page }) => {
  // 6,000 cells of uneven sizes, a gap in every seventh
  const big = { type: "heatmap", name: "l", columns: 100, y: Array.from({ length: 6000 }, (_, i) => (i % 7 ? (i * 37) % 101 : NaN)) };
  const pixels = (id: string) => page.evaluate((id) => document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!.toDataURL(), id);
  await page.evaluate(() => {
    const draw = CanvasRenderingContext2D.prototype.drawImage;
    Object.assign(window, { __images: 0 });
    CanvasRenderingContext2D.prototype.drawImage = function (this: CanvasRenderingContext2D, ...a: unknown[]) {
      (window as unknown as { __images: number }).__images++;
      return (draw as (...a: unknown[]) => void).apply(this, a);
    };
  });
  const images = () => page.evaluate(() => (window as unknown as { __images: number }).__images);
  await make(page, "s1", { series: [big] });
  expect(await images()).toBeGreaterThan(0);
  await page.evaluate(() => Object.assign(window, { OffscreenCanvas: undefined, __images: 0 }));
  await make(page, "s2", { series: [big] });
  expect(await images()).toBe(0);
  expect((await pixels("s1")) === (await pixels("s2"))).toBe(true);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("pie slices take their colours and the donut's hole is empty", async ({ page }) => {
  // two equal halves: the first on the right, the second on the left
  await make(page, "p1", { series: [{ type: "pie", names: ["a", "b"], y: [1, 1], innerRadius: 0.6 }], legend: false });
  const { out } = await scan(page, "p1", [
    [0x2c, 0x52, 0x82],
    [0xd9, 0x62, 0x1e],
  ]);
  expect(out[0]!.runs[0]![0]).toBeGreaterThanOrEqual(259);
  expect(out[1]!.runs[0]![0]).toBeLessThan(259);
  const centre = await page.evaluate(() => {
    const c = document.querySelector<HTMLCanvasElement>("#p1 canvas")!;
    return c.getContext("2d")!.getImageData(c.width / 2, c.height / 2, 1, 1).data[3];
  });
  expect(centre).toBe(0);
});
