// Turns results.json into ../docs/COMPARISON.md. Run after run.mjs: `node render.mjs`.
import { readFileSync, writeFileSync } from "node:fs";
const { meta, sizes, results } = JSON.parse(readFileSync("results.json", "utf8"));
const med = (a) => { const s = a.filter((x) => x != null).sort((x, y) => x - y); return s.length ? s[Math.floor((s.length - 1) / 2)] : null; };
const f = (v, d = 1) => (v == null ? "n/a" : v >= 1000 ? Math.round(v).toLocaleString("en-US") : v.toFixed(d));
const kb = (b) => (b / 1000).toFixed(1);
const N = (n) => (n >= 1e6 ? n / 1e6 + "M" : n / 1e3 + "k");

let md = `# Comparison with other chart libraries

Measured, not quoted: the same data, the same chart, the same machine, one run. Numbers from other machines or other runs are not comparable with these. Reproduce with \`cd bench-compare && npm install && npm run build && npm run bench && node render.mjs\`.

## Summary

From the run below (one machine; see the caveats at the end):

- **Zoom and pan stay smooth at 5 million points** in Oviyan and uPlot (p95 of 33 ms, about two frames at 60 Hz; both hold 16.7 ms up to 1 million). Chart.js and Highcharts Boost already drop frames at 1 million points (p95 67 ms and 183 ms), and ECharts does at 5 million. At 5 million the p95 is 83 ms (ECharts), 417 ms (Chart.js) and 950 ms (Highcharts).
- **uPlot is smaller and faster to the first frame than Oviyan:** 24 KB against 105 KB gzipped, and 56 ms against 234 ms at 5 million points. Oviyan's engine is an 89 KB \`.wasm\` file. Oviyan does not win on size or on first frame.
- **Memory:** at 5 million points Oviyan and uPlot use about 60 MB; Chart.js uses 633 MB, Highcharts 366 MB and ECharts 1.2 GB, because they keep the data as objects or pairs.
- **What Oviyan adds over uPlot** is not speed: it is one Rust core behind web, SVG export and later native players, plus several y axes, a legend with toggling, linked charts and a tooltip, which uPlot leaves to plugins.

## Setup

| | |
| --- | --- |
| Date | ${meta.date} |
| CPU | ${meta.cpu} (${meta.cores} threads), ${meta.ramGB} GB RAM |
| OS | ${meta.os} |
| Browser | Chromium ${meta.chromium}, ${meta.headless ? "headless" : "headed"}, one fresh page per run |
| Runs | ${meta.reps} per case; the tables show the median run |
| Versions | ${Object.entries(meta.versions).map(([k, v]) => `${k} ${v}`).join(", ")} |

**The chart:** one line series, 1000 x 400 px, a numeric x axis and a y axis, no animation, legend or tooltip. The data is a slow wave plus a fast wave, noise and rare spikes, generated before any timer starts, so the data is the same for every library.

**What is timed:**

- *First frame:* from the start of chart creation (data already in memory, engine file already loaded) until two animation frames have passed. It includes converting the data into the shape the library takes.
- *Frame time:* 60 pan steps with a window of 10% of the data, then 60 zoom steps from the whole range to 1%, one step per animation frame. The table shows the time between frames (p50 and p95). A display at 60 Hz cannot go below 16.7 ms, so every library that keeps up reads 16.7; the p95 is where the difference shows.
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

const sizesN = [...new Set(results.map((r) => r.n))];
md += `\n## Speed and memory\n`;
for (const n of sizesN) {
  md += `\n### ${N(n)} points\n\n| Library | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |\n| --- | ---: | ---: | ---: | ---: |\n`;
  for (const r of results.filter((x) => x.n === n)) {
    const ok = r.runs.filter((x) => !x.error);
    if (!ok.length) { md += `| ${r.name} | failed: ${r.runs[0]?.error ?? "no result"} | | | |\n`; continue; }
    md += `| ${r.name} | ${f(med(ok.map((x) => x.firstFrameMs)), 0)} | ${f(med(ok.map((x) => x.frameP50)))} | ${f(med(ok.map((x) => x.frameP95)))} | ${f(med(ok.map((x) => x.memoryMB)), 0)} |\n`;
  }
}

const failed = results.flatMap((r) => r.runs.filter((x) => x.error).map((x) => `${r.name}, ${N(r.n)}: ${x.error}`));
if (failed.length) md += `\nA run that failed or took longer than 120 s is left out of its median: ${failed.join("; ")}.\n`;
md += `
## Reading the numbers

- **Frame p95 is the number that matters for zoom and pan.** 16.7 ms means the library kept up with a 60 Hz display; 33 ms means it dropped frames.
- **Libraries make different trade-offs.** uPlot is built to draw a time series as fast as a canvas can; Oviyan does its layout in a Rust core and replays a display list; ECharts and Chart.js are general-purpose and do more per chart; Highcharts Boost draws with WebGL, so its numbers depend on the graphics driver (a headless run falls back to software rendering).
- **Sampling is not the same everywhere.** Oviyan, uPlot and Chart.js (min-max) keep spikes; ECharts' \`lttb\` can drop them. The picture is the same at this size, but the work is not.
- **First frame includes data conversion.** Chart.js, ECharts and Highcharts want object or pair arrays, which costs time and memory at 1M and 5M points.
- **One machine, one browser, one chart.** Real dashboards have several charts, axes, a legend and a tooltip. Use these numbers for the order of magnitude, and run \`bench-compare\` on your own data and hardware before you decide.

## Not run

| Library | Why | Vendor claim (not checked) |
| --- | --- | --- |
| [LightningChart JS](https://lightningchart.com/js-charts/) | Needs a licence key, and draws on the GPU | 100 million points in 1.07 s (static line) |
| [SciChart.js](https://www.scichart.com/javascript-chart-features/) | Needs a licence key, and draws on the GPU | over 100 million points at 60 FPS |

These are GPU libraries aimed at much larger data than Oviyan's 2D canvas player. Oviyan's GPU backend is deferred until its benchmarks say it is needed ([ADR 0001](adr/0001-display-list-v0.md)).
`;
writeFileSync("../docs/COMPARISON.md", md);
console.log("wrote ../docs/COMPARISON.md");
