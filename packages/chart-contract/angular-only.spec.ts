// What only Angular needs: nothing on the server, and chart work outside Angular's zone.
import { expect, test, type Page } from "@playwright/test";
import type { Contract, Props } from "./adapter.ts";

declare const window: Window & {
  contract: Contract;
  drawZones: string[];
  errorsInZone: boolean[];
  mountParent(): Promise<void>;
};

const line: Props = { series: [{ type: "line", y: [1, 5, 3, 8, 2] }] };

async function open(page: Page, query = "") {
  await page.goto(`/angular.html${query}`);
  await page.waitForFunction(() => window.contract !== undefined);
}
const mount = (page: Page, props: Props) => page.evaluate((p) => window.contract.mount(p, 1), props);

test("renders only a sized element on the server platform", async ({ page }) => {
  await open(page, "?server");
  await mount(page, { ...line, width: 300, height: 200 });
  await page.waitForTimeout(300);
  const element = await page.evaluate(() => {
    const e = document.querySelector<HTMLElement>("oviyan-chart")!;
    return { width: e.style.width, height: e.style.height, children: e.childElementCount };
  });
  expect(element).toEqual({ width: "300px", height: "200px", children: 0 });
});

test("draws outside Angular's zone", async ({ page }) => {
  await open(page);
  await mount(page, line);
  await expect.poll(() => page.evaluate(() => window.drawZones.length)).toBeGreaterThan(0);
  await page.evaluate((p) => window.contract.set(p, 1), { ...line, width: 200 });
  await expect.poll(() => page.evaluate(() => window.drawZones.length)).toBeGreaterThan(1);
  expect(await page.evaluate(() => window.drawZones)).not.toContain("angular");
});

// Angular's development mode throws NG0100 if the error arrives while the parent is being checked
test("lets a parent template bind an error raised at mount", async ({ page }) => {
  const problems: string[] = [];
  page.on("console", (m) => m.type() === "error" && problems.push(m.text()));
  page.on("pageerror", (error) => problems.push(error.message));
  await open(page);
  await page.evaluate(() => window.mountParent());
  await expect(page.locator("x-parent p")).toContainText("InvalidOption");
  expect(problems).toEqual([]);
});

test("reports errors inside Angular's zone", async ({ page }) => {
  await open(page);
  await mount(page, { series: [] });
  await expect.poll(() => page.evaluate(() => window.errorsInZone.length)).toBeGreaterThan(0);
  expect(await page.evaluate(() => window.errorsInZone)).not.toContain(false);
});
