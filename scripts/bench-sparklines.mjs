// Sparkline-dashboard-only comparison, headed (frame pacing differs headless). Run `pnpm build:wasm` first.
// Variants are query strings, e.g. node scripts/bench-sparklines.mjs engine=ts "engine=tspyr&m4=0"
import { chromium } from "playwright";
import { spawn } from "node:child_process";

const PORT = 5198;
const variants = process.argv.slice(2).length ? process.argv.slice(2) : ["engine=ts", "engine=tspyr", "engine=tspyr&m4=0"];
const vite = spawn("pnpm", ["--filter", "bench-v0", "dev", "--port", String(PORT)], { stdio: "pipe", shell: process.platform === "win32" });
await new Promise((res, rej) => {
  setTimeout(() => rej(new Error("vite timeout")), 20_000);
  vite.stdout.on("data", (c) => c.toString().includes(String(PORT)) && res());
});

const browser = await chromium.launch({ headless: false });
const rows = [];
try {
  for (const rep of [1, 2]) {
    for (const v of variants) {
      const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
      await page.goto(`http://localhost:${PORT}/?${v}`, { waitUntil: "domcontentloaded" });
      await page.waitForFunction(() => window.__engineReady === true);
      await page.click("#btn-sparklines");
      await page.waitForTimeout(300);
      await page.click("#btn-bench");
      await page.waitForFunction(() => !document.getElementById("btn-bench").disabled, null, { timeout: 120_000 });
      const t = async (id) => (await page.textContent(id)).trim();
      rows.push({ rep, variant: v, total: await t("#stat-total"), draw: await t("#stat-draw"), raf: await t("#stat-raf"), dropped: await t("#stat-dropped") });
      await page.close();
    }
  }
} finally {
  await browser.close();
  vite.kill();
}
console.table(rows);
process.exit(0);
