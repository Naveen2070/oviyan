# Web API

> Reference for `@oviyan/chart`, version `0.x` (experimental). The axis rules, time tick tiers and bar slot math are in the [full specification](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md).

## Entry points

| Import                   | Gives                                          |
| ------------------------ | ---------------------------------------------- |
| `@oviyan/chart`          | `createChart`, `initOviyan` and the types      |
| `@oviyan/chart/interact` | `attachInteraction` (wheel, drag, pinch, keys) |
| `@oviyan/chart/hover`    | `attachHover` (tooltip)                        |
| `@oviyan/chart/inline`   | `initInline` (the engine inside the script)    |
| `@oviyan/chart/svg`      | `toSvg` (the drawn chart as an SVG string)     |

`@oviyan/chart/internal` is for the wrapper packages only. It is not a public API.

## Functions

```ts
function createChart(container: HTMLElement, options: ChartOptions & { mode: "async" }): Promise<ChartHandle>;
function createChart(container: HTMLElement, options: ChartOptions): ChartHandle;
function initOviyan(options?: { wasmUrl?: string | URL }): Promise<void>;
function initInline(): Promise<void>; // @oviyan/chart/inline
function attachInteraction(chart: ChartHandle, options?: InteractionOptions): () => void; // @oviyan/chart/interact
function attachHover(
  chart: ChartHandle,
  read: () => { tooltip: TooltipOptions; onHover?: (event: HoverEvent | null) => void },
): () => void; // @oviyan/chart/hover
```

`InteractionOptions` is `{ drag?: "pan" | "zoom"; slider?: boolean; tooltip?: boolean }`. Set `tooltip: true` when you also attach the tooltip, so a tap or long press is not read as a pan. Both `attach` functions return a function that turns the feature off.

`createChart` throws if `container` is missing, or if `mode` is `"sync"` and the engine is not loaded.

| `mode`                 | Behaviour                                                     |
| ---------------------- | ------------------------------------------------------------- |
| `"deferred"` (default) | Returns a handle at once. Draws when the engine has loaded.   |
| `"async"`              | Returns a promise of the handle, after the engine has loaded. |
| `"sync"`               | Returns a handle. Call `await initOviyan()` first.            |

## ChartOptions

| Field                  | Type                                      | Default                    | Meaning                                                                                                   |
| ---------------------- | ----------------------------------------- | -------------------------- | --------------------------------------------------------------------------------------------------------- |
| `series`               | `Series[]`                                | required                   | 1 to 32 series, any mix of line, area, bar, scatter; candlestick with lines only; a heatmap or pie alone. |
| `xAxis`                | `XAxis`                                   | see below                  | The x axis.                                                                                               |
| `yAxis`                | `YAxis[]`                                 | one left axis              | 1 to 4 axes.                                                                                              |
| `colorAxisUnits`       | `boolean`                                 | `false`                    | Writes each unit in the colour of the first visible series on its axis.                                   |
| `legend`               | `boolean \| Legend`                       | shown for 2 or more series | `false` hides it.                                                                                         |
| `hiddenSeries`         | `string[]`                                | none                       | Keys of hidden series. You own the set (controlled).                                                      |
| `defaultHiddenSeries`  | `string[]`                                | none                       | Hidden at the start. The chart owns the set. Only the first value counts.                                 |
| `onHiddenSeriesChange` | `(keys: string[]) => void`                | none                       | A viewer hid or showed a series.                                                                          |
| `width`                | `number`                                  | container width            | CSS pixels.                                                                                               |
| `height`               | `number`                                  | container height           | CSS pixels.                                                                                               |
| `fontFamily`           | `string`                                  | `"sans-serif"`             | Font for labels.                                                                                          |
| `maxPoints`            | `number`                                  | `10_000_000`               | Points over all series. Whole number, at most `20_000_000`.                                               |
| `viewport`             | `ViewportRange`                           | all data                   | The x window to show.                                                                                     |
| `defaultViewport`      | `ViewportRange`                           | all data                   | Where a reset goes. Also the start when `viewport` is absent.                                             |
| `group`                | `string`                                  | none                       | 1 to 256 characters. Charts with the same value share one x window.                                       |
| `interactive`          | `boolean`                                 | `false`                    | Components only. Turns on zoom and pan.                                                                   |
| `drag`                 | `"pan" \| "zoom"`                         | `"pan"`                    | Components only. What a mouse drag does.                                                                  |
| `slider`               | `boolean`                                 | `false`                    | Components only. Range slider under the chart.                                                            |
| `tooltip`              | `false \| TooltipOptions`                 | off                        | Components only. Hover tooltip.                                                                           |
| `onHover`              | `(event: HoverEvent \| null) => void`     | none                       | Components only. Needs `tooltip`.                                                                         |
| `onViewportChange`     | `(event: ViewportEvent) => void`          | none                       | The drawn window changed.                                                                                 |
| `onError`              | `(code: number, message: string) => void` | `console.warn`             | See Errors below.                                                                                         |
| `mode`                 | `"deferred" \| "async" \| "sync"`         | `"deferred"`               | Creation mode. `update` cannot change it.                                                                 |

"Components only" means `createChart` checks the value but does not act on it. With `createChart`, use `attachInteraction` and `attachHover`.

A missing size comes from the content box of the container (padding excluded). A zero size draws nothing.

## Faster first draw

- Call `initOviyan()` when the app starts if the first chart appears later: the engine downloads early, and only once.
- For line, area, scatter and candlestick data taken at a fixed interval, pass `x: { start, step }` instead of an array: no x array is copied or checked.

## Series

| Field                 | Type                                                                            | Default                   | Meaning                                                                        |
| --------------------- | ------------------------------------------------------------------------------- | ------------------------- | ------------------------------------------------------------------------------ |
| `type`                | `"line" \| "area" \| "bar" \| "scatter" \| "candlestick" \| "heatmap" \| "pie"` | required                  |                                                                                |
| `y`                   | `Float32Array \| number[]`                                                      | required                  | Values. A value that is not finite is a gap.                                   |
| `x`                   | `Float64Array \| number[] \| { start, step }`                                   | 0, 1, 2, ...              | See below.                                                                     |
| `id`                  | `string`                                                                        | `"#"` + 0-based index     | 1 to 256 UTF-16 units, unique, not starting with `#`. The key for hiding.      |
| `name`                | `string`                                                                        | `"Series N"`              | At most 256 bytes of UTF-8.                                                    |
| `color`               | `string`                                                                        | palette                   | `#RRGGBB` or `#RRGGBBAA`.                                                      |
| `yAxis`               | `number`                                                                        | `0`                       | Index into `ChartOptions.yAxis`.                                               |
| `open`, `high`, `low` | `Float32Array \| number[]`                                                      | required on a candlestick | `y` is the close.                                                              |
| `style`               | `"candle" \| "ohlc"`                                                            | `"candle"`                | Candlestick only.                                                              |
| `columns`             | `number`                                                                        | required on a heatmap     | Cells in one row of `y`.                                                       |
| `rows`                | `string[] \| { start, step }`                                                   | 0, 1, 2, ...              | Heatmap only: names top down, or positions bottom up.                          |
| `colorScale`          | `{ type, min, max, center }`                                                    | sequential, data's range  | Heatmap only. `type` is `"sequential"` or `"diverging"`.                       |
| `names`               | `string[]`                                                                      | required on a pie         | One unique name per value.                                                     |
| `innerRadius`         | `number`                                                                        | `0`                       | Pie only: the hole, up to 0.9 of the radius.                                   |
| `downColor`           | `string`                                                                        | `#C4262E`                 | Candlestick only: the falling colour. `color` sets the rising one (`#0A9E86`). |

A candlestick chart may also hold lines, but no bar, area or scatter series (error 22). In the candle style only colour shows whether a candle rose or fell; use `style: "ohlc"` or your own colours where that matters. Two candlestick series are drawn over each other.

A heatmap draws `y` as a grid of coloured cells, row by row. It is the only series of its chart (error 23), has no zoom or pan, and shows a colour key instead of a legend. Cells show values by colour only; numbers appear in the tooltip and the key's labels. On a desktop PC, hundreds of thousands of cells redraw in about 50 to 130 ms. See the [full rules](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md#heatmap).

A pie draws one slice per value of `y`, named by `names`, with `innerRadius` for a donut. It is the only series of its chart (error 24), has no zoom or pan, and its legend and `hiddenSeries` go by slice name. See the [full rules](https://github.com/Naveen2070/oviyan/blob/main/docs/web-api.md#pie).

Rules for `x`:

- Evenly spaced x: `{ start, step }` puts point `i` at `start + i * step`. `start` is finite, `step` is above 0. Line, area, scatter and candlestick series. Nothing is scanned or copied for x.
- On a time axis every series needs `x`, in epoch milliseconds.
- A bar on a value or time axis needs `x`: finite, in non-decreasing order, and the same for all bar series.
- On a category axis `x` is ignored. Each series needs one `y` per category.

## XAxis

| Field        | Type                                        | Default   | Meaning                                                                   |
| ------------ | ------------------------------------------- | --------- | ------------------------------------------------------------------------- |
| `type`       | `"category" \| "value" \| "time"`           | see below | `"time"` means x is epoch milliseconds.                                   |
| `categories` | `string[]`                                  | none      | Required on a category axis. At most 512. Not allowed on the other types. |
| `tz`         | `string`                                    | UTC       | Time axis only. An IANA zone name or `"local"`.                           |
| `offset`     | `(utcMs: number) => number`                 | UTC       | Time axis only. Milliseconds to add to UTC. Not together with `tz`.       |
| `formatTick` | `(utcMs: number, tier: TimeTier) => string` | English   | Time axis only. Replaces a tick label.                                    |
| `minRange`   | `number`                                    | none      | Narrowest visible window, in x units. Above 0.                            |
| `maxRange`   | `number`                                    | none      | Widest visible window. Not below `minRange`.                              |

Without `type`, the axis is `"category"` if there is a bar series or `categories`, else `"value"`.

`TimeTier` is `"year" | "month" | "day" | "hour" | "minute" | "second"`.

## YAxis

| Field        | Type                | Default                           | Meaning                                        |
| ------------ | ------------------- | --------------------------------- | ---------------------------------------------- |
| `unit`       | `string`            | none                              | Written above the axis. At most 32 bytes.      |
| `side`       | `"left" \| "right"` | left, right, left, right by order |                                                |
| `min`, `max` | `number`            | from the data                     | A fixed end. Data outside is clipped.          |
| `labelWidth` | `number`            | fits the labels                   | Least width of the label column, 0 to 1000 px. |

## Legend

| Field      | Type                            | Default                 | Meaning                            |
| ---------- | ------------------------------- | ----------------------- | ---------------------------------- |
| `position` | `"bottom" \| "left" \| "right"` | `"bottom"`              |                                    |
| `layout`   | `"grid" \| "line"`              | `"grid"`                | Bottom legend only.                |
| `height`   | `number`                        | 106                     | Bottom grid only. At most 160.     |
| `width`    | `number`                        | 140                     | Left or right only. 60 to 220.     |
| `toggle`   | `boolean`                       | on for 2 or more series | A click hides or shows the series. |

## ChartHandle

| Member                 | Meaning                                                                                                    |
| ---------------------- | ---------------------------------------------------------------------------------------------------------- |
| `ready: Promise<void>` | Resolves when the engine has loaded. The first draw follows on the next frame. Rejects if loading fails.   |
| `update(partial)`      | Shallow-merges options (all but `mode`). An invalid update is rejected as a whole. Throws after `destroy`. |
| `getViewport()`        | `{ min, max, seq }`. Before the first draw with no request it is `0` to `1`.                               |
| `setViewport(range)`   | Asks for a window. The chart draws the nearest one its data and limits allow.                              |
| `clearViewport()`      | Shows all the data.                                                                                        |
| `subscribe(fn)`        | Calls `fn` with each `ViewportEvent`. Returns the unsubscribe function.                                    |
| `getLegendItems()`     | One `LegendItem` per series of the last drawn chart, also with `legend: false`.                            |
| `destroy()`            | Removes the chart and frees its memory. Safe to call twice.                                                |

`update` replaces `series`; it does not append. To remove an option pass it as `undefined`, for example `xAxis: undefined` when a bar chart becomes a line chart.

## Events and types

### ViewportRange and ViewportEvent

| Type            | Fields                                                              |
| --------------- | ------------------------------------------------------------------- |
| `ViewportRange` | `min`, `max` in x units. Finite, within ±1e17. Reversed is swapped. |
| `ViewportEvent` | `min`, `max`, `seq`, `final`                                        |

`seq` rises by one in each frame whose window changed. `final` is `false` while a gesture is under way. The first draw sends no event.

### LegendItem

| Field     | Type                                                                            | Meaning                           |
| --------- | ------------------------------------------------------------------------------- | --------------------------------- |
| `id`      | `string`                                                                        | The series key.                   |
| `name`    | `string`                                                                        | The name, or `Series N`.          |
| `color`   | `string`                                                                        | As drawn, lower-case `#rrggbbaa`. |
| `unit`    | `string`                                                                        | Unit of its y axis, or `""`.      |
| `axis`    | `number`                                                                        | Y axis index.                     |
| `visible` | `boolean`                                                                       | `false` when hidden.              |
| `kind`    | `"line" \| "area" \| "bar" \| "scatter" \| "candlestick" \| "heatmap" \| "pie"` |                                   |

### Tooltip types

```ts
interface TooltipOptions {
  mode?: "grouped" | "solo"; // default "grouped"
  formatX?(x: number, ctx: HoverContext): string;
  formatY?(y: number, series: HoverSeries): string;
  render?(event: HoverEvent, box: HTMLElement): void;
}
interface HoverContext {
  axis: "time" | "value" | "category";
  tz?: string;
  category?: string;
  index: number;
}
interface HoverSeries {
  name: string;
  index: number;
  unit?: string;
}
interface HoverEvent {
  mode: "grouped" | "solo";
  x: number;
  px: number;
  py: number;
  hits: HoverHit[];
  nearest: number;
}
interface HoverHit {
  series: number;
  name: string;
  color: string;
  kind: "line" | "area" | "bar" | "scatter" | "candlestick" | "heatmap" | "pie";
  index: number; // of a merged candle, its first row
  x: number;
  y: number; // of a candle, its close
  open?: number; // open, high, low and rows: candlestick hits only
  high?: number;
  low?: number;
  rows?: number; // rows merged into the candle
  row?: string | number; // row, column, count, min and max: heatmap hits only
  column?: string | number;
  count?: number;
  share?: number; // pie hits only: 0 to 1
  min?: number;
  max?: number;
  px: number;
  py: number;
}
```

When candlestick rows stand closer than 4 pixels, one candle is drawn for each 4 pixel cell, and `rows` says how many rows it holds. The [tooltip guide](/guides/tooltips) explains the other fields.

`@oviyan/chart` exports these types: `ChartHandle`, `ChartOptions`, `CreationMode`, `HoverContext`, `HoverEvent`, `HoverHit`, `HoverSeries`, `Legend`, `LegendItem`, `RegularX`, `Series`, `TimeTier`, `TooltipOptions`, `ViewportEvent`, `ViewportRange`, `XAxis`, `YAxis`.

## Errors

`onError(code, message)` receives these. Without `onError` the message goes to `console.warn`. The chart keeps its last good picture.

| Code | Name                   | Meaning                                                         |
| ---- | ---------------------- | --------------------------------------------------------------- |
| 1    | `InvalidDpr`           | The device pixel ratio is not finite, not positive or above 16. |
| 2    | `InvalidTickCount`     | Too many ticks requested.                                       |
| 3    | `InvalidDomain`        | An axis domain is not finite or is reversed.                    |
| 4    | `InvalidBandPadding`   | Bar padding is out of range.                                    |
| 5    | `InvalidLogDomain`     | A log scale domain is not positive.                             |
| 6    | `ViewportTooLarge`     | Width or height is above 16,384.                                |
| 7    | `InvalidViewport`      | Width or height is negative or not finite.                      |
| 8    | `UnsortedX`            | x values go backwards or are not finite.                        |
| 9    | `LengthMismatch`       | x and y, or categories and y, differ in length.                 |
| 10   | `TooManyItems`         | More points, labels or bars than the cap.                       |
| 11   | `InvalidFontSize`      | The font size is not finite or not positive.                    |
| 12   | `OptionsTruncated`     | The options sent to the engine end inside a record.             |
| 13   | `OptionsBadValue`      | A value sent to the engine is malformed.                        |
| 14   | `TooManySeries`        | More than 32 series.                                            |
| 15   | `NameTooLong`          | A series name is above 256 bytes.                               |
| 16   | `BarSeriesUnsupported` | Reserved. Not returned.                                         |
| 17   | `InvalidPointBudget`   | The point limit is above 20,000,000.                            |
| 18   | `TooManyAxes`          | More than 4 y axes.                                             |
| 19   | `InvalidAxisIndex`     | A series names a y axis the chart does not have.                |
| 20   | `UnitTooLong`          | A y axis unit is above 32 bytes.                                |
| 21   | `BarXMismatch`         | Bar series of one chart do not share one x.                     |
| 22   | `CandlestickMix`       | A bar, area or scatter series shares a chart with candlesticks. |
| 23   | `HeatmapMix`           | A heatmap shares a chart with another series.                   |
| 24   | `PieMix`               | A pie shares a chart with another series.                       |
| 1000 | `HostCallbackFailed`   | A time axis callback or text measuring threw.                   |
| 1001 | `ChartEngineCrashed`   | The engine failed to load or stopped working.                   |
| 1002 | `InvalidOption`        | An option or window request is invalid. The message names it.   |

Codes are only added. A tooltip formatter, `onHover`, `onViewportChange` or `onHiddenSeriesChange` that throws is written to `console.warn` instead.
