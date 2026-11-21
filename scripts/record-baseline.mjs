import { chromium, _android as android } from "playwright";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const IS_ANDROID = process.argv.includes("--android");
const PORT = 5173;
const URL = `http://localhost:${PORT}`;
const BASELINE_PATH = path.resolve("docs/BASELINE.md");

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

async function runSuite(page) {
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

    const dsText = (await page.textContent("#stat-ds")).replace(" ms", "").trim();
    const drawText = (await page.textContent("#stat-draw")).replace(" ms", "").trim();
    const totalText = (await page.textContent("#stat-total")).replace(" ms", "").trim();
    const [, p95Str] = totalText.split("/").map((s) => s.trim());
    const p95 = Number.parseFloat(p95Str);

    singleResults[ds.label] = {
      ds: dsText,
      draw: drawText,
      p95: p95.toFixed(2),
      pass: p95 < 16.6 ? "Yes" : "No",
    };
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

  const sparkTotal = (await page.textContent("#stat-total")).replace(" ms", "").trim();
  const [sp50, sp95] = sparkTotal.split("/").map((s) => s.trim());

  return {
    singleResults,
    sparkline: {
      p50p95: `${sp50} / ${sp95}`,
      pass: Number.parseFloat(sp95) < 16.6 ? "Yes" : "No",
    },
  };
}

function updateBaselineMarkdown(deviceKey, deviceDesc, results) {
  let md = fs.readFileSync(BASELINE_PATH, "utf8");

  const metaLabel = deviceKey === "Desktop" ? "- **Desktop:**" : "- **Mobile:**";
  md = md.replace(new RegExp(`${metaLabel.replace(/\*/g, "\\*")}.*`), `${metaLabel} ${deviceDesc}`);

  for (const [label, r] of Object.entries(results.singleResults)) {
    const rowRegex = new RegExp(`^\|\s*${label}\s*\|\s*${deviceKey}\s*\|.*$`, "m");
    const newRow = `| ${label} | ${deviceKey} | ${r.ds} | ${r.draw} | ${r.p95} | ${r.pass} |`;
    md = md.replace(rowRegex, newRow);
  }

  const sparkRegex = new RegExp(`^\|\s*${deviceKey}\s*\|\s*50k\s*\|.*$`, "m");
  const newSparkRow = `| ${deviceKey} | 50k | ${results.sparkline.p50p95} | ${results.sparkline.pass} |`;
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
      await page.goto(URL, { waitUntil: "networkidle" });

      const results = await runSuite(page);
      const ua = await page.evaluate(() => navigator.userAgent);
      updateBaselineMarkdown("Android", `${device.model()} (${ua})`, results);
      await context.close();
    } else {
      const browser = await chromium.launch({ headless: false });
      const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
      await page.goto(URL, { waitUntil: "networkidle" });

      const results = await runSuite(page);
      const cpu = os.cpus()[0]?.model ?? "Unknown CPU";
      const desc = `${cpu}, ${os.platform()} ${os.arch()}, Chromium ${browser.version()}`;
      updateBaselineMarkdown("Desktop", desc, results);
      await browser.close();
    }
  } finally {
    vite.kill();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
