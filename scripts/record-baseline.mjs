import { chromium, _android as android } from "playwright";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const IS_ANDROID = process.argv.includes("--android");
const PORT = 5173;
const URL = `http://localhost:${PORT}`;
const BASELINE_PATH = path.resolve("docs/BASELINE.md");

function escapeRegex(str) {
  return str.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function startVite() {
  const proc = spawn("pnpm", ["--filter", "bench-v0", "dev", "--port", String(PORT), "--host"], {
    stdio: "pipe",
    shell: process.platform === "win32",
  });

  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Vite server timed out")), 15_000);
    proc.stdout.on("data", (chunk) => {
      if (chunk.toString().includes(String(PORT))) {
        clearTimeout(timer);
        resolve(proc);
      }
    });
    proc.stderr.on("data", (chunk) => {
      const msg = chunk.toString();
      if (msg.toLowerCase().includes("error")) {
        process.stderr.write(msg);
      }
    });
    proc.on("error", reject);
  });
}

async function readStats(page) {
  const dsText = (await page.textContent("#stat-ds")).replace(" ms", "").trim();
  const drawText = (await page.textContent("#stat-draw")).replace(" ms", "").trim();
  const totalText = (await page.textContent("#stat-total")).replace(" ms", "").trim();
  const rafText = (await page.textContent("#stat-raf")).replace(" ms", "").trim();
  const droppedText = (await page.textContent("#stat-dropped")).trim();

  const [tot50Str, tot95Str] = totalText.split("/").map((s) => s.trim());
  const [, raf95Str] = rafText.split("/").map((s) => s.trim());

  const totalP95 = Number.parseFloat(tot95Str);
  const rafP95 = Number.parseFloat(raf95Str);
  const droppedCount = Number.parseInt(droppedText.split("/")[0].trim(), 10) || 0;

  return {
    ds: dsText,
    draw: drawText,
    totalP50P95: `${tot50Str} / ${tot95Str}`,
    totalP95: totalP95.toFixed(2),
    rafP95: rafP95.toFixed(2),
    dropped: droppedText,
    pass: totalP95 < 16.6 && droppedCount <= 5 ? "Yes" : "No",
  };
}

async function runSuite(page, { label, domStress = false }) {
  console.log(`\n=== Suite: ${label} ===`);
  await page.goto(URL, { waitUntil: "networkidle" });

  if (domStress) {
    await page.click("#btn-dom-stress");
    await page.waitForTimeout(300);
  }

  const datasets = [
    { label: "100k", value: "100000" },
    { label: "1M", value: "1000000" },
    { label: "5M", value: "5000000" },
  ];

  const singleResults = {};

  for (const ds of datasets) {
    console.log(`Running ${ds.label} points (300 frames)...`);
    await page.click(`button[data-points="${ds.value}"]`);
    await page.waitForTimeout(300);
    await page.click("#btn-bench");
    await page.waitForFunction(
      () => !document.getElementById("btn-bench").disabled,
      null,
      { timeout: 120_000 }
    );
    singleResults[ds.label] = await readStats(page);
  }

  console.log("Running 20x Sparklines (300 frames)...");
  await page.click("#btn-sparklines");
  await page.waitForTimeout(300);
  await page.click("#btn-bench");
  await page.waitForFunction(
    () => !document.getElementById("btn-bench").disabled,
    null,
    { timeout: 120_000 }
  );

  const sparkline = await readStats(page);
  return { singleResults, sparkline };
}

function updateBaselineMarkdown(deviceKey, deviceDesc, results, metaKey = null) {
  let md = fs.readFileSync(BASELINE_PATH, "utf8");

  if (metaKey) {
    const metaLabel = metaKey === "Desktop" ? "- **Desktop:**" : "- **Mobile:**";
    md = md.replace(new RegExp(`${escapeRegex(metaLabel)}.*`), `${metaLabel} ${deviceDesc}`);
  }

  const escapedKey = escapeRegex(deviceKey);

  for (const [label, r] of Object.entries(results.singleResults)) {
    const rowRegex = new RegExp(`^\\|\\s*${escapeRegex(label)}\\s*\\|\\s*${escapedKey}\\s*\\|.*$`, "m");
    const newRow = `| ${label} | ${deviceKey} | ${r.ds} | ${r.draw} | ${r.totalP95} | ${r.rafP95} | ${r.dropped} | ${r.pass} |`;
    if (!rowRegex.test(md)) {
      console.warn(`Warning: Could not find table row for ${label} | ${deviceKey} in ${BASELINE_PATH}`);
    }
    md = md.replace(rowRegex, newRow);
  }

  const sparkRegex = new RegExp(`^\\|\\s*${escapedKey}\\s*\\|\\s*50k\\s*\\|.*$`, "m");
  const s = results.sparkline;
  const newSparkRow = `| ${deviceKey} | 50k | ${s.totalP50P95} | ${s.rafP95} | ${s.dropped} | ${s.pass} |`;
  if (!sparkRegex.test(md)) {
    console.warn(`Warning: Could not find sparklines row for ${deviceKey} in ${BASELINE_PATH}`);
  }
  md = md.replace(sparkRegex, newSparkRow);

  fs.writeFileSync(BASELINE_PATH, md, "utf8");
  console.log(`Updated ${BASELINE_PATH} for ${deviceKey}.`);
}

async function main() {
  const vite = await startVite();

  try {
    if (IS_ANDROID) {
      const devices = await android.devices();
      if (devices.length === 0) throw new Error("No Android device found via ADB.");
      const device = devices[0];
      console.log(`Connected to Android device: ${device.model()}`);

      const adbRev = spawn("adb", ["reverse", `tcp:${PORT}`, `tcp:${PORT}`]);
      await new Promise((r) => adbRev.on("close", r));

      const context = await device.launchBrowser();
      const page = await context.newPage();

      // 1. Isolated Android
      const isolated = await runSuite(page, { label: "Android (Isolated)", domStress: false });
      const ua = await page.evaluate(() => navigator.userAgent);
      updateBaselineMarkdown("Android", `${device.model()} (${ua})`, isolated, "Android");

      // 2. DOM Stress Android
      const domStress = await runSuite(page, { label: "Android (DOM Stress)", domStress: true });
      updateBaselineMarkdown("Android (DOM Stress)", "", domStress);

      await context.close();
    } else {
      const browser = await chromium.launch({ headless: false });
      const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
      const cdp = await page.context().newCDPSession(page);

      const cpu = os.cpus()[0]?.model ?? "Unknown CPU";
      const desc = `${cpu}, ${os.platform()} ${os.arch()}, Chromium ${browser.version()}`;

      // 1. Isolated Desktop (1x CPU)
      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 1 });
      const isolated = await runSuite(page, { label: "Desktop (Isolated)", domStress: false });
      updateBaselineMarkdown("Desktop", desc, isolated, "Desktop");

      // 2. DOM Stress Desktop (1x CPU)
      const domStress = await runSuite(page, { label: "Desktop (DOM Stress)", domStress: true });
      updateBaselineMarkdown("Desktop (DOM Stress)", "", domStress);

      // 3. 4x CPU Throttled + DOM Stress (Simulated mid-range/throttled device)
      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 });
      const cpuDomStress = await runSuite(page, { label: "Desktop (4x CPU + DOM)", domStress: true });
      updateBaselineMarkdown("Desktop (4x CPU + DOM)", "", cpuDomStress);

      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 1 });
      await browser.close();
    }
  } finally {
    vite.kill();
  }
}

main()
  .then(() => {
    process.exit(0);
  })
  .catch((err) => {
    console.error(err);
    process.exit(1);
  });
