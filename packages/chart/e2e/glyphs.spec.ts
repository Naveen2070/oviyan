// Every non-Latin fixture row draws visible ink with the pinned fonts alone. This cannot see a
// missing-glyph box (a box is ink); test/fonts-cmap.test.ts checks that every codepoint is mapped.
import { expect, test } from "@playwright/test";

const MIN_INK = 20; // css pixels, anti-aliased edges included

test("each fixture row is drawn with the pinned fonts", async ({ page }) => {
  await page.goto("/e2e/glyphs.html");
  await page.waitForFunction(
    () => (window as unknown as { __ready?: boolean }).__ready === true,
  );
  const ink = await page.evaluate(
    () => (window as unknown as { __ink: Record<string, number> }).__ink,
  );
  expect(Object.keys(ink)).toHaveLength(12);
  for (const [name, n] of Object.entries(ink))
    expect(n, name).toBeGreaterThanOrEqual(MIN_INK);
});
