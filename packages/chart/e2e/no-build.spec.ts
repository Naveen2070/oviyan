// The built package must work from a plain <script type="module"> and a static file server.
import { expect, test } from "@playwright/test";

const SERVER = "http://127.0.0.1:5190";

test("draws without any build tool", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(error.message));
  page.on("response", (r) => r.status() >= 400 && !r.url().endsWith("favicon.ico") && problems.push(`${r.status()} ${r.url()}`));
  const wasm = page.waitForResponse((r) => r.url().endsWith(".wasm"));

  await page.goto(`${SERVER}/e2e/no-build.html`);
  expect((await wasm).status()).toBe(200);
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);

  const painted = await page.evaluate(() =>
    ["line", "bar"].map((id) => {
      const canvas = document.querySelector<HTMLCanvasElement>(`#${id} canvas`)!;
      const data = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data;
      return data.filter((v, i) => i % 4 === 3 && v > 0).length;
    }),
  );
  for (const pixels of painted) expect(pixels).toBeGreaterThan(500);
  expect(problems).toEqual([]);
  expect(await page.evaluate(() => (window as unknown as { __errors: string[] }).__errors)).toEqual([]);
});
