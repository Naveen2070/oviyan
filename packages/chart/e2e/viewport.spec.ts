import { expect, test, type Page } from "@playwright/test";

type Zoomed = { setViewport(v: { min: number; max: number }): void; getViewport(): { min: number; max: number; seq: number } };
declare const window: Window & { __zoomed: Zoomed; __errors: string[] };

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/chart.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

/** The alpha of every device pixel in the band below the plot, where the x labels are drawn. */
const labelBand = (page: Page, id: string) =>
  page.evaluate((id) => {
    const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
    const r = devicePixelRatio;
    const data = canvas.getContext("2d")!.getImageData(0, 156 * r, canvas.width, canvas.height - 156 * r).data;
    return Array.from({ length: data.length / 4 }, (_, i) => data[4 * i + 3]);
  }, id);

/** Where the series colour (#2C5282) is, in device pixels, and the canvas size. */
const lineBox = (page: Page, id: string) =>
  page.evaluate((id) => {
    const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
    const { data } = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height);
    const box = { left: Infinity, right: -Infinity, top: Infinity, bottom: -Infinity };
    for (let i = 0; i < data.length; i += 4) {
      if (Math.abs(data[i] - 0x2c) + Math.abs(data[i + 1] - 0x52) + Math.abs(data[i + 2] - 0x82) < 40 && data[i + 3] > 200) {
        const [x, y] = [(i / 4) % canvas.width, Math.floor(i / 4 / canvas.width)];
        box.left = Math.min(box.left, x);
        box.right = Math.max(box.right, x);
        box.top = Math.min(box.top, y);
        box.bottom = Math.max(box.bottom, y);
      }
    }
    return { ...box, width: canvas.width, height: canvas.height, ratio: devicePixelRatio };
  }, id);

test("a window changes the tick labels", async ({ page }) => {
  const [whole, zoomed] = [await labelBand(page, "wave"), await labelBand(page, "wave-zoom")];
  expect(zoomed.filter((a) => a > 0).length).toBeGreaterThan(100);
  expect(zoomed).not.toEqual(whole);
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("the line is drawn inside the plot, across it", async ({ page }) => {
  for (const id of ["wave", "wave-zoom"]) {
    const b = await lineBox(page, id);
    const margin = 20 * b.ratio; // the y labels on the left and the x labels below stay clear
    expect(b.left, id).toBeGreaterThanOrEqual(margin);
    expect(b.bottom, id).toBeLessThan(b.height - margin);
    expect(b.right - b.left, id).toBeGreaterThan(0.8 * (b.width - margin));
  }
});

test("setViewport redraws the window, and the engine reports it", async ({ page }) => {
  const before = await labelBand(page, "wave-zoom");
  await page.evaluate(() => window.__zoomed.setViewport({ min: 10, max: 50 }));
  await expect.poll(async () => await labelBand(page, "wave-zoom")).not.toEqual(before);
  expect(await page.evaluate(() => window.__zoomed.getViewport())).toMatchObject({ min: 10, max: 50 });
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});
