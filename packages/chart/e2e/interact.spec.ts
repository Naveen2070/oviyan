import { expect, test } from "@playwright/test";

type Live = { getViewport(): { min: number; max: number; seq: number } };
declare const window: Window & { __live: Live; __errors: string[] };

test.beforeEach(async ({ page }) => {
  await page.goto("/e2e/chart.html");
  await page.waitForFunction(() => (window as unknown as { __ready?: boolean }).__ready === true);
  await page.locator("#live").scrollIntoViewIfNeeded();
  // the input layer loads on demand: wait for its focusable canvas
  await expect(page.locator("#live canvas")).toHaveAttribute("tabindex", "0");
});

const view = (page: import("@playwright/test").Page) => page.evaluate(() => window.__live.getViewport());
const centre = async (page: import("@playwright/test").Page) => {
  const b = (await page.locator("#live canvas").boundingBox())!;
  return { x: b.x + b.width / 2, y: b.y + b.height / 2, w: b.width };
};

test("the wheel zooms in, and double click resets", async ({ page }) => {
  const c = await centre(page);
  await page.mouse.move(c.x, c.y);
  await page.mouse.wheel(0, -400);
  await expect.poll(async () => (await view(page)).max - (await view(page)).min).toBeLessThan(199);
  await page.mouse.dblclick(c.x, c.y);
  await expect.poll(() => view(page)).toMatchObject({ min: 0, max: 199 });
  expect(await page.evaluate(() => window.__errors)).toEqual([]);
});

test("a drag pans and the reset button appears only when zoomed", async ({ page }) => {
  const button = page.locator("#live").getByRole("button", { name: "Reset zoom" });
  await expect(button).toBeHidden();
  const c = await centre(page);
  await page.mouse.move(c.x, c.y);
  await page.mouse.wheel(0, -600);
  await expect(button).toBeVisible();
  const before = await view(page);
  await page.mouse.move(c.x, c.y);
  await page.mouse.down();
  await page.mouse.move(c.x + 80, c.y, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await view(page)).min).toBeLessThan(before.min);
  await button.click();
  await expect.poll(() => view(page)).toMatchObject({ min: 0, max: 199 });
  await expect(button).toBeHidden();
});

test("the keys pan and zoom a focused chart", async ({ page }) => {
  const c = await centre(page);
  await page.mouse.click(c.x, c.y);
  await page.keyboard.press("+");
  await expect.poll(async () => (await view(page)).max - (await view(page)).min).toBeCloseTo(199 / 1.25, 0);
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await view(page)).min).toBeGreaterThan(0);
  await page.keyboard.press("Home");
  await expect.poll(() => view(page)).toMatchObject({ min: 0, max: 199 });
});

test("the live region says the range when the gesture ends", async ({ page }) => {
  const c = await centre(page);
  await page.mouse.move(c.x, c.y);
  await page.mouse.wheel(0, -400);
  await expect(page.locator("#live [role=status]")).toHaveText(/^Showing .+ to .+$/);
});

test("the slider strip stays inside a box that has no position of its own", async ({ page }) => {
  const box = page.locator("#slid");
  await box.scrollIntoViewIfNeeded();
  const inputs = box.getByRole("slider");
  await expect(inputs).toHaveCount(2);
  const frame = (await box.boundingBox())!;
  for (const input of await inputs.all()) {
    const b = (await input.boundingBox())!;
    expect(b.x).toBeGreaterThanOrEqual(frame.x);
    expect(b.x + b.width).toBeLessThanOrEqual(frame.x + frame.width);
    expect(b.y + b.height).toBeLessThanOrEqual(frame.y + frame.height);
  }
});
