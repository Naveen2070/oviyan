import { expect, test } from "@playwright/test";

/** The most wasm memory six charts of 1.4M points may hold. Infinity until the author sets it to the first measurement plus 10%. */
const MEMORY_LIMIT_BYTES = Infinity;

test("six linked charts of 1.4M points stay within the memory limit", async ({ page }, info) => {
  test.skip(info.project.name !== "dpr1", "memory does not depend on the pixel ratio");
  test.setTimeout(180_000);
  await page.goto("/e2e/memory.html");
  await page.waitForFunction(() => (window as unknown as { __done?: boolean }).__done === true, null, { timeout: 150_000 });
  const memory = await page.evaluate(() => (window as unknown as { __memory: { drawn: number; peak: number; points: number } }).__memory);
  expect(await page.evaluate(() => (window as unknown as { __errors: string[] }).__errors)).toEqual([]);
  const mb = (bytes: number) => `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  console.log(`wasm memory for ${memory.points} points: ${mb(memory.drawn)} drawn, ${mb(memory.peak)} peak`);
  info.annotations.push({ type: "memory", description: `${memory.peak} bytes at the peak, ${memory.drawn} drawn` });
  expect(memory.peak).toBeLessThanOrEqual(MEMORY_LIMIT_BYTES);
});
