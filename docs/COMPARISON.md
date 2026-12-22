# Comparison with other chart libraries

Measured, not quoted: the same data and the same chart on two devices, a laptop and an Android phone. Numbers from other machines or other runs are not comparable with these. Reproduce with `cd bench-compare && npm install && npm run build && npm run bench && npm run bench:android && node render.mjs`.

## Summary

From the runs below (2026-12-22; see the caveats at the end):

- **Zoom and pan at 5 million points:** Oviyan kept up with the display on both devices (p95 frame time 16.9 ms on the laptop and 11.0 ms on the phone). uPlot's typical frame kept up too, but its p95 rose to 66.8 ms on the laptop and 57.4 ms on the phone. The laptop refreshes every 16.7 ms and the phone every 11 ms.
- **First frame at 5 million points:** uPlot took 55 ms on the laptop and 77 ms on the phone; Oviyan took 64 ms on the laptop and 73 ms on the phone. At 1 million points and below, uPlot was quicker on both.
- **Size:** uPlot is much smaller, 23.9 KB against 107.8 KB gzipped. Most of Oviyan's is its `.wasm` engine.
- **Memory:** at 5 million points Oviyan and uPlot used about the same (60 and 60 MB on the laptop). The libraries that keep the data as objects or pairs used several times more.
- **What Oviyan adds beyond speed:** one Rust core behind web, SVG export and later native players, plus several y axes, a legend with toggling, linked charts and a tooltip.

## Method

|               | Laptop                                                      | Phone                                                                              |
| ------------- | ----------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Date          | 2026-12-22                                                  | 2026-12-22                                                                         |
| Device        | 12th Gen Intel(R) Core(TM) i7-1255U (12 threads), 16 GB RAM | vivo I2221, QTI SM8635, 8 cores: 1x 3.0 GHz, 4x 2.8 GHz, 3x 2.0 GHz, 7.1 GB usable |
| OS            | Windows_NT 10.0.22631                                       | Android 17                                                                         |
| Browser       | Chromium 159.0.8154.6, headed                               | Chrome 159.0.8154.107, over adb                                                    |
| Runs per case | 5, median shown                                             | 5, median shown                                                                    |

Versions: uPlot 1.6.32, Chart.js 4.6.3, ECharts 6.1.0, Highcharts + Boost 13.1.1, Oviyan 0.1.0. Every run uses a fresh page.

**The chart:** one line series, 1000 x 400 px, a numeric x axis and a y axis, no animation, legend or tooltip. The data is a slow wave plus a fast wave, noise and rare spikes, generated before any timer starts, so the data is the same for every library.

**What is timed:**

- _First frame:_ from the start of chart creation (data already in memory, engine file already loaded) until two animation frames have passed. It includes converting the data into the shape the library takes.
- _Frame time:_ 60 pan steps with a window of 10% of the data, then 60 zoom steps from the whole range to 1%, one step per animation frame. The table shows the time between frames (p50 and p95). A display cannot go below its refresh interval (16.7 ms on the laptop, 11 ms on the phone), so every library that keeps up reads that; the p95 is where the difference shows.
- _On the phone:_ the page is laid out 1100 px wide, so the whole 1000 px chart is inside it.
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
| Oviyan, chart only                 |           17.0 KB | 90.8 KB (.wasm) |     107.8 KB |
| Oviyan, with zoom, pan and tooltip |           24.2 KB | 90.8 KB (.wasm) |     114.9 KB |

The other libraries include zoom and pan in their size only where the line chart needs it (ECharts: the data zoom component). Chart.js, uPlot and Highcharts take zoom, pan and a tooltip from their own core or from extra code that is not counted here.

## Speed and memory: laptop

### 10k points, laptop

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               19 |           16.7 |           16.9 |           3 |
| Chart.js           |               43 |           16.7 |           16.9 |           5 |
| ECharts            |               53 |           16.7 |           16.8 |           7 |
| Highcharts + Boost |              106 |           16.7 |           16.8 |          24 |
| Oviyan             |               27 |           16.7 |           16.9 |           3 |

### 100k points, laptop

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               16 |           16.7 |           16.9 |           4 |
| Chart.js           |               49 |           16.7 |           16.9 |          16 |
| ECharts            |               87 |           16.7 |           16.8 |          28 |
| Highcharts + Boost |              102 |           33.2 |           50.0 |          30 |
| Oviyan             |               21 |           16.7 |           16.8 |           4 |

### 1M points, laptop

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               23 |           16.7 |           16.9 |          14 |
| Chart.js           |              238 |           50.0 |           66.8 |         129 |
| ECharts            |              496 |           16.7 |           16.9 |         236 |
| Highcharts + Boost |              367 |          133.2 |          200.0 |          92 |
| Oviyan             |               29 |           16.7 |           16.8 |          14 |

### 5M points, laptop

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               55 |           16.8 |           66.8 |          60 |
| Chart.js           |            1,470 |          266.7 |          416.7 |         633 |
| ECharts            |            2,124 |           33.4 |           83.3 |       1,162 |
| Highcharts + Boost |            2,124 |          617.0 |          933.3 |         366 |
| Oviyan             |               64 |           16.7 |           16.9 |          60 |

## Speed and memory: phone

### 10k points, phone

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               22 |           11.0 |           11.0 |          13 |
| Chart.js           |               57 |           11.0 |           11.0 |          14 |
| ECharts            |               68 |           11.0 |           11.0 |          17 |
| Highcharts + Boost |              112 |           11.0 |           22.1 |          24 |
| Oviyan             |               28 |           11.0 |           11.1 |          13 |

### 100k points, phone

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               23 |           11.0 |           11.0 |          14 |
| Chart.js           |               69 |           11.0 |           22.1 |          26 |
| ECharts            |              126 |           11.0 |           11.1 |          38 |
| Highcharts + Boost |              163 |           44.2 |           88.3 |          30 |
| Oviyan             |               30 |           11.0 |           11.1 |          14 |

### 1M points, phone

| Library            | First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | ---------------: | -------------: | -------------: | ----------: |
| uPlot              |               33 |           11.0 |           22.1 |          24 |
| Chart.js           |              368 |           99.8 |          142.4 |         139 |
| ECharts            |              851 |           22.1 |           44.2 |         246 |
| Highcharts + Boost |              675 |          253.8 |          386.0 |          92 |
| Oviyan             |               37 |           11.0 |           11.0 |          24 |

### 5M points, phone

| Library            |     First frame (ms) | Frame p50 (ms) | Frame p95 (ms) | Memory (MB) |
| ------------------ | -------------------: | -------------: | -------------: | ----------: |
| uPlot              |                   77 |           11.0 |           57.4 |          70 |
| Chart.js           |                1,788 |          540.3 |          772.4 |         642 |
| ECharts            |                4,427 |           99.4 |          253.9 |       1,171 |
| Highcharts + Boost | failed: page crashed |                |                |             |
| Oviyan             |                   73 |           11.0 |           11.0 |          70 |

A run that failed or took longer than 120 s is left out of its median: Highcharts + Boost, 5M: page crashed.

## Reading the numbers

- **Frame p95 is the number that matters for zoom and pan.** A value at the refresh interval (16.7 ms on the laptop, 11 ms on the phone) means the library kept up; twice that or more means it dropped frames.
- **Libraries make different trade-offs.** uPlot is built to draw a time series as fast as a canvas can; Oviyan does its layout in a Rust core and replays a display list; ECharts and Chart.js are general-purpose and do more per chart; Highcharts Boost draws with WebGL, so its numbers depend on the graphics driver (a headless run falls back to software rendering).
- **Sampling is not the same everywhere.** Oviyan, uPlot and Chart.js (min-max) keep spikes; ECharts' `lttb` can drop them. The picture is the same at this size, but the work is not.
- **Runs differ.** A p95 rests on a few slow frames, so treat small gaps as noise.
- **First frame includes data conversion.** Chart.js, ECharts and Highcharts want object or pair arrays, which costs time and memory at 1M and 5M points.
- **Two devices, one browser engine, one chart.** Real dashboards have several charts, axes, a legend and a tooltip. Use these numbers for the order of magnitude, and run `bench-compare` on your own data and hardware before you decide.

## Not run

| Library                                                            | Why                                       | Vendor claim (not checked)                 |
| ------------------------------------------------------------------ | ----------------------------------------- | ------------------------------------------ |
| [LightningChart JS](https://lightningchart.com/js-charts/)         | Needs a licence key, and draws on the GPU | 100 million points in 1.07 s (static line) |
| [SciChart.js](https://www.scichart.com/javascript-chart-features/) | Needs a licence key, and draws on the GPU | over 100 million points at 60 FPS          |

These are GPU libraries aimed at much larger data than Oviyan's 2D canvas player. Oviyan's GPU backend is deferred until its benchmarks say it is needed ([ADR 0001](adr/0001-display-list-v0.md)).
