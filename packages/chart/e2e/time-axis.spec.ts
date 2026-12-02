import { expect, test, type Page } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/chart.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

/** The device pixels of the band below the plot, where the x labels are drawn (alpha only). */
const labelBand = (page: Page, id: string) =>
  page.evaluate((id) => {
    const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
    const r = devicePixelRatio;
    const data = canvas.getContext("2d")!.getImageData(0, 156 * r, canvas.width, canvas.height - 156 * r).data;
    return Array.from({ length: data.length / 4 }, (_, i) => data[4 * i + 3]);
  }, id);

test("a time axis draws without errors and its label area is not blank", async ({ page }) => {
  const band = await labelBand(page, "time");
  expect(band.filter((a) => a > 0).length).toBeGreaterThan(100);
  expect(await page.evaluate(() => (window as unknown as { __errors: string[] }).__errors)).toEqual([]);
});

test("an offset moves the labels", async ({ page }) => {
  const [utc, ist] = [await labelBand(page, "time"), await labelBand(page, "time-ist")];
  expect(ist).not.toEqual(utc);
});

test("a zone name moves the labels, and differs from a fixed IST offset", async ({ page }) => {
  const [utc, ny, ist] = [
    await labelBand(page, "time"),
    await labelBand(page, "time-ny"),
    await labelBand(page, "time-ist"),
  ];
  expect(ny).not.toEqual(utc);
  expect(ny).not.toEqual(ist);
  expect(await page.evaluate(() => (window as unknown as { __errors: string[] }).__errors)).toEqual([]);
});
