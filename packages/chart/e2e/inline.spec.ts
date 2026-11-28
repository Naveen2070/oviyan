// The inline entry carries the engine inside a script, for hosts whose bundler cannot ship the file.
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";

const PAGE = "http://127.0.0.1:5190/e2e/inline.html";

interface Harness {
  draw(): void;
  initInline(): Promise<void>;
  __errors: number[];
}

const draw = (page: Page) => page.evaluate(() => (window as unknown as Harness).draw());
const initInline = (page: Page) => page.evaluate(() => (window as unknown as Harness).initInline());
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

test("draws with the inline entry and fetches no .wasm file", async ({ page }) => {
  const fetched: string[] = [];
  page.on("request", (r) => r.url().endsWith(".wasm") && fetched.push(r.url()));
  await page.goto(PAGE);

  await initInline(page);
  await draw(page);

  await expect.poll(() => painted(page)).toBeGreaterThan(500);
  expect(fetched).toEqual([]);
  expect(await errors(page)).toEqual([]);
});

test("recovers when initInline follows a failed default load", async ({ page }) => {
  await page.route("**/*.wasm", (route) => route.abort());
  await page.goto(PAGE);
  await draw(page);
  await expect.poll(() => errors(page)).toContain(1001);

  await initInline(page);

  await expect.poll(() => painted(page)).toBeGreaterThan(500);
});

test("draws when the server sends the wrong type for .wasm", async ({ page }) => {
  const wasm = fileURLToPath(new URL("../dist/wasm/oviyan_ffi_bg.wasm", import.meta.url));
  await page.route("**/*.wasm", (route) => route.fulfill({ path: wasm, contentType: "application/octet-stream" }));
  await page.goto(PAGE);

  await draw(page);

  await expect.poll(() => painted(page)).toBeGreaterThan(500);
  expect(await errors(page)).toEqual([]);
});
