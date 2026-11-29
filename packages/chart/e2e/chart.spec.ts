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

test("a bottom legend draws below the chart", async ({ page }) => {
  const found = await page.evaluate(() => {
    const container = document.getElementById("legend")!;
    const [plot, items] = container.querySelectorAll("canvas");
    const data = items.getContext("2d")!.getImageData(0, 0, items.width, items.height).data;
    let marks = 0;
    // the first palette colour, which is not the text colour
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] > 200 && [0x2c, 0x52, 0x82].every((v, c) => Math.abs(data[i + c] - v) <= 20)) marks++;
    }
    const above = plot.getBoundingClientRect();
    const below = container.querySelector('[aria-label="legend"]')!.getBoundingClientRect();
    return { marks, gap: below.top - above.bottom, height: above.height + below.height, box: container.offsetHeight };
  });
  expect(found.marks).toBeGreaterThan(20);
  expect([found.gap, found.height, found.box]).toEqual([0, 180, 200]);
});

test("legend arrows scroll with no scrollbar", async ({ page }) => {
  const legend = page.locator("#legend");
  const view = legend.locator('[aria-label="legend"] > div');
  expect(await view.evaluate((e) => getComputedStyle(e).scrollbarWidth)).toBe("none");
  const up = legend.getByRole("button", { name: "Scroll legend up" });
  const down = legend.getByRole("button", { name: "Scroll legend down" });
  await expect(up).toBeDisabled();
  await down.click();
  await expect.poll(() => view.evaluate((e) => e.scrollTop)).toBeGreaterThan(0);
  await expect(up).toBeEnabled();
  // to the end, where the other arrow stops
  await view.evaluate((e) => e.scrollTo({ top: e.scrollHeight }));
  await expect(down).toBeDisabled();
});

for (const side of ["left", "right"] as const) {
  test(`a ${side} legend stands beside the chart and scrolls`, async ({ page }) => {
    const box = page.locator(`#${side}-legend`);
    const found = await box.evaluate((container) => {
      const plot = container.querySelector("canvas:not([aria-label^='Sensor'])")!.getBoundingClientRect();
      const legend = container.querySelector('[aria-label="legend"]')!.getBoundingClientRect();
      return { plot: plot.toJSON() as DOMRect, legend: legend.toJSON() as DOMRect };
    });
    const [first, second] = side === "left" ? [found.legend, found.plot] : [found.plot, found.legend];
    expect(second.left).toBe(first.right);
    expect([found.plot.width + found.legend.width, found.legend.width, found.legend.height]).toEqual([500, 140, 180]);
    const view = box.locator('[aria-label="legend"] > div');
    await box.getByRole("button", { name: "Scroll legend down" }).click();
    // six whole rows of 22
    await expect.poll(() => view.evaluate((e) => Math.round(e.scrollTop))).toBe(132);
  });
}

test("a line legend scrolls sideways with its arrows and the mouse wheel", async ({ page }) => {
  const legend = page.locator("#line-legend");
  const view = legend.locator('[aria-label="legend"] > div');
  expect(await view.evaluate((e) => e.clientHeight)).toBe(22);
  const at = () => view.evaluate((e) => e.scrollLeft);
  await view.hover();
  await page.mouse.wheel(0, 100);
  await expect.poll(at).toBeGreaterThan(0);
  const wheeled = await at();
  await legend.getByRole("button", { name: "Scroll legend right" }).click();
  await expect.poll(at).toBeGreaterThan(wheeled);
});

test("an arrow at its end keeps keyboard focus", async ({ page }) => {
  const legend = page.locator("#legend");
  const down = legend.getByRole("button", { name: "Scroll legend down" });
  await down.focus();
  await legend.locator('[aria-label="legend"] > div').evaluate((e) => e.scrollTo({ top: e.scrollHeight }));
  await expect(down).toBeDisabled();
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await expect(down).toBeFocused();
});

test("a wheel at the legend's end leaves the page where it is", async ({ page }) => {
  const view = page.locator('#legend [aria-label="legend"] > div');
  await view.evaluate((e) => e.scrollTo({ top: e.scrollHeight }));
  await view.hover();
  const where = () => page.evaluate(() => ({ at: scrollY, end: document.documentElement.scrollHeight - innerHeight }));
  const before = await where();
  expect(before.end).toBeGreaterThan(before.at + 200); // the page has room to move
  await page.mouse.wheel(0, 200);
  await page.waitForTimeout(500);
  expect((await where()).at).toBe(before.at);
});

test("legend false leaves the canvas alone", async ({ page }) => {
  const parts = await page.locator("#no-legend").evaluate((e) => [...e.children].map((c) => c.tagName));
  expect(parts).toEqual(["CANVAS"]);
  expect((await look(page, "no-legend")).height).toBe(180);
});

test("no errors", async ({ page }) => {
  expect(await page.evaluate(() => (window as unknown as { __errors: string[] }).__errors)).toEqual([]);
});
