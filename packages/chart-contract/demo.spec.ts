// The pages behind `pnpm demo:react` and `pnpm demo:angular` must keep working.
import { expect, test, type Page } from "@playwright/test";

/** Painted pixels and a fingerprint of every canvas on the page. */
const canvases = (page: Page) =>
  page.evaluate(() =>
    Array.from(document.querySelectorAll("canvas"), (canvas) => {
      const data = canvas.width ? canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height).data : [];
      let painted = 0;
      let ink = 0;
      for (let i = 0; i < data.length; i++) {
        ink = (ink * 31 + data[i]) | 0;
        if (i % 4 === 3 && data[i] > 0) painted++;
      }
      return { painted, ink, height: canvas.getBoundingClientRect().height };
    }),
  );

test("the demo page draws its charts and follows new data", async ({ page }, info) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(error.message));
  page.on("console", (m) => m.type() === "error" && !m.text().includes("favicon") && problems.push(m.text()));
  await page.goto(info.project.metadata.demo as string);
  await expect.poll(async () => (await canvases(page)).filter((c) => c.painted > 500).length).toBeGreaterThanOrEqual(10); // 10 charts, and a legend canvas for each series chart
  const before = await canvases(page);
  expect(before[2].height).toBe(300); // the box with no height

  await page.getByRole("button", { name: "Change data" }).click();
  await expect.poll(async () => (await canvases(page))[0].ink).not.toBe(before[0].ink);
  expect((await canvases(page))[1].ink).not.toBe(before[1].ink);
  expect(problems).toEqual([]);
});

test("the demo chart answers a wheel turn, with its reset button", async ({ page }, info) => {
  await page.goto(info.project.metadata.demo as string);
  const canvas = page.locator("canvas[tabindex=\"0\"]").first();
  await expect(canvas).toBeVisible();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, -400);
  await expect(page.getByRole("button", { name: "Reset zoom" })).toBeVisible();
});

test("the host sets the window and resets it", async ({ page }, info) => {
  await page.goto(info.project.metadata.demo as string);
  await expect.poll(async () => ((await canvases(page)).at(-1)?.painted ?? 0) > 500).toBe(true);
  const last = async () => (await canvases(page)).at(-1)!.ink;
  const whole = await last();
  await page.getByRole("button", { name: "Zoom to the middle" }).click();
  await expect.poll(last).not.toBe(whole);
  await page.getByRole("button", { name: "Reset window" }).click();
  await expect.poll(last).toBe(whole);
});
