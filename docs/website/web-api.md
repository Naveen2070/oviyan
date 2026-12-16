# Web API

> Curated web summary of `@oviyan/chart`. For every field constraint, axis rule, and error code, read the [full Web API specification](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md).

## Entry points

```ts
import { createChart, initOviyan } from "@oviyan/chart";

const chart = createChart(container, options);
await chart.ready;
```

- `createChart(container, options)` mounts a Canvas 2D chart inside a sized HTML element.
- `initOviyan({ wasmUrl? })` preloads the WASM module (used with `mode: "sync"`).
- Creation `mode`: `"deferred"` _(default, returns a handle right away)_, `"async"` _(returns a Promise)_, or `"sync"`.

## Core options

| Option                                 | Purpose                                                                                                                     |
| -------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `series`                               | Up to 32 `"line"` or `"bar"` series (`y` required; `x` required on time axes and non-category bars).                        |
| `xAxis`                                | `"value"`, `"category"` (with `categories`), or `"time"` (epoch ms, optional `tz` / `formatTick`, `minRange` / `maxRange`). |
| `yAxis`                                | 1 to 4 axes (`unit`, `side`, `min`, `max`, `labelWidth`).                                                                   |
| `legend`                               | `boolean` or `{ position, layout, height, width, toggle }` (shown by default for 2+ series).                                |
| `hiddenSeries` / `defaultHiddenSeries` | Controlled or initial hidden series keys (`id`, or `"#"` + index).                                                          |
| `viewport` / `defaultViewport`         | Visible `{ min, max }` x window; `group` links multiple charts together.                                                    |
| `interactive` / `drag` / `slider`      | Enables wheel/drag/pinch/key navigation (`@oviyan/chart/interact`).                                                         |
| `tooltip`                              | `false` or `{ mode: "grouped" \| "solo", formatX, formatY, render }` (`@oviyan/chart/hover`).                               |
| `maxPoints`                            | Total point cap across all series (default `10,000,000`, max `20,000,000`).                                                 |

## Handle methods

- `chart.update(partial)` — Replaces data and shallow-merges options; invalid updates are rejected without changing the current chart.
- `chart.setViewport(range)` / `chart.clearViewport()` / `chart.getViewport()`.
- `chart.getLegendItems()` — Returns resolved colors, units, axes, and visibility.
- `chart.subscribe(fn)` — Listens to `ViewportEvent` changes (`{ min, max, seq, final }`) and returns an unsubscribe function.
- `chart.destroy()` — Releases canvases, observers, and WASM resources.

## Common error codes

Errors are sent to `onError(code, message)` (or `console.warn` when unset):

- `1001` — WASM engine failed to load.
- `1002` — Invalid web option (e.g., invalid `tz`, mismatched category length, bad `viewport` or `minRange`).
- `9` / `10` / `21` — Core config errors (`LengthMismatch`, `TooManyItems`, or `BarXMismatch` when bar series do not share `x`).

---

Need full details on time-axis tier rounding, bar slot math, or every validation check? See the [full `docs/web-api.md`](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md) and [web-toolchain.md](https://github.com/Naveen2070/oviyan/blob/main/docs/web-toolchain.md).
