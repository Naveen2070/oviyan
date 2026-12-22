import { chromium, _android as android } from "playwright";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { sizes } from "./check-size.mjs";
import { phoneSpec } from "./phone-spec.mjs";

const IS_ANDROID = process.argv.includes("--android");
const PORT = 5173;
const URL = `http://localhost:${PORT}`;
const BASELINE_PATH = path.resolve("docs/BASELINE.md");

// Downsampler engines (see packages/bench-v0/src/engine.ts). All run by default; narrow with --engines=ts,pyr.
const ENGINE_NAMES = {
  ts: "TS min/max scan",
  wasm: "Rust min/max scan (WASM)",
  pyr: "Rust M4 pyramid (WASM)",
  tspyr: "TS M4 pyramid",
  chart: "createChart (layout + replay)",
};
const ENGINES = (process.argv.find((a) => a.startsWith("--engines="))?.slice(10) ?? Object.keys(ENGINE_NAMES).join(",")).split(",");
for (const e of ENGINES) if (!ENGINE_NAMES[e]) throw new Error(`Unknown engine "${e}". Use: ${Object.keys(ENGINE_NAMES).join(", ")}`);
if (ENGINES.some((e) => e === "wasm" || e === "pyr" || e === "chart") && !fs.existsSync("packages/chart/src/wasm/oviyan_ffi.js"))
  throw new Error("WASM engines selected but not built. Run: pnpm build:wasm");
// "chart" measures the public API path with its own page flow, not the scripted suites.
const SUITE_ENGINES = ENGINES.filter((e) => e !== "chart");
// "ts" keeps the old unprefixed keys so existing data still renders.
const suiteKey = (engine, suite) => (engine === "ts" ? suite : `${engine}:${suite}`);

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
    buildMs: Math.round(await page.evaluate(() => window.__buildMs ?? 0)),
  };
}

async function runSuite(page, { label, domStress = false, engine = "ts" }) {
  console.log(`\n=== Suite: ${label} [${engine}] ===`);
  // networkidle can hang on Android (Vite's HMR websocket), so wait for the engine flag instead.
  await page.goto(`${URL}/?engine=${engine}`, { waitUntil: "domcontentloaded", timeout: 60_000 });
  await page.waitForFunction(() => window.__engineReady === true, null, { timeout: 60_000 });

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

async function runChart(page) {
  if (!ENGINES.includes("chart")) return undefined;
  console.log("\n=== Chart path ===");
  await page.goto(`${URL}/?engine=chart`, { waitUntil: "domcontentloaded", timeout: 60_000 });
  await page.waitForFunction(() => window.__chartResults, null, { timeout: 600_000 });
  const viewport = await page.evaluate(() => window.__viewportResults);
  const bars = await page.evaluate(() => window.__barResults);
  return { results: await page.evaluate(() => window.__chartResults), viewport, bars, phone: IS_ANDROID, sizes: sizes() };
}

const DATA_PATH = path.resolve("docs/baseline-data.json");
const SUITES = [
  ["isolated", "Isolated (300-frame scripted pan/zoom)"],
  ["domStress", "UI & Device Stress (DOM Stress)"],
  ["cpu4x", "4x CPU Throttle + DOM Stress"],
];

// One entry per machine, keyed by a spec slug. Re-running on the same machine replaces its entry.
function saveMachine(id, spec, suites, chart) {
  const data = fs.existsSync(DATA_PATH) ? JSON.parse(fs.readFileSync(DATA_PATH, "utf8")) : {};
  // Keep suites for engines not re-run this time (e.g. a ts-only desktop rerun keeps old pyramid data).
  data[id] = { spec, date: new Date().toISOString().slice(0, 10), suites: { ...data[id]?.suites, ...suites }, chart: chart ?? data[id]?.chart };
  fs.writeFileSync(DATA_PATH, JSON.stringify(data, null, 2) + "\n", "utf8");
  fs.writeFileSync(BASELINE_PATH, renderMarkdown(data), "utf8");
  console.log(`Updated ${BASELINE_PATH} for ${id}.`);
}

function renderMarkdown(data) {
  const out = ["# Oviyan v0.0 Benchmark Baseline", "", "> Generated by `scripts/record-baseline.mjs` from `docs/baseline-data.json`. Do not edit by hand.", ""];
  for (const [id, m] of Object.entries(data)) {
    out.push(`## ${m.spec.label}`, "", `_id: \`${id}\` · recorded ${m.date}_`, "");
    for (const [k, v] of Object.entries(m.spec.details)) out.push(`- **${k}:** ${v}`);
    out.push("");
    for (const engine of Object.keys(ENGINE_NAMES)) {
      for (const [suite, title] of SUITES) {
        const s = m.suites[suiteKey(engine, suite)];
        if (!s) continue;
        const build = engine !== "ts";
        out.push(`### ${title}${engine === "ts" ? "" : ` — ${ENGINE_NAMES[engine]}`}`, "", `| Points | Downsample p50/p95 (ms) | Draw p50/p95 (ms) | Total p95 (ms) | rAF p95 (ms) | Dropped (>20ms) | 60fps? |${build ? " Build (ms) |" : ""}`, `| --- | --- | --- | --- | --- | --- | --- |${build ? " --- |" : ""}`);
        for (const [label, r] of Object.entries(s.singleResults))
          out.push(`| ${label} | ${r.ds} | ${r.draw} | ${r.totalP95} | ${r.rafP95} | ${r.dropped} | ${r.pass} |${build ? ` ${r.buildMs ?? ""} |` : ""}`);
        const p = s.sparkline;
        out.push("", `20x sparklines (50k each): total p50/p95 ${p.totalP50P95} ms, rAF p95 ${p.rafP95} ms, dropped ${p.dropped}, 60fps: ${p.pass}`, "");
      }
    }
    if (m.chart) {
      const kb = (b) => (b / 1024).toFixed(1);
      out.push("### Chart path (layout + replay)", "", "`createChart` with unchanged data redrawn for 300 frames. The first frame includes the data copy and the pyramid build.", "", "| Points | First frame (ms) | Layout p50/p95 (ms) | Replay p50/p95 (ms) |", "| --- | --- | --- | --- |");
      for (const c of m.chart.results)
        out.push(`| ${c.points.toLocaleString("en-US")} | ${c.firstMs} | ${c.layoutP50} / ${c.layoutP95} | ${c.replayP50} / ${c.replayP95} |`);
      if (m.chart.viewport) {
        // D15: p95 of the JS time from a viewport change to the end of the replay, at 1M points per chart
        const budget = (c) => (c.charts === 1 ? 16 : m.chart.phone ? 33 : 16);
        out.push("", "### Frame budget (moving window)", "", "A window one tenth of the data wide slides across it for 300 frames through `setViewport`. JS time from the start of the first layout to the end of the last replay (the wait for the frame is not counted); six charts share a group. Only the 1M rows pass or fail (budget: 16 ms for one chart; 16 ms for six on a desktop, 33 ms on the phone). `tz` is a time axis with Asia/Kolkata; the other rows use a value axis.", "", "| Charts | Points each | Axis | p50 (ms) | p95 (ms) | Budget (ms) | Result |", "| --- | --- | --- | --- | --- | --- | --- |");
        for (const c of m.chart.viewport) {
          const gated = c.points === 1_000_000;
          out.push(`| ${c.charts} | ${c.points.toLocaleString("en-US")} | ${c.tz ? "time + tz" : "value"} | ${c.p50} | ${c.p95} | ${gated ? budget(c) : ""} | ${gated ? (c.p95 <= budget(c) ? "pass" : "**miss**") : ""} |`);
        }
      }
      if (m.chart.bars) {
        out.push("", "### Frame time of bars", "", "One bar chart on a value axis, 300 frames; the rows with a line hold bars plus one line. JS time from the start of the layout to the end of the replay, as above. `all bars` redraws with every bar in view (the worst frame: every bar is a `FillRect`); `one tenth` slides a window one tenth of the extent wide across the bars. Over 10,000 bars is documented as not recommended. The 16 ms line is a reference, not a gate.", "", "| Bars | View | p50 (ms) | p95 (ms) | Within 16 ms |", "| --- | --- | --- | --- | --- |");
        for (const c of m.chart.bars) out.push(`| ${c.bars.toLocaleString("en-US")} | ${c.view} | ${c.p50} | ${c.p95} | ${c.p95 <= 16 ? "yes" : "no"} |`);
      }
      out.push("", `Gzipped: WASM ${kb(m.chart.sizes.wasmGzip)} KB, JavaScript ${kb(m.chart.sizes.jsGzip)} KB.`, "");
    }
  }
  out.push("## Decisions Locked for v0.1", "", "- **GPU backend needed for line charts?** No, stay deferred to Phase 6. Draw p95 is <= 0.5 ms (4.6 ms for 20 sparklines on the i3 at 4x CPU); the cost is downsampling. Android I2221 confirms it: draw p95 <= 0.4 ms at every size.", "- **Confirmed Web WASM gzipped budget:** `<= 250 KB`", "- **Bottlenecks observed:** JS downsampling dominates frame time (e.g. 5M, i3 4x CPU: 21 ms ds vs 0.3 ms draw). DOM stress adds nothing measurable. A straight Rust/WASM port of the same O(n) scan was NOT faster than V8 (1M: ~equal, 5M: ~1.5x slower, i3, opt-level 3). A min/max pyramid (built once per DATA change, query O(width_px)) in Rust/WASM cut 5M downsampling from 3.9 to 1.1 ms p50 (1x) and 23.5 to 6.7 ms (4x CPU) on the i3, about 3.5x faster than the TS scan. Android I2221: Rust scan fails 60fps at 5M (20.8 ms p95) while the TS scan and both pyramids pass; pyramid build costs 111-143 ms at 5M. RESOLVED: on the i3 desktop the 20-sparkline dashboard dropped 22-33% of frames with M4 pyramids (rAF p95 33 ms) but 0-3% with min/max-only output (m4=0), at lower JS cost either way; M4's extra vertices cost canvas raster time. Decision: min/max pyramid is the default; M4 is opt-in for single large charts. The pyr/tspyr tables here were recorded with M4.", "");
  return out.join("\n");
}

const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

async function desktopSpec(page, browser) {
  const cpus = os.cpus();
  const gpu = await page.evaluate(() => {
    const gl = document.createElement("canvas").getContext("webgl");
    const ext = gl?.getExtension("WEBGL_debug_renderer_info");
    return ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : "unknown";
  });
  const cpu = cpus[0]?.model?.trim() ?? "Unknown CPU";
  const ram = Math.round(os.totalmem() / 2 ** 30);
  return {
    id: slug(`${cpu} ${ram}gb ${os.platform()} ${os.arch()}`),
    spec: {
      label: `${cpu} / ${ram} GB / ${os.platform()}`,
      details: {
        CPU: `${cpu} (${cpus.length} threads)`,
        RAM: `${ram} GB`,
        GPU: gpu,
        OS: `${os.platform()} ${os.release()} ${os.arch()}`,
        Browser: `Chromium ${browser.version()}`,
      },
    },
  };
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

      // Playwright's launchBrowser left Chrome on about:blank on a real phone, so open Chrome via adb
      // and attach over its DevTools socket instead.
      const adb = (...a) => new Promise((r) => spawn("adb", a).on("close", r));
      await adb("shell", "am", "force-stop", "com.android.chrome");
      await adb("shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", "about:blank", "com.android.chrome");
      await new Promise((r) => setTimeout(r, 3000));
      await adb("forward", "tcp:9222", "localabstract:chrome_devtools_remote");
      const cdpBrowser = await chromium.connectOverCDP("http://localhost:9222");
      const context = cdpBrowser.contexts()[0];
      const page = context.pages()[0] ?? (await context.newPage());

      const suites = {};
      for (const engine of SUITE_ENGINES) {
        suites[suiteKey(engine, "isolated")] = await runSuite(page, { label: "Android (Isolated)", domStress: false, engine });
        suites[suiteKey(engine, "domStress")] = await runSuite(page, { label: "Android (DOM Stress)", domStress: true, engine });
      }
      const model = device.model();
      saveMachine(slug(`android ${model}`), { label: `Android ${model}`, details: { ...phoneSpec(), Browser: `Chrome ${cdpBrowser.version()}` } }, suites, await runChart(page));

      await cdpBrowser.close();
    } else {
      const browser = await chromium.launch({ headless: false });
      const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
      const cdp = await page.context().newCDPSession(page);

      const { id, spec } = await desktopSpec(page, browser);
      const suites = {};

      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 1 });
      for (const engine of SUITE_ENGINES) {
        suites[suiteKey(engine, "isolated")] = await runSuite(page, { label: "Isolated", domStress: false, engine });
        suites[suiteKey(engine, "domStress")] = await runSuite(page, { label: "DOM Stress", domStress: true, engine });
      }

      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 });
      for (const engine of SUITE_ENGINES) {
        suites[suiteKey(engine, "cpu4x")] = await runSuite(page, { label: "4x CPU + DOM", domStress: true, engine });
      }

      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 1 });
      saveMachine(id, spec, suites, await runChart(page));
      await browser.close();
    }
  } finally {
    vite.kill();
  }
}

if (process.argv.includes("--render")) {
  fs.writeFileSync(BASELINE_PATH, renderMarkdown(JSON.parse(fs.readFileSync(DATA_PATH, "utf8"))), "utf8");
  process.exit(0);
}

main()
  .then(() => {
    process.exit(0);
  })
  .catch((err) => {
    console.error(err);
    process.exit(1);
  });
