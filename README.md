# Oviyan (ஓவியன்)

<!-- markdownlint-disable MD033 -->
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
  <img src="docs/images/logo-light.svg" alt="Oviyan logo" width="220">
</picture>
<!-- markdownlint-enable MD033 -->

[![CI](https://github.com/Naveen2070/oviyan/actions/workflows/ci.yml/badge.svg)](https://github.com/Naveen2070/oviyan/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

A chart engine for dashboards with millions of points. A Rust core does the layout and writes a flat, versioned **display list**; thin players replay it. Canvas 2D on the web and SVG export today; iOS and Android players are planned and will replay the same list. The core never draws.

![A plant monitor: three line series on three y axes, a time axis, a legend and a range slider](docs/images/showcase-plant.png)

## Should you use it?

**Yes, if** you show line or bar charts over large time series and people zoom and pan them: in our runs a 5 million point chart kept up with the screen on a laptop and a phone. Peaks and gaps survive downsampling, and several y axes, time zones, linked charts, legend toggling and tooltips are built in.

**Look elsewhere, if** you need, today, the smallest library (uPlot is about a quarter of the size and reaches the first frame sooner on most sizes), chart types beyond line and bar, more than 10,000 bars, a tooltip that keyboard and screen reader users can reach, or a mature library: this is an experimental `0.x`.

See the [comparison](docs/COMPARISON.md) for the numbers.

## Where Oviyan is going

Oviyan is a cross-platform chart engine at its first release. Line and bar charts on the web are the start.

|             | Today (0.1)                              | Planned                                            |
| ----------- | ---------------------------------------- | -------------------------------------------------- |
| Chart types | Line, bar and mixed                      | Area, scatter and more                             |
| Platforms   | Web: plain TypeScript, React and Angular | Native iOS and Android, then React Native and Expo |
| Export      | SVG, from Rust                           | PNG and PDF                                        |
| Quality     | Zoom, pan, linked charts, tooltips       | Animation, accessibility, a stable API             |

In our December 2026 benchmarks, zoom and pan on a 5 million point line chart kept up with the screen on a laptop and an Android phone ([comparison](docs/COMPARISON.md)). We measure again as the engine improves. Planned items are not available yet and can change; see the [roadmap](ROADMAP.md).

## Highlights

- **Millions of points.** A min/max pyramid reduces data to one pair per pixel column: once the index is built, a frame at 5 million points lays out in about 2 ms on a laptop and 3.5 ms on a phone ([benchmarks](docs/BASELINE.md)).
- **Line and bar charts**, alone or mixed, up to 32 series on shared axes.
- **Up to 4 y axes** with units, and a **time axis** with calendar ticks and time zones.
- **Zoom and pan** by wheel, drag, pinch, keys or a range slider; **linked charts** share one x window.
- **Scrolling legend** with click and keyboard toggling, and a **hover tooltip** for mouse and touch.
- **SVG export** from the same display list, with no browser.
- **Size is measured and gated:** about 91 KB of gzipped WASM and 17 KB of JavaScript (108 KB together; a browser loads one of the two WASM builds), checked in CI. Smaller libraries exist; see the [comparison](docs/COMPARISON.md).
- **Frameworks:** plain TypeScript, React 18/19 and Angular 21/22.

## Install

The packages are not on npm yet; these commands work once 0.1.0 is published.

```bash
npm install @oviyan/chart          # plain TypeScript or any framework
npm install @oviyan/react          # React (also needs @oviyan/chart)
npm install @oviyan/angular        # Angular (also needs @oviyan/chart)
```

Rust crates: `oviyan-core` (layout and display list), `oviyan-export` (SVG), `oviyan-ffi` (WASM bindings).

## Quick start

```ts
import { createChart } from "@oviyan/chart";

// the container needs its own size and should hold only the chart
const chart = createChart(document.getElementById("chart")!, {
  series: [
    { type: "line", name: "input", y: [3, 7, 5, 9, 1] },
    { type: "line", name: "output", y: [2, 6, 6, 7, 3] },
  ],
  onError: (code, message) => console.error(code, message),
});
```

```tsx
<Chart series={series} width={600} height={300} /> // @oviyan/react
```

```html
<oviyan-chart [series]="series" [width]="600" [height]="300" /> <!-- @oviyan/angular -->
```

The browser needs WebAssembly with bulk memory, sign extension and non-trapping float-to-int conversion (current Chrome, Edge, Firefox and Safari; automated tests run in Chromium only). Angular needs one setup step: `ng add @oviyan/angular`.

## Documentation

Full docs: **[oviyan.naveenr.in](https://oviyan.naveenr.in)**

| Read                                                          | For                                                      |
| ------------------------------------------------------------- | -------------------------------------------------------- |
| [Getting started](https://oviyan.naveenr.in/getting-started/) | Install, first chart, loading the engine                 |
| [Web API](docs/web-api.md)                                    | Every option, handle method and error code               |
| [Guides](https://oviyan.naveenr.in/guides/zoom-pan/)          | Zoom and pan, tooltips, legend and y axes                |
| [SVG export](docs/svg-export.md)                              | Headless export and how it differs from the canvas       |
| [Display list format](docs/display-list-format.md)            | The byte format, opcodes and header                      |
| [Decisions](docs/adr/)                                        | Why each design choice was made (ADRs)                   |
| [Benchmarks](docs/BASELINE.md)                                | Measured numbers per device and engine                   |
| [Comparison](docs/COMPARISON.md)                              | Measured against uPlot, Chart.js, ECharts and Highcharts |

Three complete dashboards on sample data are in [`showcase/`](showcase/), in plain JavaScript, React and Angular.

## Packages

| Package           | What it is                                              |
| ----------------- | ------------------------------------------------------- |
| `@oviyan/chart`   | The web chart: `createChart` over WASM and Canvas 2D    |
| `@oviyan/react`   | React component                                         |
| `@oviyan/angular` | Angular component, with an `ng add` command             |
| `oviyan-core`     | Rust: scales, ticks, downsampling, layout, display list |
| `oviyan-export`   | Rust: display list to SVG                               |
| `oviyan-ffi`      | The WebAssembly bindings of the core                    |

## Status

Version 0.1 is experimental: the API and the display-list format may change before 1.0. What is done and what comes next (PNG and PDF export, native iOS and Android players, React Native, more chart types) is in the [roadmap](ROADMAP.md). Changes are listed in the [changelog](CHANGELOG.md).

## Contributing

Setup, tests, goldens and benchmarks are in [CONTRIBUTING.md](CONTRIBUTING.md). Project context for contributors and agents is in [AGENTS.md](AGENTS.md).

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you state otherwise, any contribution you submit is dual-licensed as above, with no extra terms.
