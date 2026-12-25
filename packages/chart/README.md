# @oviyan/chart

Line and bar charts on a canvas, drawn from a Rust core compiled to WebAssembly. Built for dashboards with millions of points.

![A plant monitor: three line series on three y axes, a time axis, a legend and a range slider](https://raw.githubusercontent.com/Naveen2070/oviyan/main/docs/images/showcase-plant.png)

- Once the index is built, a frame at 5 million points lays out in about 2 ms on a laptop and 3.5 ms on a phone; the engine reduces data to one min/max pair per pixel column.
- Lines and bars, mixed, up to 32 series; up to 4 y axes; time axis with time zones.
- Wheel, drag, pinch and key zoom and pan, a range slider and linked charts.
- Scrolling, toggleable legend and a hover tooltip for mouse and touch.
- About 91 KB of gzipped WASM (a SIMD build or a scalar build, whichever the browser can run) and 17 KB of JavaScript. Interaction and tooltip code load only when you turn them on.

## Install

```bash
npm install @oviyan/chart
```

Needs a browser with WebAssembly (bulk memory, sign extension, non-trapping float-to-int): current Chrome, Edge, Firefox and Safari. Automated tests run in Chromium only. Bundlers such as Vite, webpack and Next.js ship the engine's `.wasm` file by themselves.

## Use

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

chart.update({ series: [{ type: "bar", y: [3, 7] }], xAxis: { categories: ["a", "b"] } });
chart.destroy();
```

`createChart` returns a handle at once and draws when the engine has loaded (`chart.ready`). Pass `mode: 'async'` to `await` it, or `await initOviyan()` once and use `mode: 'sync'`.

Where a `.wasm` file cannot be shipped, load the engine from inside the script:

```ts
import { initInline } from "@oviyan/chart/inline";
await initInline();
```

## Entries

| Import                   | What it holds                                    |
| ------------------------ | ------------------------------------------------ |
| `@oviyan/chart`          | `createChart`, `initOviyan`, types               |
| `@oviyan/chart/inline`   | `initInline`: the engine inside the script       |
| `@oviyan/chart/interact` | Wheel, drag, pinch, keys, slider (loaded lazily) |
| `@oviyan/chart/hover`    | Tooltip and overlay (loaded lazily)              |
| `@oviyan/chart/svg`      | `toSvg`: the drawn chart as an SVG string        |

## Documentation

- Docs site: <https://oviyan.naveenr.in>
- [Web API: every option, method and error code](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md)
- [Getting started](https://oviyan.naveenr.in/getting-started/), [zoom and pan](https://oviyan.naveenr.in/guides/zoom-pan/), [tooltips](https://oviyan.naveenr.in/guides/tooltips/), [legend and y axes](https://oviyan.naveenr.in/guides/legend-axes/)
- [Benchmarks](https://github.com/Naveen2070/oviyan/blob/main/docs/BASELINE.md)

Also available: [`@oviyan/react`](https://www.npmjs.com/package/@oviyan/react), [`@oviyan/angular`](https://www.npmjs.com/package/@oviyan/angular).

## Status

Version 0.x is experimental: the API may change before 1.0. See the [changelog](https://github.com/Naveen2070/oviyan/blob/main/CHANGELOG.md).

## Where Oviyan is going

Oviyan is a cross-platform chart engine at its first release. Line and bar charts on the web are the start.

|             | Today (0.1)                              | Planned                                            |
| ----------- | ---------------------------------------- | -------------------------------------------------- |
| Chart types | Line, bar and mixed                      | Area, scatter and more                             |
| Platforms   | Web: plain TypeScript, React and Angular | Native iOS and Android, then React Native and Expo |
| Export      | SVG, from Rust                           | PNG and PDF                                        |
| Quality     | Zoom, pan, linked charts, tooltips       | Animation, accessibility, a stable API             |

In our December 2026 benchmarks, zoom and pan on a 5 million point line chart kept up with the screen on a laptop and an Android phone ([comparison](https://github.com/Naveen2070/oviyan/blob/main/docs/COMPARISON.md)). We measure again as the engine improves. Planned items are not available yet and can change; see the [roadmap](https://github.com/Naveen2070/oviyan/blob/main/ROADMAP.md).

## License

MIT OR Apache-2.0
