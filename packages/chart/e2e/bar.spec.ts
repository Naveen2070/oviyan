import { expect, test, type Page } from "@playwright/test";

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
