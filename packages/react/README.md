# @oviyan/react

React component for [`@oviyan/chart`](https://www.npmjs.com/package/@oviyan/chart): line and bar charts for millions of points, drawn on a canvas from a Rust core.

![A plant monitor: three line series on three y axes, a time axis, a legend and a range slider](https://raw.githubusercontent.com/Naveen2070/oviyan/main/docs/images/showcase-plant.png)

## Install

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
<Chart series={series} interactive slider tooltip group="plant" />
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

## License

MIT OR Apache-2.0
