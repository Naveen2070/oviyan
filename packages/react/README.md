# @oviyan/react

React component for [`@oviyan/chart`](https://www.npmjs.com/package/@oviyan/chart): line and bar charts for millions of points, drawn on a canvas from a Rust core.

![A plant monitor: three line series on three y axes, a time axis, a legend and a range slider](https://raw.githubusercontent.com/Naveen2070/oviyan/main/docs/images/showcase-plant.png)

## Install

This package is not on npm yet; the command works once 0.1.0 is published.

```bash
npm install @oviyan/react @oviyan/chart
```

React 18 or 19. Client only: on a server the component renders an empty element with the chart's size.

## Use

```tsx
import { Chart, type Series } from "@oviyan/react";

const series: Series[] = [{ type: "line", y: [3, 7, 5, 9, 1] }]; // keep it stable

export function Sales() {
  return <Chart series={series} width={600} height={300} onError={(code, message) => console.error(code, message)} />;
}
```

Keep `series`, `xAxis` and `yAxis` in state or a constant: a new object copies the data into the engine again.

Turn on zoom, pan and the tooltip with props:

```tsx
<Chart series={series} interactive slider tooltip={{ mode: "grouped" }} group="plant" />
```

A ref gives the viewport calls, and `useViewport` re-renders on each change:

```tsx
const chart = useRef<ChartViewportHandle>(null);
const view = useViewport(chart); // { min, max, seq } or undefined
// <Chart ref={chart} series={series} /> ... chart.current?.setViewport({ min: 100, max: 200 });
```

## Documentation

- Docs site: <https://oviyan.naveenr.in> ([React guide](https://oviyan.naveenr.in/frameworks/react/))
- [Web API: props, options and error codes](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md#react)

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
