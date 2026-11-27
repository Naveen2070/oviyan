import { expect, test, type Page } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/chart.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

const look = (page: Page, id: string) =>
  page.evaluate((id) => {
    const container = document.getElementById(id)!;
    const canvas = container.querySelector("canvas")!;
    const data = canvas.width ? canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data : [];
    let painted = 0;
    for (let i = 3; i < data.length; i += 4) if (data[i] > 0) painted++;
    const { width, height } = canvas.getBoundingClientRect();
    return { painted, width, height, backing: canvas.width, ratio: devicePixelRatio, box: container.offsetHeight };
  }, id);

for (const id of ["line", "bar"]) {
  test(`${id} chart fills the content box`, async ({ page }) => {
    const got = await look(page, id);
    expect(got).toMatchObject({ width: 320, height: 180, backing: 320 * got.ratio, box: 200 });
    expect(got.painted).toBeGreaterThan(500);
  });
}

test("an auto-height box with padding does not grow", async ({ page }) => {
  expect((await look(page, "auto")).box).toBe(20);
});

test("a box holding a title settles at one size", async ({ page }) => {
  // padding 20 + title 40 + a chart as tall as the title
  const got = await look(page, "titled");
  expect([got.box, got.height]).toEqual([100, 40]);
});

test("no errors", async ({ page }) => {
  expect(await page.evaluate(() => (window as unknown as { __errors: string[] }).__errors)).toEqual([]);
});
