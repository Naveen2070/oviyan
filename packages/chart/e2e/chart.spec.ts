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

test("two series are drawn in the first two palette colours", async ({ page }) => {
  const found = await page.evaluate(() => {
    const canvas = document.querySelector<HTMLCanvasElement>("#two canvas")!;
    const data = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data;
    const near = (rgb: number[]) => {
      let n = 0;
      for (let i = 0; i < data.length; i += 4) {
        if (data[i + 3] > 200 && rgb.every((v, c) => Math.abs(data[i + c] - v) <= 40)) n++;
      }
      return n;
    };
    // the palette's first two entries (docs/adr/0006-legend.md)
    return { first: near([0x2c, 0x52, 0x82]), second: near([0xd9, 0x62, 0x1e]), label: canvas.ariaLabel };
  });
  expect(found.first).toBeGreaterThan(50);
  expect(found.second).toBeGreaterThan(50);
  expect(found.label).toBe("line chart, 2 series");
});

test("two axes label both sides and colour their units", async ({ page }) => {
  const found = await page.evaluate(() => {
    const canvas = document.querySelector<HTMLCanvasElement>("#axes canvas")!;
    const ratio = devicePixelRatio;
    /** Pixels of a CSS pixel rectangle that pass `test`. */
    const count = (x: number, y: number, w: number, h: number, test: (rgba: Uint8ClampedArray) => boolean) => {
      const data = canvas.getContext("2d")!.getImageData(x * ratio, y * ratio, w * ratio, h * ratio).data;
      let n = 0;
      for (let i = 0; i < data.length; i += 4) if (test(data.subarray(i, i + 4))) n++;
      return n;
    };
    const dark = (p: Uint8ClampedArray) => p[3] > 100 && p[0] < 90 && p[1] < 90 && p[2] < 90;
    const near = (rgb: number[]) => (p: Uint8ClampedArray) => p[3] > 150 && rgb.every((v, c) => Math.abs(p[c] - v) <= 40);
    const width = canvas.getBoundingClientRect().width;
    return {
      // the number labels, below the unit row
      left: count(0, 30, 30, 120, dark),
      right: count(width - 30, 30, 30, 120, dark),
      // the units, in the palette colour of each axis's series
      volts: count(0, 0, 40, 24, near([0x2c, 0x52, 0x82])),
      amps: count(width - 40, 0, 40, 24, near([0xd9, 0x62, 0x1e])),
    };
  });
  expect(found.left).toBeGreaterThan(20);
  expect(found.right).toBeGreaterThan(20);
  expect(found.volts).toBeGreaterThan(5);
  expect(found.amps).toBeGreaterThan(5);
});

test("no errors", async ({ page }) => {
  expect(await page.evaluate(() => (window as unknown as { __errors: string[] }).__errors)).toEqual([]);
});
