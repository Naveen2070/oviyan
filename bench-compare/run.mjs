// Runs every library at every size, in a fresh page per run, and writes results.json and ../docs/COMPARISON.md.
import { chromium } from "playwright";
import { createServer } from "node:http";
import { readFileSync, existsSync, statSync, writeFileSync, mkdirSync } from "node:fs";
import { extname, resolve, sep } from "node:path";
import os from "node:os";

const args = process.argv.slice(2);
const quick = args.includes("--quick");
const headless = args.includes("--headless");
const only = args.find((a) => a.startsWith("--libs="))?.slice(7).split(",");
const SIZES = process.env.SIZES ? process.env.SIZES.split(",").map(Number) : quick ? [10_000, 100_000] : [10_000, 100_000, 1_000_000, 5_000_000];
const REPS = quick ? 1 : Number(process.env.REPS ?? 5);
const TIMEOUT = Number(process.env.CASE_TIMEOUT_MS ?? 120_000);
const LIBS = [["uplot", "uPlot"], ["chartjs", "Chart.js"], ["echarts", "ECharts"], ["highcharts", "Highcharts + Boost"], ["oviyan", "Oviyan"]].filter(([k]) => !only || only.includes(k));

const mime = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".css": "text/css", ".json": "application/json" };
// two folders are served; a request can never resolve outside them
const ROOTS = { oviyan: resolve("../packages/chart/dist"), dist: resolve("dist") };
const server = createServer((req, res) => {
  let url;
  try { url = decodeURIComponent(req.url.split("?")[0]); } catch { res.writeHead(400).end(); return; }
  if (url.includes("\0")) { res.writeHead(400).end(); return; }
  const isOviyan = url.startsWith("/oviyan/");
  const base = isOviyan ? ROOTS.oviyan : ROOTS.dist;
  const file = resolve(base, "." + (isOviyan ? url.slice(7) : url));
  if (file !== base && !file.startsWith(base + sep)) { res.writeHead(403).end(); return; }
  if (!existsSync(file) || !statSync(file).isFile()) { res.writeHead(404).end(); return; }
  res.writeHead(200, { "content-type": mime[extname(file)] ?? "application/octet-stream", "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp" });
  res.end(readFileSync(file));
});
await new Promise((r) => server.listen(5811, "127.0.0.1", r)); // loopback only

const browser = await chromium.launch({ headless, args: ["--enable-precise-memory-info", "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows"] });
const version = browser.version();
mkdirSync("shots", { recursive: true });
const results = [];

async function one(key, n, shot) {
  const page = await browser.newPage({ viewport: { width: 1100, height: 500 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("crash", () => errors.push("page crashed"));
  try {
    await page.goto(`http://localhost:5811/${key}.html`, { waitUntil: "load" });
    await page.waitForFunction(() => window.__ready, null, { timeout: 15_000 });
    const out = await Promise.race([
      page.evaluate(([n, shot]) => window.__bench.run(n, { shot }), [n, shot]),
      new Promise((_, rej) => setTimeout(() => rej(new Error("timeout")), TIMEOUT)),
    ]);
    if (shot) await page.screenshot({ path: `shots/${key}-${n}.png` });
    return out;
  } catch (e) {
    return { error: errors[0] ?? e.message.split("\n")[0] };
  } finally {
    await page.close().catch(() => {});
  }
}

for (const n of SIZES) {
  for (const [key, name] of LIBS) {
    const runs = [];
    for (let r = 0; r < REPS; r++) {
      const out = await one(key, n, r === 0 && n === 100_000);
      process.stdout.write(`${name} ${n} #${r + 1}: ${out.error ? "FAIL " + out.error : out.firstFrameMs.toFixed(0) + " ms first, frame p95 " + out.frameP95.toFixed(1)}\n`);
      if (out.error) { runs.push(out); break; } // a failing size is not retried
      runs.push(out);
    }
    results.push({ key, name, n, runs });
  }
}
await browser.close();
server.close();

const sizes = JSON.parse(readFileSync("dist/sizes.json", "utf8"));
const versions = {};
for (const [k, p] of [["uPlot", "uplot"], ["Chart.js", "chart.js"], ["ECharts", "echarts"], ["Highcharts + Boost", "highcharts"]]) versions[k] = JSON.parse(readFileSync(`node_modules/${p}/package.json`, "utf8")).version;
versions.Oviyan = JSON.parse(readFileSync("../packages/chart/package.json", "utf8")).version;
const meta = { date: new Date().toISOString().slice(0, 10), cpu: os.cpus()[0].model.trim(), cores: os.cpus().length, ramGB: Math.round(os.totalmem() / 2 ** 30), os: `${os.type()} ${os.release()}`, chromium: version, headless, reps: REPS, versions };
writeFileSync("results.json", JSON.stringify({ meta, sizes, results }, null, 2));
console.log("wrote results.json");
