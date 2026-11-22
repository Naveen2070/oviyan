// Quick TS-vs-WASM downsampler comparison (isolated suite, headless). Run `pnpm build:wasm` first.
import { chromium } from "playwright";
import { spawn } from "node:child_process";

const PORT = 5199;
const vite = spawn("pnpm", ["--filter", "bench-v0", "dev", "--port", String(PORT)], { stdio: "pipe", shell: process.platform === "win32" });
await new Promise((res, rej) => {
  setTimeout(() => rej(new Error("vite timeout")), 20_000);
  vite.stdout.on("data", (c) => c.toString().includes(String(PORT)) && res());
});

const browser = await chromium.launch();
const cdp = new Map();
const rows = [];
try {
  for (const throttle of [1, 4]) {
    for (const engine of ["ts", "wasm", "pyr", "tspyr"]) {
      const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
      page.on("pageerror", (e) => console.error(engine, e.message));
      const s = await page.context().newCDPSession(page);
      await s.send("Emulation.setCPUThrottlingRate", { rate: throttle });
      await page.goto(`http://localhost:${PORT}/?engine=${engine}`, { waitUntil: "networkidle" });
      for (const pts of ["1000000", "5000000"]) {
        await page.click(`button[data-points="${pts}"]`);
        await page.click("#btn-bench");
        await page.waitForFunction(() => !document.getElementById("btn-bench").disabled, null, { timeout: 180_000 });
        const t = async (id) => (await page.textContent(id)).trim();
        rows.push({ cpu: `${throttle}x`, engine, points: pts / 1e6 + "M", downsample: await t("#stat-ds"), total: await t("#stat-total"), dropped: await t("#stat-dropped"), buildMs: Math.round(await page.evaluate(() => window.__buildMs)) });
      }
      await page.close();
    }
  }
} finally {
  await browser.close();
  vite.kill();
}
console.table(rows);
process.exit(0);
