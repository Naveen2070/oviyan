// Expected values come from crates/oviyan-core/tests/golden/line_basic.txt and the draw rules, in
// CSS pixels. Never copy observed colours into this file.
import { expect, test, type Page } from "@playwright/test";

const TOLERANCE = 8;

/** RGBA of every device pixel in a CSS-pixel box; a point is a box of zero size. */
function pixels(page: Page, x: number, y: number, w = 0, h = 0): Promise<number[][]> {
  return page.evaluate(
    ([x, y, w, h]) => {
      const canvas = document.getElementById("chart") as HTMLCanvasElement;
      const r = window.devicePixelRatio;
      const data = canvas
        .getContext("2d")!
        .getImageData(Math.floor(x * r), Math.floor(y * r), Math.max(1, Math.floor(w * r)), Math.max(1, Math.floor(h * r))).data;
      return Array.from({ length: data.length / 4 }, (_, i) => Array.from(data.subarray(4 * i, 4 * i + 4)));
    },
    [x, y, w, h],
  );
}

async function expectColour(page: Page, x: number, y: number, want: number[]) {
  const [got] = await pixels(page, x, y);
  want.forEach((v, i) => expect(Math.abs(got[i] - v), `channel ${i} of ${got}`).toBeLessThanOrEqual(TOLERANCE));
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/harness.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
});

test("background stays transparent", async ({ page }) => {
  expect((await pixels(page, 2, 2))[0][3]).toBe(0);
});

test("y axis is a crisp hairline", async ({ page }) => {
  await expectColour(page, 33.5, 100, [0x4a, 0x55, 0x68, 255]);
});

test("grid line", async ({ page }) => {
  await expectColour(page, 300, 92.5, [0xe2, 0xe8, 0xf0, 255]);
});

test("series passes through its segment", async ({ page }) => {
  // middle of the segment (92.13,82.85)-(106.76,32.36)
  const [[r, , b, a]] = await pixels(page, 99.475, 57.5);
  expect(a).toBeGreaterThan(128);
  expect(b - r).toBeGreaterThan(40);
});

test("the label 100 is drawn left of the axis", async ({ page }) => {
  const box = await pixels(page, 12, 5, 17, 11);
  expect(box.some((p) => p[3] > 0)).toBe(true);
});

test("nothing is drawn left of the labels", async ({ page }) => {
  const box = await pixels(page, 0, 60, 5, 10);
  expect(box.every((p) => p[3] === 0)).toBe(true);
});
