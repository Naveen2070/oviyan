// Expected values come from crates/oviyan-core/tests/golden/line_basic.txt and the draw rules, in
// CSS pixels. Never copy observed colours into this file.
import { expect, test, type Page } from "@playwright/test";

const TOLERANCE = 8;

/** RGBA of every device pixel in a CSS-pixel box; a point is a box of zero size. */
function pixels(
  page: Page,
  x: number,
  y: number,
  w = 0,
  h = 0,
): Promise<number[][]> {
  return page.evaluate(
    ([x, y, w, h]) => {
      const canvas = document.getElementById("chart") as HTMLCanvasElement;
      const r = window.devicePixelRatio;
      const data = canvas
        .getContext("2d")!
        .getImageData(
          Math.floor(x * r),
          Math.floor(y * r),
          Math.max(1, Math.floor(w * r)),
          Math.max(1, Math.floor(h * r)),
        ).data;
      return Array.from({ length: data.length / 4 }, (_, i) =>
        Array.from(data.subarray(4 * i, 4 * i + 4)),
      );
    },
    [x, y, w, h],
  );
}

async function expectColour(page: Page, x: number, y: number, want: number[]) {
  const [got] = await pixels(page, x, y);
  want.forEach((v, i) =>
    expect(Math.abs(got[i] - v), `channel ${i} of ${got}`).toBeLessThanOrEqual(
      TOLERANCE,
    ),
  );
}

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/harness.html");
  await page.waitForFunction(
    () => (window as unknown as { __ready?: boolean }).__ready === true,
  );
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

// The exported SVG of the same golden, drawn by the browser with the same pinned font, against the
// player's canvas. Both are screenshots of an element on a white page, so both are composited alike.
test("the exported SVG matches the player's canvas", async ({ page }) => {
  await page.goto("/e2e/harness.html?list=line_basic&svg=1");
  await page.waitForFunction(
    () => (window as unknown as { __ready?: boolean }).__ready === true,
  );
  const [a, b] = await Promise.all([
    page.locator("#chart").screenshot(),
    page.locator("#svg svg").screenshot(),
  ]);
  const r = await page.evaluate(
    async ([pa, pb]) => {
      const load = async (b64: string) => {
        const bmp = await createImageBitmap(
          await (await fetch(`data:image/png;base64,${b64}`)).blob(),
        );
        const c = new OffscreenCanvas(bmp.width, bmp.height);
        const ctx = c.getContext("2d")!;
        ctx.drawImage(bmp, 0, 0);
        return ctx.getImageData(0, 0, bmp.width, bmp.height);
      };
      const [ia, ib] = await Promise.all([load(pa), load(pb)]);
      const dpr = window.devicePixelRatio;
      const { width: w, height: h } = ia;
      if (ib.width !== w || ib.height !== h)
        return { size: [w, h, ib.width, ib.height] };
      // text strips (CSS px): y labels left of the axis, x labels under it; the rest is compared pixel by pixel
      const strips = [
        [0, 0, 31, 155],
        [0, 155, 320, 25],
      ].map((s) => s.map((v) => v * dpr));
      const inStrip = (x: number, y: number) =>
        strips.some(
          ([sx, sy, sw, sh]) =>
            x >= sx && x < sx + sw && y >= sy && y < sy + sh,
        );
      let differing = 0;
      let compared = 0;
      const ink = (img: ImageData, [sx, sy, sw, sh]: number[]) => {
        let [x0, y0, x1, y1] = [Infinity, Infinity, -1, -1];
        for (let y = sy; y < sy + sh; y++)
          for (let x = sx; x < sx + sw; x++) {
            const i = 4 * (y * w + x);
            if (Math.min(img.data[i], img.data[i + 1], img.data[i + 2]) < 128)
              [x0, y0, x1, y1] = [
                Math.min(x0, x),
                Math.min(y0, y),
                Math.max(x1, x),
                Math.max(y1, y),
              ];
          }
        return [x0, y0, x1, y1].map((v) => v / dpr);
      };
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++) {
          if (inStrip(x, y)) continue;
          compared++;
          const i = 4 * (y * w + x);
          if (
            [0, 1, 2].some((k) => Math.abs(ia.data[i + k] - ib.data[i + k]) > 8)
          )
            differing++;
        }
      return {
        compared,
        differing,
        boxes: strips.map((s) => [ink(ia, s), ink(ib, s)]),
      };
    },
    [a.toString("base64"), b.toString("base64")],
  );
  expect(r.size, "same size").toBeUndefined();
  expect(
    r.differing! / r.compared!,
    "differing pixels outside the text strips",
  ).toBeLessThanOrEqual(0.01);
  for (const [canvas, svg] of r.boxes!) {
    expect(canvas[2], "the strip has ink").toBeGreaterThan(0);
    // left and right edges within 1 px; the SVG baselines (docs/svg-export.md) put the ink up to a third of an em away
    canvas.forEach((v: number, i: number) =>
      expect(Math.abs(v - svg[i]), `text box edge ${i}`).toBeLessThanOrEqual(
        i % 2 === 0 ? 1 : 4,
      ),
    );
  }
});
