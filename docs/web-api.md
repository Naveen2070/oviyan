# Web API

> Experimental, `0.x`. Implemented in `packages/chart`.

Decisions behind this page are in [`docs/adr/`](adr/), 0002 to 0019.

## Words used

| Word         | Meaning                                                                                        |
| ------------ | ---------------------------------------------------------------------------------------------- |
| Display list | The flat list of drawing instructions the Rust core writes ([format](display-list-format.md)). |
| Player       | Code that draws a display list, here on a Canvas 2D.                                           |
| Host         | The application, or the layer, that embeds the core.                                           |
| Handle       | The object returned by `createChart`.                                                          |
| Series       | One set of data drawn as a line or as bars.                                                    |
| Measurer     | The callback that returns the width of a label.                                                |
| Options blob | The packed bytes that carry options into WASM.                                                 |
| DPR          | Device pixel ratio.                                                                            |
| Golden       | A saved text dump of a display list that tests compare against.                                |

## TypeScript signatures

```ts
export type CreationMode = 'deferred' | 'async' | 'sync';

export interface Series {
  type: 'line' | 'area' | 'bar' | 'scatter' | 'candlestick' | 'heatmap' | 'pie';
  id?: string; // the series key for hiddenSeries; 1 to 256 UTF-16 units, not starting with '#', unique; default '#' and the 0-based index
  name?: string;
  color?: string; // '#RRGGBB' or '#RRGGBBAA'
  x?: Float64Array | number[] | { start: number; step: number }; // the object form: see below
  y: Float32Array | number[]; // on a candlestick, the close
  open?: Float32Array | number[]; // open, high and low: required on a candlestick
  high?: Float32Array | number[];
  low?: Float32Array | number[];
  style?: 'candle' | 'ohlc'; // candlestick only, default 'candle'
  downColor?: string; // candlestick only: the falling colour
  columns?: number; // heatmap, required: cells in one row of y
  rows?: string[] | { start: number; step: number }; // heatmap: names top down, or positions bottom up
  colorScale?: { type?: 'sequential' | 'diverging'; min?: number; max?: number; center?: number }; // heatmap only
  names?: string[]; // pie, required: one unique name per value
  innerRadius?: number; // pie only: the hole, 0 (default) to 0.9 of the radius
  yAxis?: number; // index into yAxis, default 0
}

export interface YAxis {
  unit?: string; // at most 32 bytes of UTF-8
  side?: 'left' | 'right'; // default by position: left, right, left, right
  min?: number;
  max?: number;
  labelWidth?: number; // least width of the label column in CSS pixels, 0 to 1000
}

export type TimeTier = 'year' | 'month' | 'day' | 'hour' | 'minute' | 'second';

export interface XAxis {
  type?: 'category' | 'value' | 'time'; // default 'value' for lines only, 'category' when any series is a bar
  categories?: string[];
  offset?: (utcMs: number) => number; // time axis: ms to add to UTC for local time; UTC when absent
  tz?: string; // time axis: an IANA zone name or 'local' (the viewer's zone); excludes offset
  formatTick?: (utcMs: number, tier: TimeTier) => string; // time axis: replaces a tick's label
  minRange?: number; // narrowest visible window, in x units (epoch ms on a time axis), above 0
  maxRange?: number; // widest visible window, same units, not below minRange
}

export interface ViewportRange {
  min: number;
  max: number;
}

export interface ViewportEvent {
  min: number; // the window the chart now draws
  max: number;
  seq: number; // rises by one in each frame whose window changed; never resets
  final: boolean; // false while a gesture is under way, true when it ends
}

export interface Legend {
  position?: 'bottom' | 'left' | 'right'; // default 'bottom'
  layout?: 'grid' | 'line'; // bottom only, default 'grid'
  height?: number; // bottom grid only, CSS pixels
  width?: number; // left and right only, CSS pixels
  toggle?: boolean; // click an entry to hide or show its series; default on with two or more series
}

export interface LegendItem {
  id: string; // the series id, or '#' and its 0-based index; for a pie slice, its name
  name: string; // the series name, or 'Series N'; never cut
  color: string; // as drawn, lower-case '#rrggbbaa'
  unit: string; // the unit of its y axis, or ''
  axis: number;
  visible: boolean;
  kind: 'line' | 'area' | 'bar' | 'scatter' | 'candlestick' | 'heatmap' | 'pie'; // the mark: a 12 x 3 line, or a 12 x 8 filled box for the others
}

export interface ChartOptions {
  series: Series[]; // up to 32 series, any mix of line, area, bar and scatter; bar series share one x; candlesticks mix with lines only; a heatmap or a pie is alone
  xAxis?: XAxis;
  yAxis?: YAxis[]; // 1 to 4
  colorAxisUnits?: boolean; // default false
  legend?: boolean | Legend; // shown for two or more series when absent
  hiddenSeries?: string[]; // series keys to hide; makes the chart controlled; see Legend toggling
  defaultHiddenSeries?: string[]; // the start of an uncontrolled chart; only the first accepted options count
  onHiddenSeriesChange?: (keys: string[]) => void; // a viewer's toggle or solo; never on mount or for a host change
  width?: number; // CSS pixels
  height?: number; // CSS pixels
  fontFamily?: string;
  maxPoints?: number; // points over all series; default 10,000,000, at most 20,000,000
  viewport?: ViewportRange; // the visible x window, in x units; see Viewport
  defaultViewport?: ViewportRange; // where a reset goes; the whole data when absent
  group?: string; // charts with the same id share one x window; see Linked charts
  interactive?: boolean; // wheel, drag, pinch and key input, in the components; see Input
  drag?: "pan" | "zoom"; // what a plain mouse drag does when interactive; default "pan"
  slider?: boolean; // a slider strip under the chart when interactive
  mode?: CreationMode; // default 'deferred'
  onError?: (code: number, message: string) => void;
  onViewportChange?: (event: ViewportEvent) => void;
  tooltip?: false | TooltipOptions; // see Hover and tooltip
  onHover?: (event: HoverEvent | null) => void;
}

export interface ChartHandle {
  readonly ready: Promise<void>;
  update(options: Partial<Omit<ChartOptions, 'mode'>>): void;
  getLegendItems(): LegendItem[];
  getViewport(): { min: number; max: number; seq: number };
  setViewport(viewport: ViewportRange): void;
  clearViewport(): void;
  subscribe(fn: (event: ViewportEvent) => void): () => void; // returns the unsubscribe function
  destroy(): void;
}

export function createChart(
  container: HTMLElement,
  options: ChartOptions & { mode: 'async' },
): Promise<ChartHandle>;
export function createChart(container: HTMLElement, options: ChartOptions): ChartHandle;

export function initOviyan(init?: { wasmUrl?: string | URL }): Promise<void>;
```

### Evenly spaced x

A line, area, scatter or candlestick series whose points are evenly spaced can declare that instead of sending an array: `x: { start, step }` puts point `i` at `start + i * step`, with a finite `start` and a `step` above 0. On a time axis both are in epoch milliseconds. Nothing is scanned or copied for x, so it is the fastest way to draw a large series. An omitted `x` is the same as `{ start: 0, step: 1 }`. A bar series needs an array.

- A chart with a bar takes a category axis (`xAxis.type` omitted or `category`, with `xAxis.categories`; every series, lines too, then uses the index of the category as x and ignores its own `x`), a value axis (`xAxis.type: 'value'`, bars with a numeric `x` and no `categories`) or a time axis (`xAxis.type: 'time'`, x in epoch milliseconds). See the table below. A chart of lines only takes `xAxis.type` omitted or `value` (or `time`), and no `categories`.
- A series without `x` uses 0, 1, 2 and so on, except a bar on a value or time axis and any series on a time axis, which need an `x`.
- A chart holds up to 32 series, any mix of `line`, `area`, `bar` and `scatter`, on shared axes (`candlestick` mixes with `line` only, see [Candlestick](#candlestick)). An area follows every rule for a line in this section. Lines each have their own `x` and length; bar series share one x (see below). A series without `color` takes the palette colour of its position (`#2C5282`, `#D9621E`, `#0A9E86`, `#8C6D00`, `#E0609A`, `#1D7A1D`, `#8A63F2`, `#C4262E`), repeating from the ninth series. Set `color` where more than eight series must differ.
- A series `name` is at most 256 bytes of UTF-8.
- A chart with bars on a category axis has at most 512 categories (error 10). On a value or time axis there is no such cap: the chart draws the bars in its window, and when the bars in the window times the bar series, plus about the chart's width in pixels for each line, exceed 524,288, it is error 10 (zoom in, or thin the data). More than 10,000 bars in total is not recommended: the chart logs one `console.warn` for its lifetime, since drawing and zooming get slower (see [BASELINE](BASELINE.md)).

| `xAxis.type`          | `categories`      | `x` of a bar                               | Result                                                                                  |
| --------------------- | ----------------- | ------------------------------------------ | --------------------------------------------------------------------------------------- |
| omitted or `category` | required, strings | ignored                                    | one place per category, at x = 0, 1, 2 and so on; every line has one value per category |
| `value` or `time`     | given             | any                                        | error 1002: `xAxis.categories applies to a category axis only`                          |
| `value` or `time`     | absent            | missing                                    | error 1002: `series[i].x is required with a value axis` (`time axis` on a time axis)    |
| `value` or `time`     | absent            | not finite, or not in non-decreasing order | error 1002 naming `series[i].x`                                                         |
| `value` or `time`     | absent            | length differs from `y`                    | error 9                                                                                 |
| `value` or `time`     | absent            | differs between two bar series             | error 21 `BarXMismatch`: `bar series of one chart must share one x`                     |

- A line on a category axis with a number of values different from the categories is error 1002 from the web layer (`series[i] has N values but there are M categories`); a bar with a different number is error 9 from the engine.
- Bar series share one x: on a value or time axis every bar series passes the same numbers (an identical array reference is accepted at once). On a category axis they share the categories.
- A line keeps its own `x` on a value or time axis, drawn at its true position; it may differ from the bars' x and from other lines.

An `area` series is a line that is also filled, in its colour at a quarter of the alpha, down or up to zero; when the y range does not include zero, to the plot edge nearest to it. A gap in the data is a gap in the fill, and a single point between gaps has its dot and no fill. Areas are not stacked: each is drawn over the ones before it. In the 524,288 limit on bars, each area takes about twice the chart's width.

A `scatter` series is a dot 6 pixels across at each point, and its x may be in any order. Dots are round; when a chart draws more than 5,000 of them, they are all square, which a canvas draws much faster. Each series draws at most one dot in each 6 pixel cell of the plot, the first such point in your data; when a very large chart could not hold the dots, the cell grows. A point whose x or y is not a finite number is skipped. Hover reports only dots that are drawn, with the `index` of the point in your data. Layout looks at every point each time: on a desktop PC, a million points redraw at 30 to 60 frames a second, and five million at about 12 to 15.

### Candlestick

A `candlestick` series draws one candle for each row: a body from `open` to the close (`y`) and a wick from `low` to `high`. With `style: 'ohlc'` it draws OHLC bars instead: a vertical line from `low` to `high`, a tick to the left at `open` and a tick to the right at the close. `open`, `high`, `low` and `y` have one length (error 9 otherwise). A row is a gap when any of the four is not finite, when `high` is below `low`, or when `open` or the close lies outside `low` to `high`.

A candle is rising when its close is at or above its open. The defaults are `#0A9E86` rising and `#C4262E` falling; `color` and `downColor` replace them. In the candle style only colour shows the direction, so readers who cannot tell the two apart need `style: 'ohlc'` or colours that differ in lightness.

The body is 70% of the row spacing, from 1 to 40 CSS pixels wide. The spacing is the median step of x over the first 257 rows. When rows stand closer than 4 pixels, each 4 pixel cell draws one merged candle: the first open, the highest high, the lowest low and the last close.

Candlesticks share a chart with lines, on category, value and time axes. A bar, area or scatter series in the same chart is error 22 `CandlestickMix`. Two candlestick series are allowed, but they are drawn over each other.

Hover reports `open`, `high`, `low`, `y` (the close) and `rows`; the default box shows them as `O H L C`.

### Heatmap

A `heatmap` series draws a grid of coloured cells. `y` holds the grid row by row and `columns` says how many cells make a row, so `y.length` is a multiple of `columns`. A heatmap is the only series of its chart (error 23 `HeatmapMix`).

- Columns are named by `xAxis.categories` (one name each), or placed by `x: { start, step }`, which works on value and time axes. Without either they are numbered from 0.
- Rows are named by `rows` as strings, top row first, or placed by `rows: { start, step }`, bottom row first. At most 512 names on each axis.
- `colorScale.type` is `'sequential'` (default, `#EFF3FF` to `#08519C`) or `'diverging'` (`#2166AC` through `#F7F7F7` at `center` to `#B2182B`). `min` and `max` default to the data's; a value outside them takes the end colour.
- A value that is not finite leaves its cell empty.
- A grid with cells smaller than one CSS pixel, or with more cells than can be drawn, is merged: each block takes the mean of its finite values, and hover reports the block's `min`, `max` and `count`.
- The colour key replaces the legend and is shown unless `legend: false`.
- **Cells show values by colour only.** The numbers appear in the tooltip and in the key's labels, so give readers who cannot tell the colours apart a tooltip.
- There is no zoom or pan: `viewport` changes nothing, and the wheel and a drag scroll the page.
- On a desktop PC in Chromium, a chart of 700 x 700 cells redraws in about 50 to 130 ms, and one of 1000 x 1000 cells, merged, in about 35 to 70 ms. A browser without `OffscreenCanvas` fills each cell separately and takes around a second at those sizes.

### Pie

A `pie` series draws one slice for each value of `y`, clockwise from 12 o'clock in input order. `innerRadius` above 0 (up to 0.9) makes a donut. A pie is the only series of its chart (error 24 `PieMix`).

- `names` gives one unique name per value, at most 512 names of at most 256 bytes each. `x`, `xAxis.categories` and `xAxis.type` do not apply and are rejected; `yAxis`, `color` and `colorAxisUnits` are ignored.
- A value that is not finite or not above 0 has no slice. When two or more values are each under 2% of the total, they are drawn as one slice `Other` at the end; a value named `Other` joins them.
- Colours follow the series palette in slice order; `Other` is grey.
- Each slice has a label `name (23%)` outside it with a leader line. A label that would overlap a larger slice's label is left out, and a chart too small for labels has none. The legend and the tooltip still name every slice.
- The legend has one entry per slice and is shown also for one slice unless `legend: false`. A click hides or shows a slice, and `hiddenSeries` holds **slice names**. Shares are of the visible total.
- A hover hit is a slice: `series` and `x` are its number, `y` its value, `share` its part of the visible total (0 to 1) and `index` the position of its value in `y`. For `Other`, `y` is the sum and `index` the first value in it.
- There is no zoom or pan.

### Bars

Bars sit on the numeric x scale. The slot is the closest gap between distinct x of the bars (1 on a category axis, and for a single bar). The bars of one slot, one for each bar series, stand side by side with no gap between them: the slot is 80% filled, the padding lying inside the slot, and each bar is the slot width times 0.8 divided by the number of bar series. A bar series keeps its place in the group even when it is hidden (the core does this; see `hiddenSeries`). The drawn x range is half a slot past the first and last bar, so bars never touch the plot edge. A repeated x keeps its first bar. A value axis labels its x with the same ticks a line chart uses.

- The points of all series together may not exceed `maxPoints`, 10,000,000 unless set. Above it the chart reports error 10 and keeps its last picture. Raising `maxPoints` (at most 20,000,000, about 480 MB of memory) allows more. Earlier versions accepted larger single series without this setting.
- A series whose x is exactly `x[0] + i * step` for one positive step (checked bit for bit, so an index `0, 1, 2, …` or a timestamp every minute qualifies) is sent to the engine as `x[0]`, the step and `y`: its x array is neither copied nor kept. That saves 8 bytes a point and part of the first frame. Nothing is set for it, and any other x takes the ordinary path. A bar series always keeps its x.
- `width` and `height` win over the container size; a missing one comes from the container. A zero size draws nothing and is not an error.
- An `update` that fails these checks is rejected as a whole; the previous options stay.
- With no `onError`, errors go to `console.warn`.
- The chart fills the container's content box (padding excluded). Give the container its own size and keep only the chart in it: an empty auto-height box draws nothing. Following later size changes needs `ResizeObserver`.
- `update` replaces data and shallow-merges options ([ADR 0008](adr/0008-update-semantics.md)). Because the merge is shallow, changing a chart with bars into a lines-only chart also needs `xAxis: undefined` (the old `categories` would remain), and a lines-only chart into one with bars on a category axis needs a new `xAxis`.
- If the engine fails to load, `ready` rejects and `onError` reports 1001. A later successful `initOviyan` draws the charts that were waiting.
- After `destroy`, `onError` is not called.
- `ready` is already resolved for handles created in `'async'` and `'sync'` modes.
- `destroy` may be called more than once.

## Y axes

A chart has one y axis on the left unless `yAxis` lists others. Up to 4 are allowed, and each series picks one with `yAxis` (0, the first, when omitted).

```ts
createChart(box, {
  yAxis: [{ unit: "V" }, { unit: "A" }, { unit: "°C", side: "left", min: 0 }],
  colorAxisUnits: true,
  series: [
    { type: "line", y: volts },
    { type: "line", y: amps, yAxis: 1 },
    { type: "line", y: degrees, yAxis: 2 },
  ],
});
```

- `side` defaults to left, right, left, right by position. Any mix is allowed. On each side the first axis listed touches the plot and later ones stand further out.
- `unit` is written upright above its axis. Axes and their numbers are grey; with `colorAxisUnits`, a unit takes the colour of the first visible series on its axis.
- With one axis, the ticks are round values inside the data range plus 5%. When that axis holds a bar, the range is the data's own, exactly (no 5% added), and always has 0 inside it, so bars grow from the baseline.
- With two or more, all axes share the same five grid rows: each starts on the bottom line and ends on the top line, on steps of 1, 2, 2.5 or 5 times a power of ten. Rounding can leave part of an axis empty; `min` and `max` narrow it. An axis that holds a bar has 0 added to its range first, so a bar always has its baseline; an axis with lines only is unchanged.
- `min` and `max` fix an end. With both given on one of several axes, the range is cut into equal parts, so the labels may not be round. Data outside the range is clipped.
- An axis with no visible data shows 0 to 1, unless `min` or `max` says otherwise.
- `labelWidth` is the least width, in CSS pixels, of the column that holds the axis numbers and unit (0 to 1000; the column is never narrower than its widest label). Each chart fits its column to its own numbers, so charts stacked above one another, such as [linked charts](#linked-charts), start their plots at different places. Give them the same `labelWidth`, a little wider than the widest label any of them shows, and the plots line up. A width wider than the chart leaves no plot.
- Bars take `yAxis` and `colorAxisUnits` like lines; a bar series names its axis with `yAxis`, so bars and lines can sit on different axes.

## Time axis

`xAxis: { type: 'time' }` makes x a time axis. x values are epoch milliseconds, and bars on a time axis need a finite `x` in non-decreasing order, shared by the bar series. Ticks sit on calendar boundaries of the local time; local time is UTC unless `tz` or `offset` is given.

- `offset(utcMs)` returns the milliseconds to add to a UTC instant to get local time, for example `19_800_000` for India. It is called for the instants the axis needs, up to 512 times per axis per layout; after that the last answer is reused. The answer is clamped to plus or minus 26 hours, and NaN, a throw or a non-number counts as 0.
- `tz` is an IANA zone name (`'Asia/Kolkata'`, `'America/New_York'`) or `'local'`, the viewer's own zone. The offset comes from the browser's `Intl`, exact to the second, so daylight saving and half-hour zones are right; dates before 1970 are not promised, because zone history differs between browsers. Labels stay English. Changing `tz` through `update` redraws without copying the data again.
- A local time inside a daylight saving gap draws at the first valid instant. A repeated local time draws at its first occurrence. Weeks start on Monday.
- The step is the one closest to the span divided by the tick count (6 unless the core is told otherwise): seconds 1, 5, 15, 30; minutes 1, 5, 15, 30; hours 1, 3, 6, 12; days 1, 2; one week; months 1, 3; years 1, 2, 5, 10, 20, 50, 100 and on in 1-2-5 steps. Years align to multiples of the step, three-month steps start in January, April, July and October, and two-day steps align to an even local day number.
- Each tick has a tier, the largest boundary its local time sits on: `year` (January 1 at midnight), `month` (the 1st at midnight), `day` (midnight), `hour`, `minute` or `second`.

| Tier             | English label | Example    |
| ---------------- | ------------- | ---------- |
| `year`           | year          | `2026`     |
| `month`          | month name    | `Mar`      |
| `day`            | weekday, day  | `Mon 3`    |
| `hour`, `minute` | 24 hour time  | `10:00`    |
| `second`         | with seconds  | `10:00:15` |

- `formatTick(utcMs, tier)` may replace a label. A throw, a value that is not a string, an empty string or one over 64 bytes of UTF-8 keeps the English label for that tick. A throw from `offset` or `formatTick` is reported once per draw with code 1000.
- `offset`, `formatTick` and `tz` need `type: 'time'`; the callbacks must be functions and `tz` a string. An unknown zone name, or `tz` together with `offset`, is an `InvalidOption` error (1002); nothing falls back to UTC silently. `offset` stays for hosts without `Intl`.
- Neighbouring labels that would overlap are dropped, as on any x axis.

## Viewport

The viewport is the visible part of the x axis, `{ min, max }`, in the units of x: epoch milliseconds on a time axis, the value on a value axis. The chart owns it. By default it shows all of its data.

```ts
const chart = createChart(box, { series, xAxis: { minRange: 10 }, onViewportChange: (e) => console.log(e.min, e.max) });
chart.setViewport({ min: 100, max: 200 });
chart.getViewport(); // { min: 100, max: 200, seq: 0 }
chart.clearViewport(); // the whole data again
```

- **Request and window.** What you pass is the request. It is kept as given. The chart draws the window it derives from the request, its data and its limits, and `getViewport` and every event report that window. The chart never changes the request. Reversed input is swapped.
- **Limits.** The window is never wider than `xAxis.maxRange` or than the data, and never narrower than the largest of: about 5 points (5 times the mean point spacing of the data), `xAxis.minRange`, and 1 second on a time axis. If the limits conflict the minimum wins; if the data is narrower than the minimum the whole data is shown. A window that would leave the data is moved back inside it, not shrunk. `maxRange` limits requests, not the unzoomed view.
- **Y.** The y axis always fits the visible window. An explicit `yAxis.min` and `max` win. A window with no data, or only gaps, uses the 0 to 1 rule. The fit ignores the sample the line is drawn from at the left edge, so a line can be clipped there.
- **Calls.** `setViewport` and `clearViewport` take effect on the next frame, and `getViewport` answers at once. A request equal to the current one does nothing. Before the engine is ready the calls are kept and applied at the first draw. After `destroy` they do nothing, `subscribe` returns a function that does nothing, and `getViewport` returns the last value. Before the first draw of a chart with no request, `getViewport` returns `{ min: 0, max: 1, seq: 0 }`.
- **Events.** `onViewportChange` and each `subscribe` listener get `{ min, max, seq, final }` after the chart has drawn a window that differs from the last one reported. At most one event per chart per frame, however many calls the frame held. The first draw reports nothing. `final` is `true` for a host call, a reset and a key press, and `false` while a user gesture is still going (wheel, drag, pinch, slider); the gesture then ends with one more event, `final: true`, with the same `min`, `max` and `seq` as the last one. Use `final` to wait for a settled window before fetching data. A request that gives the same window, a resize and a data update that leaves the window alone report nothing and leave `seq`. A listener that throws is logged and does not stop the others.
- **Props.** `viewport` is a setpoint: the chart derives its window from it and does not write back. Feeding an event back into `viewport` is not supported. A `viewport` or `defaultViewport` object with equal numbers does not re-apply; call `setViewport` to set the same value again after the window moved. Removing the `viewport` prop keeps the request; `clearViewport()` unsets it. `defaultViewport` is where a reset goes: the chart starts there when no valid `viewport` is given, and a host resets with `setViewport(defaultViewport)` or `clearViewport()`.
- **Data and axis changes.** `update({ series })` keeps the request and fits the window to the new data. Changing `xAxis.type` clears the request, because its units changed; other `xAxis` changes keep it. `update({ yAxis })` does not move the window. A `viewport` change copies no data.
- **Bars.** A chart with bars zooms and pans like a line chart: the request, the limits, events, groups and the input all apply. The whole extent reaches half a slot past the first and last bar (`{ min: x_first - slot / 2, max: x_last + slot / 2 }` on a value or time axis, `{ min: -0.5, max: n - 0.5 }` on a category axis, lines included); on a value or time axis the lines' own x range is united with it. This is what is drawn with no request. A window draws only the bars that reach into it, and a bar cut by the window edge stops at the plot. The bar slot comes from all the data, so bar width in x units stays the same at every zoom and grows on screen as the window narrows. Y fits the visible data; an axis that holds a bar always includes 0 (see Y axes). The narrowest window is five times the extent divided by the point count of the longest series, of any type: on a pure bar chart that is about five bar spacings, so a bar chart of five bars or fewer cannot be zoomed in; on a mixed chart a longer line lowers the floor and a shorter one raises it.
- **Time cost.** With `tz`, each frame asks the browser for the offsets it needs, and the cache of them keeps the newest three quarters when it fills. The desktop run in `docs/BASELINE.md` shows a panning frame with a zone costing at most 0.1 ms more than one without at 1M points; measure with your zone on a phone before relying on it.

An invalid request reports `InvalidOption` (1002) through `onError` and changes nothing else. The message names the cause:

| Cause                                                                                      | Where it is checked                          | Result                             |
| ------------------------------------------------------------------------------------------ | -------------------------------------------- | ---------------------------------- |
| `viewport` or `defaultViewport` is NaN, infinite or beyond plus or minus 1e17              | `setViewport`, a prop, `update`, first mount | 1002; the previous request stays   |
| `minRange` or `maxRange` is not a finite number above 0, or `minRange` is above `maxRange` | the options check                            | 1002; the whole update is rejected |
| `group` is not a string of 1 to 256 characters                                             | the options check                            | 1002; the whole update is rejected |
| `interactive` or `slider` is not a boolean, or `drag` is not `"pan"` or `"zoom"`           | the options check                            | 1002; the whole update is rejected |
| a time chart joins a group of non-time charts, or the reverse                              | when the chart joins                         | 1002; the chart draws alone        |

On first mount an invalid `viewport` reports once and the chart starts from `defaultViewport`, or from the whole data.

### Linked charts

Charts with the same `group` id share one x window. A set, clear or reset on any member moves all of them, and they redraw in the same animation frame.

```ts
const a = createChart(boxA, { series: cpu, group: "dashboard" });
const b = createChart(boxB, { series: memory, group: "dashboard" });
a.setViewport({ min: 100, max: 200 }); // b shows the same x window
```

- **One request.** The group holds one request, and the last one set wins. Each chart derives its own window from it with its own data and limits, and fits its own y. Linked charts can therefore draw slightly different windows. A chart never writes its window back.
- **Joining and leaving.** A chart joins when it is created with `group`, or when the option is set later, and leaves when it is destroyed or the option is removed. A chart that joins a group that has a window shows that window; the first member of a group sets it from its own window. A chart that leaves keeps the window it had.
- **Units.** Only a time chart against a non-time group, or the reverse, is refused: the chart reports `InvalidOption` (1002) through `onError` and draws alone with its own `viewport`, else its `defaultViewport`. Other differences, such as the zone or a value axis against a category axis, are the host's to keep consistent. Changing `xAxis.type` on a member checks the join again.
- **Clear.** `clearViewport()` on one member clears the whole group.
- **Events.** Each member whose window changed emits its own event with its own `seq`. `seq` never resets, not when a chart joins or leaves.
- **Cost.** Each member keeps its own copy of its series, so six charts of 1.4M points each (8.4M points) held 199.3 MB of wasm memory at the peak on the desktop run, about 25 bytes per point including the min/max pyramid (see ADR 0017). At that rate 10M points is about 250 MB, so keep a page of linked charts at or below 10M points in total.

## Input

The React and Angular components take `interactive` (and `drag`, `slider`) and load the input code, a separate entry of about 2.9 kB gzipped, only when it is set. With `createChart` call it yourself: `attachInteraction(chart, { drag, slider })` from `@oviyan/chart/interact` returns the function that turns it off. A chart with nothing drawn yet ignores input.

| Input                     | Does                                                                                            |
| ------------------------- | ----------------------------------------------------------------------------------------------- |
| Wheel                     | Zooms around the pointer. The page does not scroll over the plot.                               |
| Drag (mouse)              | Pans; with `drag: "zoom"` draws a box and zooms to it on release. Shift or alt gives the other. |
| Drag (touch)              | Always pans. A box under 8 px wide does nothing; Escape cancels it.                             |
| Pinch (two fingers)       | Zooms around the midpoint and follows it as it moves. A third finger is ignored.                |
| Arrow keys                | Pan a tenth of the window. The chart takes focus when clicked or tabbed to.                     |
| `+`, `=`, `-`, `_`        | Zoom by 1.25 around the centre.                                                                 |
| `Home`, `0`, double click | Reset: to `defaultViewport`, else the whole data.                                               |

- **Final events.** Wheel, drag, pinch and slider send events with `final: false`, then one `final: true` when the gesture ends (the wheel after 150 ms with no turn; a pointer when it lifts or is cancelled). Keys, the reset button and a box zoom send `final: true` at once. Linked charts follow with the same finality.
- **Touch.** The plot sets `touch-action: pan-y`: a horizontal drag pans the chart and a vertical one still scrolls the page.
- **Added elements.** The container gets a "Reset zoom" button, shown only while the window is not the one a reset gives; a visually hidden `role="status"` region that says `Showing <min> to <max>` when a gesture ends (a time axis as UTC `YYYY-MM-DD HH:MM`, numbers with 6 significant digits); and with `slider`, two range inputs named "Window start" and "Window end" over the data's x extent, laid over the bottom edge of the chart's box. The box gets 30 px of bottom padding while the slider is on, so the strip stays clear of the legend and the x labels (the chart fills the content box); the padding is removed on detach. The "Reset zoom" button sits at the top, from the middle of the box, clear of the unit labels at the corners.
- **Gutter.** A drag that starts on the y labels or below the plot pans like one on the plot; the labels do not stay fixed during a gesture.

## Tooltip

Set `tooltip` to show a crosshair, a marker on each point found and a text box when the pointer is over the plot. It is a pointer feature and off by default. A chart without `tooltip` loads nothing extra: the code is the lazy `@oviyan/chart/hover` entry, fetched only when `tooltip` is set (React and Angular do it for you; with `createChart` call `attachHover(chart, () => ({ tooltip, onHover }))` from `@oviyan/chart/hover`, which returns the function that turns it off). The engine finds the points (wasm API 9) and draws the crosshair and markers as a second display list on a second canvas above the chart, replayed by the same player.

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
  rows?: number; // rows merged into the candle, 1 when it is one row
  row?: string | number; // row, column, count, min and max: heatmap hits only
  column?: string | number;
  count?: number; // values in the block, 1 for one cell
  share?: number; // pie hits only: 0 to 1
  min?: number;
  max?: number;
  px: number;
  py: number;
}
interface HoverEvent {
  mode: "grouped" | "solo";
  x: number;
  px: number;
  py: number;
  hits: HoverHit[];
  nearest: number;
}
```

- `tooltip`: `false` or absent for none, or an object. A value that is neither, a `mode` other than the two, or a `formatX`, `formatY` or `render` that is not a function is reported as `InvalidOption` (1002) through `onError`.
- A candlestick hit also has `open`, `high`, `low` and `rows`.
- A heatmap hit also has `row`, `column`, `count`, `min` and `max`; `y` is the cell's value, or the mean of a merged block.
- `mode`: `"grouped"` lists every series with a point within 24 CSS px of the anchor column (the x of the point or bar slot nearest the pointer); `"solo"` lists only the nearest point, within 40 CSS px. In both, `nearest` is the index into `hits` of the closest one, or -1.
- `HoverEvent`: `x` is the anchor x in data units; `px`, `py` are the pointer in CSS pixels of the plot canvas. Each hit has the series index and name, its colour as drawn, `kind`, the sample `index`, the sample `x` and `y`, and `px`, `py`, its position in CSS pixels.
- `formatX(x, ctx)` and `formatY(y, series)` replace the text of the default box. `render(event, box)` replaces the content of the box completely: you fill `box` yourself. A callback that throws is caught and written to `console.warn`; the chart keeps drawing.
- `render` is trusted code: whatever it puts in the box is yours, so never put untrusted text in as HTML.
- `onHover(event | null)`: called with the event when a tooltip is shown and with `null` when it hides (also when the chart is destroyed). React takes it as the `onHover` prop and Angular as the `hover` output.
- **Frame rate.** A pointer move can call `onHover` as often as once per frame (60 times a second or more). Setting React state or running Angular change detection from it re-renders at that rate: keep the work small, or copy what you need into a ref or a throttled update.

### The default box

- One `div` with the class `oviyan-tooltip`, a child of the chart's container, `position: absolute`, `pointer-events: none` and `aria-hidden="true"`. It has a bold x line and a row for each hit: a colour swatch, the series name and the y value. Text is set with `textContent` only, never as HTML.
- Style it with CSS variables on the container or any ancestor: `--oviyan-tooltip-font` (default `inherit`), `--oviyan-tooltip-color` (`#1a202c`), `--oviyan-tooltip-bg` (`rgba(255, 255, 255, 0.96)`) and `--oviyan-tooltip-border` (`#cbd5e0`).
- The box sits 12 px right of and below the pointer, and flips to the left or above when it would leave the container. The container is made `position: relative` when it is static, and put back when the tooltip is removed.
- Default x text: a time axis shows `YYYY-MM-DD HH:mm:ss` in the axis `tz` (`"local"` is the browser's zone; with no `tz` it is UTC), the same text in every locale; a category axis shows the category (the index when it has none); a value axis shows the number with up to 10 significant digits. Default y text is the number with up to 10 significant digits, then the axis unit when there is one.

### Pointers

- **Mouse and pen.** The tooltip follows the pointer, at most once per frame, and hides when the pointer leaves the plot. It is hidden while a pan or box zoom of `interactive` is under way. After a zoom or a data change the tooltip is looked up again under the resting pointer.
- **Touch.** A tap pins the tooltip at that point; it stays until a tap elsewhere, Escape, or any change of the viewport or data. A touch that stays put for 350 ms (a long press) starts following: the tooltip moves with the finger, the page does not scroll, and lifting the finger, a cancel or a second finger ends it. A touch that moves 8 px before the 350 ms is a pan or a page scroll as usual.
- With `interactive` and a tooltip, a pan starts only after 8 px of movement, so a tap and a long press are not pans.
- While a tooltip is set the plot's context menu is blocked (a long press must not open it), so right-click "Save image" is not available on that chart, and text selection on the plot is off.
- The plot gets `touch-action: pan-y` when it has no other value, so a vertical swipe still scrolls the page. The hover entry keeps one non-passive `touchmove` listener, which can add a little latency to a page scroll that starts on the chart in Chrome on Android.
- **Escape** dismisses the tooltip.

### Accessibility

Hover is a pointer feature. The box and the overlay canvas are `aria-hidden`, so a screen reader does not read them, and a keyboard user gets no tooltip: Escape only dismisses one. If the values matter to those users, show them another way, for instance from `onHover` into your own text, or from the data you already hold.

### Engine calls behind hover

- Wasm API 9 added the hover calls: the engine answers `hit_test`, and `hover_ptr`, `hover_len`, `hits` and `nearest` read the result; `set_hidden` hides series by a bit mask and `legend_box` also returns one cell per legend item. Any change to data or layout drops the stored result.
- `getLegendItems()` now returns one item for a chart of a lone bar series (it was empty before).
- New package export: `@oviyan/chart/hover`.

## Legend

A chart with two or more series shows a legend below the plot. Each item is a short mark in the series colour and its name; the mark of a line series is 12 x 3, that of a bar series a filled 12 x 8 mark on the same row.

```ts
createChart(box, { series, legend: { position: "right", width: 180 } });
```

- `legend: false` never shows one; `true` or an object also shows it for a single series, bar charts included.
- **Changed behaviour:** a chart with two or more series used to have no legend and a taller plot. `legend: false` gives that picture again.
- `position` is `bottom` (default), `left` or `right`. A side legend is one column. A bottom legend is a `grid` (default: equal columns, filled row by row, scrolling up and down) or a single `line` (scrolling sideways).
- The legend sits inside the chart's size and takes only what it needs: two short names at the bottom make one row.
- Limits, in CSS pixels:

| Legend      | Default                      | Your value      | Never more than          |
| ----------- | ---------------------------- | --------------- | ------------------------ |
| Bottom grid | 106 high (3 rows and arrows) | `height`, ≤ 160 | half the chart's height  |
| Bottom line | one row                      | none            | half the chart's height  |
| Left, right | 140 wide, the chart's height | `width`, 60-220 | 40% of the chart's width |

- A row is 1.8 times the font size (22 at 12). A value above its maximum is lowered to it, one below a single row with its arrows (or 60 wide) is raised. When not even one row fits in the chart's share, no legend is drawn and the plot keeps the space.
- When the items do not all fit, the legend scrolls and an arrow button stands at each end; the arrow with nothing more in its direction is disabled (it keeps the keyboard focus). Between the arrows only whole rows show, so such a legend can be a little lower than its height. There is no scrollbar. A swipe or wheel that reaches the end of a scrolling legend does not move the page; only a mouse wheel at the end of a `line` legend scrolls the page, up or down. Swiping, the mouse wheel and the keyboard scroll too. The position stays over data updates and returns to the start when the number of series, the position or the layout changes.
- With two or more y axes, an axis unit follows the name: `L1 current (A)`. An item is at most 200 wide (a side legend: its column); a longer name is cut with `…`, never inside a character, and the unit is never cut: a long one widens its bottom item, or the whole side legend within its limits. A unit wider than that, or than the chart, runs off the edge.
- A series without a name shows `Series N`, counted from 1.
- `getLegendItems()` returns one item per series of the last drawn chart, with its `kind`, also with `legend: false`, so a host can build its own. It is empty before the first drawing and after `destroy`.
- With a legend the container holds one `div` with the chart's canvas and the legend (`role="group"`, `aria-label="legend"`); without one it holds the canvas alone. With toggling on, the legend also holds one plain `<button>` per item over the legend canvas (see Legend toggling).
- Clicking an item hides or shows its series; see Legend toggling.

### Legend toggling

A viewer can hide a series, show it again, or see one series alone; a host can set the same view from code. Toggling is on for a chart with a legend and two or more series; `legend: { toggle: false }` turns it off. A chart with one series, other than a pie (whose legend and `hiddenSeries` go by slice name, see [Pie](#pie)), ignores `hiddenSeries` and shows no toggle.

```ts
const chart = createChart(box, {
  series: [{ type: "line", id: "in", y }, { type: "line", id: "out", y: y2 }],
  defaultHiddenSeries: ["out"],
  onHiddenSeriesChange: (keys) => save(keys),
});
```

- **Keys.** A series is named by `Series.id`, or `"#"` and its 0-based index when it has none (`"#1"`). An id is 1 to 256 UTF-16 code units, may not start with `#`, and may not repeat; otherwise the options are rejected with error 1002. Keys that match no series are ignored; a toggle keeps them in the set it reports, a solo drops them. `getLegendItems()` gives each item's `id`.
- **State.** `hiddenSeries` makes the chart controlled: it shows what the host says and changes only when the host passes a new array. `defaultHiddenSeries` is the start of an uncontrolled chart (the first accepted options only); the chart then keeps the set itself. `hiddenSeries` wins when both are given. When `hiddenSeries` goes back to `undefined`, the chart keeps the last set the host gave.
- **Event.** `onHiddenSeriesChange(keys)` fires once for each real change made by a viewer's gesture, with the new full set. It never fires on mount or for a host change, and not when a gesture changes nothing. A controlled chart does not change by itself: a host that ignores the event vetoes the click, and one that passes the set back applies it. A listener that throws is caught and written to `console.warn`.
- **Gestures.** A click, tap, Enter or Space on an entry toggles its series. Shift, Alt or Meta plus click (Ctrl too, except on a Mac) or Shift plus Enter or Space shows only that series; the same on the only shown series shows all. A viewer cannot hide the last shown series (its button has `aria-disabled="true"`); a host can hide all of them.
- **Look.** A hidden entry keeps its place and is drawn at 40% of its colour's alpha. The plot, the y axis fit, bar slots, the tooltip and hover skip a hidden series. The x axis keeps the window it had, so it does not rescale when the series that spans it is hidden.
- **Buttons.** Each entry is a plain `<button type="button">` over its cell, one Tab stop each (up to 32). `aria-pressed` is `"true"` while the series is shown and `"false"` while it is hidden; `aria-label` is the entry's full text, with its unit; the legend canvas is `aria-hidden` while buttons exist. Rows are about 22 px high.
- **A failed show.** If showing a series makes the build fail (for example, too many bars together), the chart reports the error through `onError`, keeps the last good picture, and fires no event; a second click on the same entry tries again. `onError` fires once for each failing set.
- **Cost.** A toggle redraws the chart once and does not copy the data again. The core takes the hidden set as one 32-bit mask (wasm API 9).

### Narrow charts

Every axis needs its own column, about as wide as its longest label, and a side legend takes its width too. When two or more axes or a side legend leave a plot narrower than 120 CSS pixels, the chart is still drawn and one warning is written to the console; when no room is left at all, it stays blank. Nothing is hidden and the library does not rotate the screen or change the page layout. Show the chart wider, for example in landscape, or give it a larger width inside a scroll box:

```html
<div style="overflow-x: auto">
  <div id="chart" style="width: 640px; height: 300px"></div>
</div>
```

The axes and the legend are part of the chart, so they scroll with it.

## SVG export

```ts
import { toSvg } from "@oviyan/chart/svg";

await chart.ready;
const svg = toSvg(chart, { idPrefix: "sales" }); // string, or null before the first draw
```

The chart and its legend as drawn now, with the zoom window and hidden series. The tooltip is not included, and a scrolled legend shows its first page. Give each chart its own `idPrefix` (letters, digits, `-`, `_`; default `oviyan`) when several SVGs go inline in one page. The output follows [`docs/svg-export.md`](svg-export.md): fonts are not embedded. The React ref and the Angular component have `toSvg(options?)` too; it returns a `Promise`, because the export code loads on first use.

## Loading the engine

The engine is a `.wasm` file that loads once and is shared by every chart. There are three ways to supply it:

| Way          | When to use it                                                     | What to do                                              |
| ------------ | ------------------------------------------------------------------ | ------------------------------------------------------- |
| Default      | The bundler or server ships the file next to the package's script. | Nothing: the first chart loads it.                      |
| Your own URL | The file lives somewhere else.                                     | `await initOviyan({ wasmUrl })` before the first chart. |
| Inline       | The file cannot be shipped as a file.                              | Call `initInline()` before the first chart.             |

The package holds two builds of the engine: `oviyan_ffi_bg.wasm` and `oviyan_ffi_bg.simd.wasm`, which uses WebAssembly SIMD and builds the index of a large series in about half the time. The default way asks the browser whether it can run SIMD, loads the SIMD file when it can and the other one when it cannot, and also falls back to the other one if the SIMD file fails to load. Your own URL and the inline entry use exactly the file you name or the scalar build, so a host that serves the files itself should serve both (the Angular setup command does).

```ts
import { initInline } from "@oviyan/chart/inline";

await initInline();
```

- Call `initInline` before the first chart. A chart created earlier starts the default load, and `initInline` then waits for that load. If it fails, call `initInline` again; the waiting charts draw.
- The inline entry is about 117 KB gzipped (`dist/inline.js`), against 91 KB for the `.wasm` file, and only pages that import it pay for it.
- Under a content security policy it needs `connect-src data:` as well as the rule below.

### Content security policy

A page with a content security policy must allow WebAssembly: `script-src 'self' 'wasm-unsafe-eval'`. Without it the engine does not load and the chart reports error 1001. No `style-src` exception is needed.

### Faster first load

- **Start the download early.** Call `initOviyan()` when the app starts if the first chart appears later. It returns the same promise the charts use, so nothing loads twice.
- **Declare evenly spaced x.** For line, area and scatter data taken at a fixed interval, pass `x: { start, step }` instead of an array: no x array is copied or checked. The larger the series, the more it saves. See [Evenly spaced x](#evenly-spaced-x).
- **Compress the `.wasm` file.** Serve it as `application/wasm` with Brotli: about 74 KB, against 91 KB with gzip.
- **Cache it for a long time** when your bundler puts a content hash in the file name: `Cache-Control: public, max-age=31536000, immutable`. Do not do this for a file whose name stays the same between versions.

## Without a build tool

The built package is plain ES modules. Copy the whole `packages/chart/dist` folder (it holds the `.wasm` file) into your site as `/dist/` and serve it with any static file server, which should send `application/wasm` for `.wasm`. For another folder name, change the import path to match.

```html
<div id="chart" style="width: 600px; height: 300px"></div>
<script type="module">
  import { createChart } from "/dist/index.js";
  createChart(document.getElementById("chart"), { series: [{ type: "line", y: [3, 7, 5] }] });
</script>
```

## React

`@oviyan/react` (React 18 or 19). Client only: on a server it renders an empty element with the chart's size.

```tsx
import { Chart, type Series } from "@oviyan/react";

const series: Series[] = [{ type: "line", y: [3, 7, 5, 9, 1] }]; // keep it stable

export function Sales() {
  return <Chart series={series} width={600} height={300} onError={(code, message) => console.error(code, message)} />;
}
```

Props: `series`, `xAxis`, `yAxis`, `colorAxisUnits`, `legend`, `hiddenSeries`, `defaultHiddenSeries`, `onHiddenSeriesChange`, `width`, `height`, `fontFamily`, `maxPoints`, `viewport`, `defaultViewport`, `group`, `interactive`, `drag`, `slider`, `tooltip`, `onHover`, `onViewportChange`, `onError`, and any attribute of a `div` (`className`, `style`, `id`, `aria-label`, `data-*`). Without `onError`, errors go to `console.warn`.

A ref gives the viewport calls (`getViewport`, `setViewport`, `clearViewport`, `subscribe`), and `useViewport(ref)` returns the window as `{ min, max, seq }`, or `undefined` until the first event, re-rendering on each event:

```tsx
const chart = useRef<ChartViewportHandle>(null);
const view = useViewport(chart);
// <Chart ref={chart} series={series} /> ... chart.current?.setViewport({ min: 100, max: 200 });
```

## Angular

`@oviyan/angular` (Angular 21 or 22), a standalone component. On a server it renders an empty element with the chart's size.

```ts
import { Component } from "@angular/core";
import { OviyanChartComponent, type Series } from "@oviyan/angular";

@Component({
  selector: "app-sales",
  imports: [OviyanChartComponent],
  template: `<oviyan-chart [series]="series" [width]="600" [height]="300" (chartError)="report($event.message)" />`,
})
export class SalesComponent {
  readonly series: Series[] = [{ type: "line", y: [3, 7, 5, 9, 1] }]; // keep it stable
  report(message: string) {
    console.error(message);
  }
}
```

Inputs: `series` (required), `xAxis`, `yAxis`, `colorAxisUnits`, `legend`, `hiddenSeries`, `defaultHiddenSeries`, `width`, `height`, `fontFamily`, `maxPoints`, `viewport`, `defaultViewport`, `group`, `tooltip`, `interactive`, `drag`, `slider`. Outputs: `chartError` with `{ code, message }`, `hiddenSeriesChange` with the new `string[]`, `viewportChange` with a `ViewportEvent`, and `hover` with a `HoverEvent` or `null`. Errors are also written to `console.warn`.

The component instance has `getViewport()`, `setViewport()`, `clearViewport()` and `subscribe()`, and `viewport$`, an RxJS `Observable<ViewportEvent>` of the same events (hot, with no replay). `rxjs` 7 is a peer dependency. The chart is created after the first render, so a call made before then is kept and applied when it exists.

### Setting up the engine file

The Angular CLI does not copy the engine's `.wasm` file by itself. After installing `@oviyan/chart` and `@oviyan/angular`, run this once in the folder that holds `angular.json`:

```sh
ng generate @oviyan/angular:ng-add
```

- It adds the file to the application's assets, which `ng serve` uses too. A build configuration with its own `assets` list gets it as well.
- With several applications, add `--project <name>`. `--dry-run` shows what would change without writing.
- Running it again changes nothing, and an existing entry for the same folder is left as it is. Comments in `angular.json` are kept.
- It relies on the schematics that the Angular CLI installs. With pnpm's default layout that works; it is untested with pnpm's `hoist=false`.
- If `node_modules` is in a parent folder of `angular.json`, as in some monorepos, neither the command nor a hand-written entry works: the Angular CLI refuses an asset outside the workspace. Load the engine from inside the script instead, by calling `initInline()` from `@oviyan/chart/inline` in `main.ts` before `bootstrapApplication` ([loading the engine](#loading-the-engine)).
- `ng add @oviyan/angular` runs the same command.

To set it up by hand instead, add this to the build target's `options` in `angular.json`:

```json
"assets": [
  { "glob": "oviyan_ffi_bg*.wasm", "input": "node_modules/@oviyan/chart/dist/wasm", "output": "wasm" }
]
```

Without the entry the build still succeeds, but the chart stays blank and reports error 1001. A complete app is in `examples/angular`; its build runs the command. The examples install from tarballs that only the check script makes, so `npm install` inside an example folder fails; build one with `node scripts/pack-and-smoke.mjs --keep angular` after `pnpm pack:all` has run once, and the script prints the folder it kept.

## Rules for both components

- `width` and `height` size the element. Without them the chart fills whatever CSS gives it. The creation mode is always `'deferred'`.
- **Default height:** if neither `height` nor CSS gives the element a height, the chart is drawn 300px tall and one warning is written to the console. A hidden element (no width) draws nothing and stays quiet. Plain `createChart` has no default: there a box without a height draws nothing.
- Changes are detected by reference. A new `series`, `xAxis` or `yAxis` object copies the data into the engine again, so keep them in state, a signal or a constant. `legend` is compared by its values, `hiddenSeries` and `defaultHiddenSeries` as sets of keys in any order (an inline array is no change). Changing an array in place is not seen.
- `viewport` and `defaultViewport` are compared by value: a new object with equal numbers does not re-apply. `onViewportChange` and `onHiddenSeriesChange` are attached once and never cause an update. `tooltip` may be an inline object: only turning it on or off, or changing its `mode`, re-attaches the hover; the formatters and `render` are read from the latest object. `onHover` never causes an update.
- `getLegendItems()` is on the React ref and the Angular component. It is empty before the first draw, and there is no ready event yet.
- `await toSvg()` on the same two gives the [SVG export](#svg-export), or `null` before the first draw.

## Errors

`onError` receives a numeric code. `errors.ts` in the web package repeats this table, and a test checks that the two match.

| Code | Name                   | Meaning                                                                                                       |
| ---- | ---------------------- | ------------------------------------------------------------------------------------------------------------- |
| 1    | `InvalidDpr`           | The device pixel ratio is not finite, not positive or above the cap.                                          |
| 2    | `InvalidTickCount`     | Too many ticks requested.                                                                                     |
| 3    | `InvalidDomain`        | An axis domain is not finite or is reversed.                                                                  |
| 4    | `InvalidBandPadding`   | Bar padding is out of range.                                                                                  |
| 5    | `InvalidLogDomain`     | A log scale domain is not positive.                                                                           |
| 6    | `ViewportTooLarge`     | Width or height is above the cap.                                                                             |
| 7    | `InvalidViewport`      | Width or height is negative or not finite.                                                                    |
| 8    | `UnsortedX`            | x values go backwards or are not finite.                                                                      |
| 9    | `LengthMismatch`       | Two arrays that must match in length do not.                                                                  |
| 10   | `TooManyItems`         | More points or labels than the cap.                                                                           |
| 11   | `InvalidFontSize`      | The font size is not finite or not positive.                                                                  |
| 12   | `OptionsTruncated`     | The options blob ends inside a record.                                                                        |
| 13   | `OptionsBadValue`      | A value crossing into the engine is malformed, such as a known option record of the wrong length.             |
| 14   | `TooManySeries`        | More than 32 series.                                                                                          |
| 15   | `NameTooLong`          | A series name is above 256 bytes.                                                                             |
| 16   | `BarSeriesUnsupported` | Reserved. Bars and lines can share a chart, so the engine no longer returns it.                               |
| 17   | `InvalidPointBudget`   | The point limit is above 20,000,000.                                                                          |
| 18   | `TooManyAxes`          | More than 4 y axes.                                                                                           |
| 19   | `InvalidAxisIndex`     | A series names a y axis the chart does not have.                                                              |
| 20   | `UnitTooLong`          | A y axis unit is above 32 bytes.                                                                              |
| 21   | `BarXMismatch`         | Bar series of one chart do not share one x.                                                                   |
| 22   | `CandlestickMix`       | A bar, area or scatter series cannot share a chart with a candlestick.                                        |
| 23   | `HeatmapMix`           | A heatmap cannot share a chart with another series.                                                           |
| 24   | `PieMix`               | A pie cannot share a chart with another series.                                                               |
| 1000 | `HostCallbackFailed`   | A host callback threw. Raised by TypeScript, at most once per build.                                          |
| 1001 | `ChartEngineCrashed`   | The WASM module failed to load or trapped. Raised by TypeScript.                                              |
| 1002 | `InvalidOption`        | An option has an invalid value, or a viewport request is invalid; the message names it. Raised by TypeScript. |

Codes are only added.

## Options blob

TypeScript writes it and `oviyan-ffi` decodes it. Each record is:

| Field  | Type                      |
| ------ | ------------------------- |
| tag    | `u16`                     |
| length | `u32`, bytes in the value |
| value  | `length` bytes            |

Little-endian, no padding. An empty blob is valid.

| Tag | Option                                | Value                                                                                                                                                                                                                                                                                                                                                                        | When absent                                                                                                                          |
| --- | ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| 1   | Series colour                         | `u32` as `0xRRGGBBAA`, length 4                                                                                                                                                                                                                                                                                                                                              | the core default `line_rgba` (`0x2C5282FF`). Decoded, no longer written: a series record carries its own colour                      |
| 2   | One series; repeated, in series order | `u8` flags (1 has a colour, 2 is a bar, 4 names an axis, 8 an area, 16 a scatter, 32 a candlestick, 64 OHLC bars, 128 a heatmap, 128 with 2 a pie, neither of which takes a colour or axis), `u32` colour (0 when absent), with flag 4 a `u8` axis index, with flag 32 a `u32` falling colour, then the name in UTF-8. The web package sets flag 4 only for an index above 0 | no series, axis 0                                                                                                                    |
| 3   | Point limit                           | `u32`, length 4                                                                                                                                                                                                                                                                                                                                                              | 10,000,000                                                                                                                           |
| 4   | One y axis; repeated, in axis order   | `u8` flags (1 has a min, 2 has a max, 4 right side), `f32` min, `f32` max (0 when absent), then the unit in UTF-8                                                                                                                                                                                                                                                            | one left axis                                                                                                                        |
| 5   | Coloured units                        | `u8`, 0 or 1, length 1                                                                                                                                                                                                                                                                                                                                                       | 0                                                                                                                                    |
| 6   | Legend                                | `u8` position (0 bottom, 1 left, 2 right), `u8` layout (0 grid, 1 line), `f32` size (grid height or side width, 0 for the default), length 6                                                                                                                                                                                                                                 | no legend. The web package writes it when its rules above show one                                                                   |
| 7   | Time axis                             | `u8`, 1, length 1                                                                                                                                                                                                                                                                                                                                                            | a linear x axis. The host callbacks `offset` and `formatTick` cross as `WasmChart.set_offset` and `set_format_tick`, not in the blob |

Example, one unnamed line series coloured `#2C5282`:

```text
02 00 | 05 00 00 00 | 01 | FF 82 52 2C
```

Rules:

- Decoding is all or nothing: on any error no record is applied.
- A header shorter than 6 bytes, or a length past the end, returns `OptionsTruncated`.
- A known tag with the wrong length, unknown series or axis flags, a name or unit that is not UTF-8, a tag 5 value above 1, an unknown tag 6 position or layout, or a tag 7 value other than 1 returns `OptionsBadValue`.
- Unknown tags are skipped. A repeated tag keeps the last record, except tags 2 and 4, where each record adds a series or an axis.
- Tags are never reused or renumbered. A new tag is added to this table before the decoder changes.

Series data does not cross in the blob: the engine is given one `x` and `y` pair per series record, in the same order, and a count that differs returns `OptionsBadValue`. A candlestick's `open`, `high` and `low` follow through `set_candles`.

The engine's WASM API version is 14 (`WASM_API_VERSION` in `oviyan-ffi` and in the bridge); the package refuses a module with another.

What does not cross in the blob:

- Width, height and DPR are arguments of `build`.
- A series' kind is a flag of its tag 2 record (none for a line); the chart has no kind of its own, and the constructor takes no argument.
- Category labels use their own setter, always called (an empty call clears the last labels). A category axis sends labels and no x; a value or time axis sends each series' x through `add_series` and no labels.
- `fontFamily` stays in TypeScript. `xAxis.type` crosses only as tag 7 (time); `offset` and `formatTick` cross as host callbacks, set before `build`.
- Every other core setting keeps its default and is not public.

TypeScript accepts a colour only as `#RRGGBB` (alpha `FF`) or `#RRGGBBAA`. Anything else is reported through `onError` and the last good frame stays.
