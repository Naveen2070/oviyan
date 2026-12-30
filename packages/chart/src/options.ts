// Option types, validation and the bytes that cross into WASM (docs/web-api.md). No WASM import.
import { isZone } from "./tz.ts";

export type CreationMode = "deferred" | "async" | "sync";

/** Evenly spaced x declared by the host: point i is at `start + i * step`. Line series only. */
export interface RegularX {
  start: number;
  step: number; // above 0
}

export interface Series {
  id?: string; // names the series in hiddenSeries; 1 to 256 UTF-16 code units, unique, not starting with #
  type: "line" | "area" | "bar" | "scatter" | "candlestick" | "heatmap" | "pie";
  name?: string;
  color?: string; // '#RRGGBB' or '#RRGGBBAA'; on a candlestick, the rising colour
  x?: Float64Array | number[] | RegularX; // RegularX: nothing to read or copy; omitted: 0 to n-1
  y: Float32Array | number[]; // on a candlestick, the close
  yAxis?: number; // index into ChartOptions.yAxis, default 0
  open?: Float32Array | number[]; // open, high and low: required on a candlestick
  high?: Float32Array | number[];
  low?: Float32Array | number[];
  style?: "candle" | "ohlc"; // candlestick only, default 'candle'
  downColor?: string; // candlestick only: the falling colour
  columns?: number; // heatmap, required: y holds the grid row by row, this many cells to a row
  rows?: string[] | RegularX; // heatmap: row names, top down, or positions, bottom up; default { start: 0, step: 1 }
  colorScale?: ColorScale; // heatmap only
  names?: string[]; // pie, required: one unique name per value, at most 512 of at most 256 bytes
  innerRadius?: number; // pie only: the hole as a fraction of the radius, 0 (default) to 0.9
}

/** How a heatmap's values become colours. */
export interface ColorScale {
  type?: "sequential" | "diverging"; // default sequential
  min?: number; // default the data's
  max?: number;
  center?: number; // the neutral value of a diverging scale, default 0
}

export interface YAxis {
  unit?: string; // written above the axis, at most 32 bytes of UTF-8
  side?: "left" | "right"; // default by position: left, right, left, right
  min?: number; // a fixed end; otherwise taken from the data
  max?: number;
  labelWidth?: number; // least width of the label column in CSS pixels, 0 to 1000; give linked charts the same value to line up their plots
}

/** The largest calendar boundary a time tick sits on. */
export type TimeTier = "year" | "month" | "day" | "hour" | "minute" | "second";

export interface XAxis {
  type?: "category" | "value" | "time"; // default 'category' with a bar series or categories, else 'value'; 'time': x in epoch milliseconds
  categories?: string[];
  /** Time axis: milliseconds to add to a UTC instant to get local time. UTC when absent. */
  offset?: (utcMs: number) => number;
  /** Time axis: a label for a tick, or anything else (a throw too) to keep the English label. */
  formatTick?: (utcMs: number, tier: TimeTier) => string;
  /** Time axis: an IANA zone name or "local" (the viewer's zone). UTC when absent. Excludes offset. */
  tz?: string;
  /** The narrowest and widest visible window, in x units (epoch milliseconds on a time axis). */
  minRange?: number;
  maxRange?: number;
}

/** A visible x window, in x units. */
export interface ViewportRange {
  min: number;
  max: number;
}

/** What a chart reports when the window it draws changes. */
export interface ViewportEvent {
  min: number;
  max: number;
  /** Rises by one in each frame whose window changed; never resets. */
  seq: number;
  /** False while a gesture is under way, true when it ends. */
  final: boolean;
}

export interface Legend {
  position?: "bottom" | "left" | "right"; // default 'bottom'
  layout?: "grid" | "line"; // bottom only, default 'grid'
  height?: number; // bottom grid only, CSS pixels
  width?: number; // left and right only, CSS pixels
  toggle?: boolean; // click an entry to hide or show its series; default on with two or more series
}

/** What the legend says about one series. */
export interface LegendItem {
  id: string; // the series id, or "#" and its 0-based index; for a pie slice, its name
  name: string; // the series name, or 'Series N'
  color: string; // as drawn, lower-case '#rrggbbaa'
  unit: string; // the unit of its y axis, or ''
  axis: number;
  visible: boolean;
  kind: "area" | "bar" | "candlestick" | "heatmap" | "line" | "pie" | "scatter";
}

/** What a formatter is told about the x it formats. */
export interface HoverContext {
  axis: "time" | "value" | "category";
  tz?: string;
  category?: string;
  index: number;
}

export interface HoverSeries {
  name: string;
  index: number;
  unit?: string;
}

export interface HoverHit {
  series: number;
  name: string;
  color: string;
  kind: "line" | "area" | "bar" | "scatter" | "candlestick" | "heatmap" | "pie";
  index: number; // of a merged candle, its first row
  x: number;
  y: number; // of a candle, its close
  px: number;
  py: number;
  open?: number; // candlestick hits only
  high?: number;
  low?: number;
  rows?: number; // rows merged into the candle, 1 when it is one row
  row?: string | number; // heatmap hits only: the name or position of the row and the column
  column?: string | number;
  share?: number; // pie hits only: of the visible total, 0 to 1; series is then the slice
  count?: number; // cells merged into the block; y is their mean
  min?: number;
  max?: number;
}

export interface HoverEvent {
  mode: "grouped" | "solo";
  x: number;
  px: number;
  py: number;
  hits: HoverHit[];
  nearest: number;
}

export interface TooltipOptions {
  mode?: "grouped" | "solo"; // default grouped
  formatX?(x: number, ctx: HoverContext): string;
  formatY?(y: number, series: HoverSeries): string;
  render?(event: HoverEvent, box: HTMLElement): void;
}

export interface ChartOptions {
  series: Series[]; // up to 32 series, any mix of lines and bars; bar series share one x
  xAxis?: XAxis;
  yAxis?: YAxis[]; // 1 to 4 axes, one left axis when absent
  colorAxisUnits?: boolean; // writes each unit in its axis's first series colour
  legend?: boolean | Legend; // shown for two or more series when absent
  hiddenSeries?: string[]; // keys of the hidden series; the host owns the set when given
  defaultHiddenSeries?: string[]; // the starting set while the chart owns it
  onHiddenSeriesChange?: (keys: string[]) => void; // a viewer hid or showed series: the full next set
  width?: number; // CSS pixels
  height?: number; // CSS pixels
  fontFamily?: string;
  maxPoints?: number; // points over all series; default 10,000,000, at most 20,000,000
  viewport?: ViewportRange; // the visible x window; the chart derives what it draws from it
  defaultViewport?: ViewportRange; // where a reset goes; no window when absent
  group?: string; // charts with the same id share one x window
  interactive?: boolean; // wheel, drag, pinch and key input; loads the interact entry
  drag?: "pan" | "zoom"; // what a plain mouse drag does when interactive; default pan
  slider?: boolean; // a slider strip under the chart when interactive
  tooltip?: false | TooltipOptions; // read by the hover entry, not by the chart
  onHover?: (event: HoverEvent | null) => void;
  onViewportChange?: (event: ViewportEvent) => void;
  mode?: CreationMode; // default 'deferred'
  onError?: (code: number, message: string) => void;
}

/** The engine's limits (crates/oviyan-core/src/limits.rs). */
export const DEFAULT_MAX_POINTS = 10_000_000;
const MAX_MAX_POINTS = 20_000_000;

/** The falling colour of a candlestick without `downColor`; the engine's `CANDLE_DOWN_RGBA`. */
const CANDLE_DOWN_RGBA = 0xc4262eff;

const COLOR = /^#([0-9a-fA-F]{6})([0-9a-fA-F]{2})?$/;

/** `#RRGGBB` or `#RRGGBBAA` as an unsigned `0xRRGGBBAA`; anything else is `null`. */
export function parseColor(s: string): number | null {
  const m = COLOR.exec(s);
  return m ? parseInt(m[1] + (m[2] ?? "ff"), 16) : null;
}

/** An array or typed array without BigInts, which cannot become floats. */
const isNumbers = (v: unknown) =>
  Array.isArray(v)
    ? !v.some((n) => typeof n === "bigint")
    : ArrayBuffer.isView(v) &&
      !(v instanceof DataView || v instanceof BigInt64Array || v instanceof BigUint64Array);
const isSize = (v: unknown) => v === undefined || (typeof v === "number" && Number.isFinite(v) && v >= 0);

/** True when x is the position of a name (a category axis), not data: asked for, or implied by a bar or categories. */
export function isCategory({ series, xAxis }: Partial<ChartOptions>): boolean {
  const type = xAxis?.type;
  return type === undefined ? !!series?.some((s) => s?.type === "bar") || xAxis?.categories !== undefined : type === "category";
}

/** The engine's cap on the names of one heatmap axis (MAX_LABELS). */
const MAX_NAMES = 512;

const isStep = (v: unknown) => {
  const { start, step } = (v ?? {}) as Partial<RegularX>;
  return Number.isFinite(start) && Number.isFinite(step) && step! > 0;
};

/** What is wrong with the grid of a heatmap series. */
function checkHeat({ y, x, columns, rows, colorScale }: Series): string | null {
  if (!(Number.isInteger(columns) && columns! > 0 && y.length % columns! === 0)) {
    return ".columns must be a whole number above 0 that divides the number of values";
  }
  if (Array.isArray(rows)) {
    if (rows.length !== y.length / columns! || !rows.every((r) => typeof r === "string")) {
      return ".rows must be one string per row, or { start, step }";
    }
    if (rows.length > MAX_NAMES) return `.rows may name at most ${MAX_NAMES} rows; use { start, step }`;
  } else if (rows !== undefined && !isStep(rows)) {
    return ".rows must be one string per row, or { start, step } (finite, step > 0)";
  }
  if (x !== undefined && !isStep(x)) return ".x of a heatmap must be { start, step } (finite, step > 0)";
  if (colorScale === undefined) return null;
  const { type, min, max, center } = colorScale ?? {};
  if (!colorScale || (type !== undefined && type !== "sequential" && type !== "diverging")) {
    return ".colorScale.type must be 'sequential' or 'diverging'";
  }
  if (![min, max, center].every((v) => v === undefined || Number.isFinite(v)) || min! > max!) {
    return ".colorScale needs finite numbers, min not above max";
  }
  return null;
}

/** What is wrong with a pie series. */
function checkPie({ y, x, names, innerRadius: hole }: Series): string | null {
  const encoder = new TextEncoder();
  const fits = (n: unknown) => typeof n === "string" && encoder.encode(n).length <= 256;
  if (!(Array.isArray(names) && names.length === y.length && names.length <= MAX_NAMES && names.every(fits) && new Set(names).size === names.length)) {
    return `.names must be one unique string of at most 256 bytes per value, at most ${MAX_NAMES} of them`;
  }
  if (hole !== undefined && !(Number.isFinite(hole) && hole >= 0 && hole <= 0.9)) return ".innerRadius must be a number from 0 to 0.9";
  return x === undefined ? null : ".x does not apply to a pie";
}

/** What is wrong with one series, as the rest of a message that starts with its name. */
function checkSeries(s: Series): string | null {
  if (!s || typeof s !== "object") return " must be an object";
  if (!["line", "area", "bar", "scatter", "candlestick", "heatmap", "pie"].includes(s.type)) {
    return ".type must be 'line', 'area', 'bar', 'scatter', 'candlestick', 'heatmap' or 'pie'";
  }
  if (!isNumbers(s.y)) return ".y must be an array of numbers";
  // a pie has no axes, and its colours are by slice: the rest is ignored
  if (s.type === "pie") return checkPie(s) ?? (s.name === undefined || typeof s.name === "string" ? null : ".name must be a string");
  if (s.type === "heatmap") {
    const problem = checkHeat(s);
    if (problem) return problem;
  } else if (s.x !== undefined && !isNumbers(s.x)) {
    const { start, step } = (s.x ?? {}) as Partial<RegularX>;
    if (s.type === "bar" || !Number.isFinite(start) || !(Number.isFinite(step) && step! > 0)) {
      return ".x must be an array of numbers, or on a line, area, scatter or candlestick { start, step } (finite, step > 0)";
    }
  }
  if (s.type === "candlestick") {
    for (const key of ["open", "high", "low"] as const) if (!isNumbers(s[key])) return `.${key} must be an array of numbers`;
    if (s.style !== undefined && s.style !== "candle" && s.style !== "ohlc") return ".style must be 'candle' or 'ohlc'";
    if (s.downColor !== undefined && (typeof s.downColor !== "string" || parseColor(s.downColor) === null)) {
      return ".downColor must be '#RRGGBB' or '#RRGGBBAA'";
    }
  }
  if (s.name !== undefined && typeof s.name !== "string") return ".name must be a string";
  if (s.color !== undefined && (typeof s.color !== "string" || parseColor(s.color) === null)) {
    return ".color must be '#RRGGBB' or '#RRGGBBAA'";
  }
  const axis = s.yAxis;
  // one byte in the blob; whether the axis exists is the engine's rule
  if (axis !== undefined && !(Number.isInteger(axis) && axis >= 0 && axis <= 255)) {
    return ".yAxis must be a whole number from 0 to 255";
  }
  return null;
}

/** What is wrong with one y axis, as the rest of a message that starts with its name. */
function checkAxis(a: YAxis): string | null {
  if (!a || typeof a !== "object") return " must be an object";
  if (a.unit !== undefined && typeof a.unit !== "string") return ".unit must be a string";
  if (a.side !== undefined && a.side !== "left" && a.side !== "right") return ".side must be 'left' or 'right'";
  if (a.min !== undefined && typeof a.min !== "number") return ".min must be a number";
  if (a.max !== undefined && typeof a.max !== "number") return ".max must be a number";
  if (a.labelWidth !== undefined && !(Number.isFinite(a.labelWidth) && a.labelWidth >= 0 && a.labelWidth <= 1000)) {
    return ".labelWidth must be a number from 0 to 1000";
  }
  return null;
}

/** What is wrong with the y axis options. */
function checkAxes({ yAxis, colorAxisUnits }: ChartOptions): string | null {
  if (yAxis !== undefined) {
    if (!Array.isArray(yAxis) || yAxis.length === 0) return "yAxis must be a non-empty array";
    for (const [i, a] of yAxis.entries()) {
      const problem = checkAxis(a);
      if (problem) return `yAxis[${i}]${problem}`;
    }
  }
  if (colorAxisUnits !== undefined && typeof colorAxisUnits !== "boolean") return "colorAxisUnits must be a boolean";
  return null;
}

const POSITIONS = ["bottom", "left", "right"];

/** What is wrong with the legend option. */
function checkLegend({ legend }: ChartOptions): string | null {
  if (legend === undefined || typeof legend === "boolean") return null;
  if (!legend || typeof legend !== "object") return "legend must be a boolean or an object";
  const { position = "bottom", layout, height, width, toggle } = legend;
  if (toggle !== undefined && typeof toggle !== "boolean") return "legend.toggle must be a boolean";
  if (!POSITIONS.includes(position)) return "legend.position must be 'bottom', 'left' or 'right'";
  const side = position !== "bottom";
  if (layout !== undefined) {
    if (side) return "legend.layout applies to a bottom legend only";
    if (layout !== "grid" && layout !== "line") return "legend.layout must be 'grid' or 'line'";
  }
  if (height !== undefined && (side || layout === "line")) return "legend.height applies to a bottom grid only";
  if (width !== undefined && !side) return "legend.width applies to a left or right legend only";
  for (const [name, size] of Object.entries({ height, width })) {
    if (size !== undefined && !(Number.isFinite(size) && size > 0)) return `legend.${name} must be a positive number`;
  }
  return null;
}

/** The legend to ask the engine for, or undefined for none. Assumes checked options. */
export function resolveLegend({ legend, series }: ChartOptions): Legend | undefined {
  if (legend === false) return undefined;
  // a heatmap's setting asks for its colour key, which is shown by default
  if (series[0]?.type === "heatmap") return {};
  // the slices are the entries, so one is enough
  if (series[0]?.type === "pie") legend ??= true;
  if (legend === undefined) return series.length > 1 ? {} : undefined;
  return legend === true ? {} : legend;
}

/** The message for bar series that do not share one x (engine code 21), or null. Assumes checked series. */
export function barXMismatch({ series, xAxis }: ChartOptions): string | null {
  if (isCategory({ series, xAxis })) return null; // the engine gives every bar the index
  const bars = series.map((s, i) => [s, i] as const).filter(([s]) => s.type === "bar");
  const [first, at] = bars[0] ?? [];
  for (const [s, i] of bars.slice(1)) {
    const a = first!.x as ArrayLike<number> | undefined;
    const b = s.x as ArrayLike<number> | undefined;
    if (a && b && a !== b && (a.length !== b.length || Array.prototype.some.call(a, (v, k) => v !== b[k]))) {
      return `bar series of one chart must share one x (series[${i}].x differs from series[${at}].x)`;
    }
  }
  return null;
}

/** `null`, or a message naming the first invalid option. Never throws. */
export function checkOptions(o: ChartOptions): string | null {
  if (!o || typeof o !== "object") return "options must be an object";
  const { series, xAxis } = o;
  if (!Array.isArray(series) || series.length === 0) return "series must be a non-empty array";
  // the series count and name length are the engine's rules: it answers with a code
  for (const [i, s] of series.entries()) {
    const problem = checkSeries(s);
    if (problem) return `series[${i}]${problem}`;
  }
  const ids = new Set<string>();
  for (const [i, { id }] of series.entries()) {
    if (id === undefined) continue;
    if (typeof id !== "string" || id.length < 1 || id.length > 256 || id[0] === "#" || ids.has(id)) {
      return `series[${i}].id must be a unique string of 1 to 256 UTF-16 code units that does not start with #`;
    }
    ids.add(id);
  }
  for (const name of ["hiddenSeries", "defaultHiddenSeries"] as const) {
    const keys = o[name];
    if (keys !== undefined && !(Array.isArray(keys) && keys.every((k) => typeof k === "string" && k.length <= 256))) {
      return `${name} must be an array of strings of at most 256 UTF-16 code units`;
    }
  }
  if (o.onHiddenSeriesChange !== undefined && typeof o.onHiddenSeriesChange !== "function") {
    return "onHiddenSeriesChange must be a function";
  }
  const { group } = o;
  if (group !== undefined && (typeof group !== "string" || group === "" || group.length > 256)) {
    return "group must be a string of 1 to 256 characters";
  }
  for (const key of ["interactive", "slider"] as const) {
    if (o[key] !== undefined && typeof o[key] !== "boolean") return `${key} must be a boolean`;
  }
  if (o.drag !== undefined && o.drag !== "pan" && o.drag !== "zoom") return 'drag must be "pan" or "zoom"';
  const tip = o.tooltip;
  if (tip !== undefined && tip !== false) {
    if (!tip || typeof tip !== "object") return "tooltip must be false or an object";
    if (tip.mode !== undefined && tip.mode !== "grouped" && tip.mode !== "solo") return 'tooltip.mode must be "grouped" or "solo"';
    for (const key of ["formatX", "formatY", "render"] as const) {
      if (tip[key] !== undefined && typeof tip[key] !== "function") return `tooltip.${key} must be a function`;
    }
  }
  if (o.onHover !== undefined && typeof o.onHover !== "function") return "onHover must be a function";
  const axis = xAxis?.type;
  const categories = xAxis?.categories;
  for (const key of ["offset", "formatTick"] as const) {
    const callback = xAxis?.[key];
    if (callback === undefined) continue;
    if (typeof callback !== "function") return `xAxis.${key} must be a function`;
    if (axis !== "time") return `xAxis.${key} applies to a time axis only`;
  }
  const tz = xAxis?.tz;
  if (tz !== undefined) {
    if (typeof tz !== "string") return "xAxis.tz must be a string";
    if (axis !== "time") return "xAxis.tz applies to a time axis only";
    if (xAxis?.offset !== undefined) return "xAxis.tz and xAxis.offset cannot both be set";
    if (!isZone(tz)) return `xAxis.tz is not a known time zone: ${tz}`;
  }
  for (const key of ["minRange", "maxRange"] as const) {
    const v = xAxis?.[key];
    if (v !== undefined && !(typeof v === "number" && Number.isFinite(v) && v > 0)) {
      return `xAxis.${key} must be a finite number above 0`;
    }
  }
  if (xAxis?.minRange !== undefined && xAxis.maxRange !== undefined && xAxis.minRange > xAxis.maxRange) {
    return "xAxis.minRange must not be above xAxis.maxRange";
  }
  if (axis !== undefined && axis !== "category" && axis !== "value" && axis !== "time") {
    return "xAxis.type must be 'category', 'value' or 'time'";
  }
  const heat = series.find((s) => s.type === "heatmap");
  const pie = series.some((s) => s.type === "pie");
  if (pie) {
    if (series.length > 1) return "a pie must be the only series";
    if (categories !== undefined || axis !== undefined) return "xAxis.categories and xAxis.type do not apply to a pie";
  } else if (heat) {
    if (series.length > 1) return "a heatmap must be the only series";
    if (categories !== undefined) {
      if (axis !== undefined && axis !== "category") return "xAxis.categories applies to a category axis only";
      if (!Array.isArray(categories) || !categories.every((c) => typeof c === "string")) return "xAxis.categories must be an array of strings";
      if (categories.length !== heat.columns) return `xAxis.categories must name all ${heat.columns} columns`;
      if (categories.length > MAX_NAMES) return `xAxis.categories may name at most ${MAX_NAMES} columns; use x: { start, step }`;
      if (heat.x !== undefined) return "series[0].x and xAxis.categories cannot both be set";
    } else if (axis === "category") return "xAxis.categories must be an array of strings on a category axis";
  } else if (isCategory(o)) {
    if (!Array.isArray(categories) || !categories.every((c) => typeof c === "string")) {
      return "xAxis.categories must be an array of strings on a category axis";
    }
    // the engine gives every series the index as x, so each needs one value per name
    const short = series.findIndex((s) => s.y.length !== categories.length);
    if (short >= 0) return `series[${short}] has ${series[short].y.length} values but there are ${categories.length} categories`;
  } else {
    if (categories !== undefined) return "xAxis.categories applies to a category axis only";
    const noX = series.findIndex((s) => s.x === undefined && (axis === "time" || s.type === "bar"));
    if (noX >= 0) return `series[${noX}].x is required with a ${axis === "time" ? "time" : "value"} axis`;
    // a bar's x places it, so it must be finite and ordered; a line's is the engine's rule
    for (const [i, s] of series.entries()) {
      if (s.type !== "bar") continue;
      if (!Array.from(s.x as ArrayLike<number>).every((v, k, x) => Number.isFinite(v) && (k === 0 || x[k - 1] <= v))) {
        return `series[${i}].x must be finite numbers in non-decreasing order with a ${axis === "time" ? "time" : "value"} axis`;
      }
    }
    const different = barXMismatch(o);
    if (different) return different;
  }
  const problem = (pie ? null : checkAxes(o)) ?? checkLegend(o);
  if (problem) return problem;
  if (!isSize(o.width)) return "width must be a finite number, 0 or more";
  if (!isSize(o.height)) return "height must be a finite number, 0 or more";
  const max = o.maxPoints;
  if (max !== undefined && !(Number.isInteger(max) && max >= 1 && max <= MAX_MAX_POINTS)) {
    return `maxPoints must be a whole number from 1 to ${MAX_MAX_POINTS}`;
  }
  if (o.mode !== undefined && !["deferred", "async", "sync"].includes(o.mode)) {
    return "mode must be 'deferred', 'async' or 'sync'";
  }
  return null;
}

/** Shallow merge; the creation mode cannot change. */
export function mergeOptions(prev: ChartOptions, next: Partial<Omit<ChartOptions, "mode">>): ChartOptions {
  return { ...prev, ...next, mode: prev.mode };
}

/**
 * The options blob: `(tag u16, length u32, value)`, little-endian. Tag 2 is one series, repeated
 * in series order: flags (1 has a colour, 2 is a bar, 4 names an axis, 8 is an area, 16 a scatter, 32 a candlestick,
 * 64 drawn as OHLC bars, 128 is a heatmap,
 * 128 with 2 is a pie), the colour, the axis index when flagged, the falling colour on a candlestick, the name. Tag 3 is the point limit. Tag 4 is one y axis, repeated in axis order:
 * flags (1 has min, 2 has max, 4 right side, 8 has a least label width), min, max, the label width
 * when flagged, the unit. Tag 5 colours the units. Tag 6
 * asks for a legend: position (bottom, left, right), layout (grid, line), size (0 for default). Tag 7
 * (written last) makes x a time axis.
 */
export function encodeOptions(
  series: Series[],
  maxPoints?: number,
  yAxis: YAxis[] = [],
  colorAxisUnits?: boolean,
  legend?: Legend,
  time?: boolean,
): Uint8Array {
  const encoder = new TextEncoder();
  const names = series.map((s) => encoder.encode(s.name ?? ""));
  // the colour and axis of a heatmap or a pie are ignored, so neither is written
  const plain = (s: Series) => s.type === "heatmap" || s.type === "pie";
  const axes = series.map((s) => (plain(s) ? 0 : (s.yAxis ?? 0)));
  const units = yAxis.map((a) => encoder.encode(a.unit ?? ""));
  const size =
    names.reduce((n, name, i) => n + 11 + (axes[i] ? 1 : 0) + (series[i].type === "candlestick" ? 4 : 0) + name.length, 0) +
    units.reduce((n, unit, i) => n + 15 + (yAxis[i].labelWidth ? 4 : 0) + unit.length, 0) +
    (maxPoints === undefined ? 0 : 10) +
    (colorAxisUnits ? 7 : 0) +
    (legend ? 12 : 0) +
    (time ? 7 : 0);
  const bytes = new Uint8Array(size);
  const view = new DataView(bytes.buffer);
  let at = 0;
  /** Writes a record header and returns where its value starts. */
  const record = (tag: number, length: number) => {
    view.setUint16(at, tag, true);
    view.setUint32(at + 2, length, true);
    const value = at + 6;
    at = value + length;
    return value;
  };
  series.forEach((s, i) => {
    const rgba = s.color === undefined || plain(s) ? null : parseColor(s.color);
    const axis = axes[i];
    // axis 0 is not written, so a chart without axes encodes as it always has
    const candle = s.type === "candlestick";
    const head = (axis ? 6 : 5) + (candle ? 4 : 0);
    const value = record(2, head + names[i].length);
    const kind = { line: 0, bar: 2, area: 8, scatter: 16, candlestick: 32, heatmap: 128, pie: 130 }[s.type];
    view.setUint8(value, (rgba === null ? 0 : 1) | (axis ? 4 : 0) | kind | (candle && s.style === "ohlc" ? 64 : 0));
    view.setUint32(value + 1, rgba ?? 0, true);
    if (axis) view.setUint8(value + 5, axis);
    if (candle) view.setUint32(value + head - 4, s.downColor === undefined ? CANDLE_DOWN_RGBA : parseColor(s.downColor)!, true);
    bytes.set(names[i], value + head);
  });
  if (maxPoints !== undefined) view.setUint32(record(3, 4), maxPoints, true);
  yAxis.forEach((a, i) => {
    const right = (a.side ?? (i % 2 ? "right" : "left")) === "right";
    // 0 is not written: it means no least width
    const head = a.labelWidth ? 13 : 9;
    const value = record(4, head + units[i].length);
    view.setUint8(value, (a.min === undefined ? 0 : 1) | (a.max === undefined ? 0 : 2) | (right ? 4 : 0) | (a.labelWidth ? 8 : 0));
    view.setFloat32(value + 1, a.min ?? 0, true);
    view.setFloat32(value + 5, a.max ?? 0, true);
    if (a.labelWidth) view.setFloat32(value + 9, a.labelWidth, true);
    bytes.set(units[i], value + head);
  });
  if (colorAxisUnits) view.setUint8(record(5, 1), 1);
  if (legend) {
    const position = POSITIONS.indexOf(legend.position ?? "bottom");
    const value = record(6, 6);
    view.setUint8(value, position);
    view.setUint8(value + 1, legend.layout === "line" ? 1 : 0);
    // capped: past an f32 it would arrive as infinity, which the engine reads as "default"
    view.setFloat32(value + 2, Math.min((position ? legend.width : legend.height) ?? 0, 1e6), true);
  }
  if (time) view.setUint8(record(7, 1), 1);
  return bytes;
}

/** Labels as one string plus n+1 UTF-8 byte offsets. */
export function encodeLabels(labels: string[]): { joined: string; offsets: Uint32Array } {
  const encoder = new TextEncoder();
  const offsets = new Uint32Array(labels.length + 1);
  // a lone surrogate becomes U+FFFD per label, so joining cannot pair it with its neighbour
  const replacement = String.fromCharCode(0xfffd);
  const clean = labels.map((label) => label.replace(/\p{Surrogate}/gu, replacement));
  clean.forEach((label, i) => (offsets[i + 1] = offsets[i] + encoder.encode(label).length));
  return { joined: clean.join(""), offsets };
}
