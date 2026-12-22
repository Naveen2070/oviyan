// Turns results.json (laptop) and results-android.json (phone) into ../docs/COMPARISON.md.
// The summary's sentences describe the recorded runs: read them again after a new run.
import { readFileSync, writeFileSync } from "node:fs";
const { meta, sizes, results } = JSON.parse(readFileSync("results.json", "utf8"));
const phone = JSON.parse(readFileSync("results-android.json", "utf8"));
const med = (a) => { const s = a.filter((x) => x != null).sort((x, y) => x - y); return s.length ? s[Math.floor((s.length - 1) / 2)] : null; };
const f = (v, d = 1) => (v == null ? "n/a" : v >= 1000 ? Math.round(v).toLocaleString("en-US") : v.toFixed(d));
const kb = (b) => (b / 1000).toFixed(1);
const N = (n) => (n >= 1e6 ? n / 1e6 + "M" : n / 1e3 + "k");

const get = (set, name, n, key) => med(set.find((r) => r.name === name && r.n === n).runs.filter((x) => !x.error).map((x) => x[key]));
const pair = (name, n, key, d) => `${f(get(results, name, n, key), d)} ms on the laptop and ${f(get(phone.results, name, n, key), d)} ms on the phone`;
const total = (s) => kb(s.jsGzip + (s.cssGzip ?? 0) + (s.wasmGzip ?? 0));

let md = `# Comparison with other chart libraries

Measured, not quoted: the same data and the same chart on two devices, a laptop and an Android phone. Numbers from other machines or other runs are not comparable with these. Reproduce with \`cd bench-compare && npm install && npm run build && npm run bench && npm run bench:android && node render.mjs\`.

## Summary

From the runs below (${meta.date}; see the caveats at the end):

- **Zoom and pan at 5 million points:** Oviyan kept up with the display on both devices (p95 frame time ${pair("Oviyan", 5e6, "frameP95")}). uPlot's typical frame kept up too, but its p95 rose to ${pair("uPlot", 5e6, "frameP95")}. The laptop refreshes every 16.7 ms and the phone every 11 ms.
- **First frame at 5 million points:** uPlot took ${pair("uPlot", 5e6, "firstFrameMs", 0)}; Oviyan took ${pair("Oviyan", 5e6, "firstFrameMs", 0)}. At 1 million points and below, uPlot was quicker on both.
- **Size:** uPlot is much smaller, ${total(sizes.uPlot)} KB against ${total(sizes["Oviyan (core)"])} KB gzipped. Most of Oviyan's is its \`.wasm\` engine.
- **Memory:** at 5 million points Oviyan and uPlot used about the same (${f(get(results, "Oviyan", 5e6, "memoryMB"), 0)} and ${f(get(results, "uPlot", 5e6, "memoryMB"), 0)} MB on the laptop). The libraries that keep the data as objects or pairs used several times more.
- **What Oviyan adds beyond speed:** one Rust core behind web, SVG export and later native players, plus several y axes, a legend with toggling, linked charts and a tooltip.

## Method

| | Laptop | Phone |
| --- | --- | --- |
| Date | ${meta.date} | ${phone.meta.date} |
| Device | ${meta.cpu} (${meta.cores} threads), ${meta.ramGB} GB RAM | ${["Device", "SoC", "CPU", "RAM"].map((k) => phone.meta.phone[k]).join(", ")} |
| OS | ${meta.os} | ${phone.meta.phone.OS} |
| Browser | Chromium ${meta.chromium}, ${meta.headless ? "headless" : "headed"} | Chrome ${phone.meta.chromium}, over adb |
| Runs per case | ${meta.reps}, median shown | ${phone.meta.reps}, median shown |

Versions: ${Object.entries(meta.versions).map(([k, v]) => `${k} ${v}`).join(", ")}. Every run uses a fresh page.

**The chart:** one line series, 1000 x 400 px, a numeric x axis and a y axis, no animation, legend or tooltip. The data is a slow wave plus a fast wave, noise and rare spikes, generated before any timer starts, so the data is the same for every library.

**What is timed:**

- *First frame:* from the start of chart creation (data already in memory, engine file already loaded) until two animation frames have passed. It includes converting the data into the shape the library takes.
- *Frame time:* 60 pan steps with a window of 10% of the data, then 60 zoom steps from the whole range to 1%, one step per animation frame. The table shows the time between frames (p50 and p95). A display cannot go below its refresh interval (16.7 ms on the laptop, 11 ms on the phone), so every library that keeps up reads that; the p95 is where the difference shows.
- *On the phone:* the page is laid out 1100 px wide, so the whole 1000 px chart is inside it.
- *Memory:* \`performance.measureUserAgentSpecificMemory()\` after the first frame, which counts the whole page, including WebAssembly memory and the canvas.

**How each library was set up** (its fastest documented way for a line this size):

- *uPlot:* typed arrays, default settings.
- *Chart.js:* \`{x, y}\` objects with \`parsing: false\`, \`normalized: true\` and the \`min-max\` decimation plugin.
- *ECharts:* \`[x, y]\` pairs with \`sampling: 'lttb'\` and an \`inside\` data zoom that filters the data to the window.
- *Highcharts:* \`[x, y]\` pairs with the Boost module (WebGL) and \`turboThreshold: 0\`. Highcharts needs a licence for commercial use.
- *Oviyan:* \`Float64Array\` x and \`Float32Array\` y, \`setViewport\` for the steps.

## Size

What a page ships for a plain line chart: the library imports that chart needs, minified and gzipped with esbuild. Oviyan's engine is a separate \`.wasm\` file.

| Library | JavaScript (gzip) | Other (gzip) | Total (gzip) |
| --- | ---: | ---: | ---: |
`;
const rows = [["uPlot", "uPlot"], ["Chart.js", "Chart.js"], ["ECharts", "ECharts"], ["Highcharts + Boost", "Highcharts + Boost"], ["Oviyan (core)", "Oviyan, chart only"], ["Oviyan (+ zoom, pan, tooltip)", "Oviyan, with zoom, pan and tooltip"]];
for (const [k, label] of rows) {
  const s = sizes[k];
  const other = (s.cssGzip ?? 0) + (s.wasmGzip ?? 0);
  md += `| ${label} | ${kb(s.jsGzip)} KB | ${other ? kb(other) + " KB " + (s.wasmGzip ? "(.wasm)" : "(CSS)") : "none"} | ${kb(s.jsGzip + other)} KB |\n`;
}
md += `\nThe other libraries include zoom and pan in their size only where the line chart needs it (ECharts: the data zoom component). Chart.js, uPlot and Highcharts take zoom, pan and a tooltip from their own core or from extra code that is not counted here.\n`;

for (const [title, set] of [["laptop", results], ["phone", phone.results]]) {
  md += `\n## Speed and memory: ${title}\n`;
  for (const n of [...new Set(set.map((r) => r.n))]) {
    md += `\n### ${N(n)} points, ${title}\n\n| Library | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |\n| --- | ---: | ---: | ---: | ---: |\n`;
    for (const r of set.filter((x) => x.n === n)) {
      const ok = r.runs.filter((x) => !x.error);
      if (!ok.length) { md += `| ${r.name} | failed: ${r.runs[0]?.error ?? "no result"} | | | |\n`; continue; }
      md += `| ${r.name} | ${f(med(ok.map((x) => x.firstFrameMs)), 0)} | ${f(med(ok.map((x) => x.frameP50)))} | ${f(med(ok.map((x) => x.frameP95)))} | ${f(med(ok.map((x) => x.memoryMB)), 0)} |\n`;
    }
  }
  const failed = set.flatMap((r) => r.runs.filter((x) => x.error).map((x) => `${r.name}, ${N(r.n)}: ${x.error}`));
  if (failed.length) md += `\nA run that failed or took longer than 120 s is left out of its median: ${failed.join("; ")}.\n`;
}

md += `
## Reading the numbers

- **Frame p95 is the number that matters for zoom and pan.** A value at the refresh interval (16.7 ms on the laptop, 11 ms on the phone) means the library kept up; twice that or more means it dropped frames.
- **Libraries make different trade-offs.** uPlot is built to draw a time series as fast as a canvas can; Oviyan does its layout in a Rust core and replays a display list; ECharts and Chart.js are general-purpose and do more per chart; Highcharts Boost draws with WebGL, so its numbers depend on the graphics driver (a headless run falls back to software rendering).
- **Sampling is not the same everywhere.** Oviyan, uPlot and Chart.js (min-max) keep spikes; ECharts' \`lttb\` can drop them. The picture is the same at this size, but the work is not.
- **Runs differ.** A p95 rests on a few slow frames, so treat small gaps as noise.
- **First frame includes data conversion.** Chart.js, ECharts and Highcharts want object or pair arrays, which costs time and memory at 1M and 5M points.
- **Two devices, one browser engine, one chart.** Real dashboards have several charts, axes, a legend and a tooltip. Use these numbers for the order of magnitude, and run \`bench-compare\` on your own data and hardware before you decide.

## Not run

| Library | Why | Vendor claim (not checked) |
| --- | --- | --- |
| [LightningChart JS](https://lightningchart.com/js-charts/) | Needs a licence key, and draws on the GPU | 100 million points in 1.07 s (static line) |
| [SciChart.js](https://www.scichart.com/javascript-chart-features/) | Needs a licence key, and draws on the GPU | over 100 million points at 60 FPS |

These are GPU libraries aimed at much larger data than Oviyan's 2D canvas player. Oviyan's GPU backend is deferred until its benchmarks say it is needed ([ADR 0001](adr/0001-display-list-v0.md)).
`;
writeFileSync("../docs/COMPARISON.md", md);
console.log("wrote ../docs/COMPARISON.md");
