# Comparison with other chart libraries

Measured, not quoted: the same data, the same chart, the same machine, one run. Numbers from other machines or other runs are not comparable with these. Reproduce with `cd bench-compare && npm install && npm run build && npm run bench && node render.mjs`.

## Summary

From the run below (one machine; see the caveats at the end):

- **Zoom and pan stay smooth at 5 million points** in Oviyan and uPlot (p95 of 33 ms, about two frames at 60 Hz; both hold 16.7 ms up to 1 million). Chart.js and Highcharts Boost already drop frames at 1 million points (p95 67 ms and 183 ms), and ECharts does at 5 million. At 5 million the p95 is 83 ms (ECharts), 417 ms (Chart.js) and 950 ms (Highcharts).
- **uPlot is smaller and faster to the first frame than Oviyan:** 24 KB against 105 KB gzipped, and 56 ms against 234 ms at 5 million points. Oviyan's engine is an 89 KB `.wasm` file. Oviyan does not win on size or on first frame.
- **Memory:** at 5 million points Oviyan and uPlot use about 60 MB; Chart.js uses 633 MB, Highcharts 366 MB and ECharts 1.2 GB, because they keep the data as objects or pairs.
- **What Oviyan adds over uPlot** is not speed: it is one Rust core behind web, SVG export and later native players, plus several y axes, a legend with toggling, linked charts and a tooltip, which uPlot leaves to plugins.

## Setup

|          |                                                                                      |
| -------- | ------------------------------------------------------------------------------------ |
| Date     | 2026-12-21                                                                           |
| CPU      | 12th Gen Intel(R) Core(TM) i7-1255U (12 threads), 16 GB RAM                          |
| OS       | Windows_NT 10.0.22631                                                                |
| Browser  | Chromium 159.0.8154.6, headed, one fresh page per run                                |
| Runs     | 5 per case; the tables show the median run                                           |
| Versions | uPlot 1.6.32, Chart.js 4.6.3, ECharts 6.1.0, Highcharts + Boost 13.1.1, Oviyan 0.1.0 |

**The chart:** one line series, 1000 x 400 px, a numeric x axis and a y axis, no animation, legend or tooltip. The data is a slow wave plus a fast wave, noise and rare spikes, generated before any timer starts, so the data is the same for every library.

**What is timed:**

- _First frame:_ from the start of chart creation (data already in memory, engine file already loaded) until two animation frames have passed. It includes converting the data into the shape the library takes.
- _Frame time:_ 60 pan steps with a window of 10% of the data, then 60 zoom steps from the whole range to 1%, one step per animation frame. The table shows the time between frames (p50 and p95). A display at 60 Hz cannot go below 16.7 ms, so every library that keeps up reads 16.7; the p95 is where the difference shows.
- _Memory:_ `performance.measureUserAgentSpecificMemory()` after the first frame, which counts the whole page, including WebAssembly memory and the canvas.

**How each library was set up** (its fastest documented way for a line this size):

- _uPlot:_ typed arrays, default settings.
- _Chart.js:_ `{x, y}` objects with `parsing: false`, `normalized: true` and the `min-max` decimation plugin.
- _ECharts:_ `[x, y]` pairs with `sampling: 'lttb'` and an `inside` data zoom that filters the data to the window.
- _Highcharts:_ `[x, y]` pairs with the Boost module (WebGL) and `turboThreshold: 0`. Highcharts needs a licence for commercial use.
- _Oviyan:_ `Float64Array` x and `Float32Array` y, `setViewport` for the steps.

## Size

What a page ships for a plain line chart: the library imports that chart needs, minified and gzipped with esbuild. Oviyan's engine is a separate `.wasm` file.

| Library                            | JavaScript (gzip) |    Other (gzip) | Total (gzip) |
| ---------------------------------- | ----------------: | --------------: | -----------: |
| uPlot                              |           23.2 KB |    0.8 KB (CSS) |      23.9 KB |
| Chart.js                           |           52.9 KB |            none |      52.9 KB |
| ECharts                            |          175.0 KB |            none |     175.0 KB |
| Highcharts + Boost                 |          121.5 KB |            none |     121.5 KB |
| Oviyan, chart only                 |           16.5 KB | 88.9 KB (.wasm) |     105.4 KB |
| Oviyan, with zoom, pan and tooltip |           23.6 KB | 88.9 KB (.wasm) |     112.5 KB |

The other libraries include zoom and pan in their size only where the line chart needs it (ECharts: the data zoom component). Chart.js, uPlot and Highcharts take zoom, pan and a tooltip from their own core or from extra code that is not counted here.

## Speed and memory

### 10k points

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               25 |           16.7 |           16.8 |           3 |
| Chart.js           |               46 |           16.7 |           16.8 |           5 |
| ECharts            |              106 |           16.7 |           16.7 |           7 |
| Highcharts + Boost |               60 |           16.7 |           16.8 |          24 |
| Oviyan             |               22 |           16.7 |           16.9 |           3 |

### 100k points

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               19 |           16.7 |           16.9 |           4 |
| Chart.js           |               47 |           16.7 |           16.9 |          16 |
| ECharts            |               77 |           16.7 |           16.8 |          28 |
| Highcharts + Boost |               95 |           16.8 |           50.0 |          30 |
| Oviyan             |               27 |           16.7 |           16.8 |           4 |

### 1M points

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               23 |           16.7 |           16.9 |          14 |
| Chart.js           |              240 |           50.0 |           66.7 |         129 |
| ECharts            |              505 |           16.7 |           16.9 |         236 |
| Highcharts + Boost |              359 |          133.1 |          183.4 |          92 |
| Oviyan             |               51 |           16.7 |           16.9 |          14 |

### 5M points

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               56 |           16.7 |           33.4 |          60 |
| Chart.js           |            1,163 |          266.7 |          416.7 |         633 |
| ECharts            |            1,902 |           33.4 |           83.4 |       1,162 |
| Highcharts + Boost |            1,563 |          583.2 |          950.1 |         366 |
| Oviyan             |              234 |           16.9 |           33.6 |          60 |

A run that failed or took longer than 120 s is left out of its median: Highcharts + Boost, 5M: timeout.

## Reading the numbers

- **Frame p95 is the number that matters for zoom and pan.** 16.7 ms means the library kept up with a 60 Hz display; 33 ms means it dropped frames.
- **Libraries make different trade-offs.** uPlot is built to draw a time series as fast as a canvas can; Oviyan does its layout in a Rust core and replays a display list; ECharts and Chart.js are general-purpose and do more per chart; Highcharts Boost draws with WebGL, so its numbers depend on the graphics driver (a headless run falls back to software rendering).
- **Sampling is not the same everywhere.** Oviyan, uPlot and Chart.js (min-max) keep spikes; ECharts' `lttb` can drop them. The picture is the same at this size, but the work is not.
- **First frame includes data conversion.** Chart.js, ECharts and Highcharts want object or pair arrays, which costs time and memory at 1M and 5M points.
- **One machine, one browser, one chart.** Real dashboards have several charts, axes, a legend and a tooltip. Use these numbers for the order of magnitude, and run `bench-compare` on your own data and hardware before you decide.

## Not run

| Library                                                            | Why                                       | Vendor claim (not checked)                 |
| ------------------------------------------------------------------ | ----------------------------------------- | ------------------------------------------ |
| [LightningChart JS](https://lightningchart.com/js-charts/)         | Needs a licence key, and draws on the GPU | 100 million points in 1.07 s (static line) |
| [SciChart.js](https://www.scichart.com/javascript-chart-features/) | Needs a licence key, and draws on the GPU | over 100 million points at 60 FPS          |

These are GPU libraries aimed at much larger data than Oviyan's 2D canvas player. Oviyan's GPU backend is deferred until its benchmarks say it is needed ([ADR 0001](adr/0001-display-list-v0.md)).
