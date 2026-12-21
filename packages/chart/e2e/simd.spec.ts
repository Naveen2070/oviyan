// The engine ships twice: a SIMD file for browsers that run it and a scalar one for the rest.
import { expect, test, type Page } from "@playwright/test";

const PAGE = "http://127.0.0.1:5190/e2e/inline.html";

interface Harness {
  draw(): void;
  __errors: number[];
}

const draw = (page: Page) => page.evaluate(() => (window as unknown as Harness).draw());
const errors = (page: Page) => page.evaluate(() => (window as unknown as Harness).__errors);

/** The smaller of the two canvases' painted pixel counts. */
const painted = (page: Page) =>
  page.evaluate(() =>
    Math.min(
      ...["line", "bar"].map((id) => {
        const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`);
        if (!canvas?.width) return 0;
        const data = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data;
        return data.filter((v, i) => i % 4 === 3 && v > 0).length;
      }),
    ),
  );

/** The .wasm files the page asks for, by name, in order. */
function watchWasm(page: Page): string[] {
  const names: string[] = [];
  page.on("request", (r) => r.url().endsWith(".wasm") && names.push(r.url().split("/").pop()!));
  return names;
}

test("loads the SIMD file where the browser can run it", async ({ page }) => {
  const files = watchWasm(page);
  await page.goto(PAGE);
  await draw(page);

  await expect.poll(() => painted(page)).toBeGreaterThan(500);
  expect(files).toEqual(["oviyan_ffi_bg.simd.wasm"]);
  expect(await errors(page)).toEqual([]);
});

test("loads the scalar file when the browser cannot run SIMD", async ({ page }) => {
  await page.addInitScript(() => {
    WebAssembly.validate = () => false;
  });
  const files = watchWasm(page);
  await page.goto(PAGE);
  await draw(page);

  await expect.poll(() => painted(page)).toBeGreaterThan(500);
  expect(files).toEqual(["oviyan_ffi_bg.wasm"]);
  expect(await errors(page)).toEqual([]);
});

test("falls back to the scalar file when the SIMD file cannot be loaded", async ({ page }) => {
  await page.route("**/*.simd.wasm", (route) => route.abort());
  const files = watchWasm(page);
  await page.goto(PAGE);
  await draw(page);

  await expect.poll(() => painted(page)).toBeGreaterThan(500);
  expect(files).toEqual(["oviyan_ffi_bg.simd.wasm", "oviyan_ffi_bg.wasm"]);
  expect(await errors(page)).toEqual([]);
});

test("falls back to the scalar file when the SIMD file is not a valid module", async ({ page }) => {
  await page.route("**/*.simd.wasm", (route) => route.fulfill({ body: "not wasm", contentType: "application/wasm" }));
  const files = watchWasm(page);
  await page.goto(PAGE);
  await draw(page);

  await expect.poll(() => painted(page)).toBeGreaterThan(500);
  expect(files).toEqual(["oviyan_ffi_bg.simd.wasm", "oviyan_ffi_bg.wasm"]);
  expect(await errors(page)).toEqual([]);
});
