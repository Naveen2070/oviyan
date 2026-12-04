import { expect, test, type Page } from "@playwright/test";

type Live = { getViewport(): { min: number; max: number }; setViewport(w: { min: number; max: number }): void };
declare const window: Window & { __barZoom: Live };

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/chart.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

/** The runs of columns that hold the bar colour (#2C5282), as [start, end) in CSS pixels, and the canvas width. */
const bars = (page: Page, id: string) =>
  page.evaluate((id) => {
    const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
    const r = devicePixelRatio;
    const data = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data;
    const runs: [number, number][] = [];
    for (let x = 0; x < canvas.width; x++) {
      let on = false;
      for (let y = 0; y < canvas.height && !on; y++) {
        const i = 4 * (y * canvas.width + x);
        on = data[i + 3] > 200 && data[i + 2] - data[i] > 40; // blue: not the grey grid, axes or text
      }
      const last = runs[runs.length - 1];
      if (on && last && last[1] === x) last[1] = x + 1;
      else if (on) runs.push([x, x + 1]);
    }
    return { runs: runs.map(([a, b]) => [a / r, b / r]), width: canvas.width / r };
  }, id);

test("value-axis bars sit at their x and stay inside the plot", async ({ page }) => {
  const { runs, width } = await bars(page, "bar-value");
  expect(runs).toHaveLength(5); // x = 0, 1, 4, 5, 9
  expect(runs[0][0]).toBeGreaterThan(10); // right of the left edge, past the y axis labels
  expect(runs[4][1]).toBeLessThan(width);
  const starts = runs.map((r) => r[0]);
  const gaps = starts.slice(1).map((s, i) => s - starts[i]);
  // one unit of x is one slot: the spacing is 1, 3, 1, 4 slots
  const slot = (starts[4] - starts[0]) / 9; // x runs 0 to 9
  [1, 3, 1, 4].forEach((n, i) => expect(Math.abs(gaps[i] - n * slot)).toBeLessThan(1.5));
});

test("category bars keep a gap to the plot edges", async ({ page }) => {
  const { runs } = await bars(page, "bar");
  expect(runs).toHaveLength(5);
  const widths = runs.map((r) => r[1] - r[0]);
  const slot = runs[1][0] - runs[0][0];
  expect(Math.abs(widths[0] / slot - 0.8)).toBeLessThan(0.06); // padding is inside the slot
});

test("bar width stays constant in x units while zooming, and only the bars in the window are drawn", async ({ page }) => {
  await page.locator("#bar-zoom").scrollIntoViewIfNeeded();
  const whole = await bars(page, "bar-zoom");
  expect(whole.runs).toHaveLength(60);
  const width = (r: number[][]) => r[5][1] - r[5][0];
  // the extent is 60 x units wide (59 bars and half a slot either side); 20 of them show: three times the width
  await page.evaluate(() => window.__barZoom.setViewport({ min: 20, max: 40 }));
  await expect.poll(async () => (await bars(page, "bar-zoom")).runs.length).toBeLessThan(30);
  const zoomed = await bars(page, "bar-zoom");
  expect(zoomed.runs.length).toBeGreaterThanOrEqual(20);
  expect(zoomed.runs.length).toBeLessThanOrEqual(22);
  expect(Math.abs(width(zoomed.runs) / width(whole.runs) - 3)).toBeLessThan(0.4);
  expect(zoomed.runs[0][0]).toBeGreaterThanOrEqual(0);
  expect(zoomed.runs[zoomed.runs.length - 1][1]).toBeLessThanOrEqual(zoomed.width);
});

test("a wheel zooms an interactive bar chart and a double click shows every bar again", async ({ page }) => {
  const canvas = page.locator("#bar-zoom canvas");
  await canvas.scrollIntoViewIfNeeded();
  const b = (await canvas.boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.wheel(0, -400);
  const span = () => page.evaluate(() => window.__barZoom.getViewport()).then((v) => v.max - v.min);
  await expect.poll(span).toBeLessThan(60);
  await page.mouse.dblclick(b.x + b.width / 2, b.y + b.height / 2);
  await expect.poll(() => page.evaluate(() => window.__barZoom.getViewport())).toMatchObject({ min: -0.5, max: 59.5 });
  await expect.poll(async () => (await bars(page, "bar-zoom")).runs.length).toBe(60);
});
