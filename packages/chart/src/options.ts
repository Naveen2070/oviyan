// Option types, validation and the bytes that cross into WASM (docs/web-api.md). No WASM import.

export type CreationMode = "deferred" | "async" | "sync";

export interface Series {
  type: "line" | "bar";
  name?: string;
  color?: string; // '#RRGGBB' or '#RRGGBBAA'
  x?: Float64Array | number[];
  y: Float32Array | number[];
}

export interface XAxis {
  type?: "category" | "value"; // default 'value'; 'time' is added in step 2d
  categories?: string[];
}

export interface ChartOptions {
  series: Series[]; // up to 32 line series, or one bar series
  xAxis?: XAxis;
  width?: number; // CSS pixels
  height?: number; // CSS pixels
  fontFamily?: string;
  maxPoints?: number; // points over all series; default 10,000,000, at most 20,000,000
  mode?: CreationMode; // default 'deferred'
  onError?: (code: number, message: string) => void;
}

/** The engine's limits (crates/oviyan-core/src/limits.rs). */
export const DEFAULT_MAX_POINTS = 10_000_000;
const MAX_MAX_POINTS = 20_000_000;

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

/** What is wrong with one series, as the rest of a message that starts with its name. */
function checkSeries(s: Series): string | null {
  if (!s || typeof s !== "object") return " must be an object";
  if (s.type !== "line" && s.type !== "bar") return ".type must be 'line' or 'bar'";
  if (!isNumbers(s.y)) return ".y must be an array of numbers";
  if (s.type === "line" && s.x !== undefined && !isNumbers(s.x)) return ".x must be an array of numbers";
  if (s.name !== undefined && typeof s.name !== "string") return ".name must be a string";
  if (s.color !== undefined && (typeof s.color !== "string" || parseColor(s.color) === null)) {
    return ".color must be '#RRGGBB' or '#RRGGBBAA'";
  }
  return null;
}

/** `null`, or a message naming the first invalid option. Never throws. */
export function checkOptions(o: ChartOptions): string | null {
  if (!o || typeof o !== "object") return "options must be an object";
  const { series, xAxis } = o;
  if (!Array.isArray(series) || series.length === 0) return "series must be a non-empty array";
  // the series count, name length and mixed types are the engine's rules: it answers with a code
  for (const [i, s] of series.entries()) {
    const problem = checkSeries(s);
    if (problem) return `series[${i}]${problem}`;
  }
  const bar = series[0].type === "bar";
  const axis = xAxis?.type;
  const categories = xAxis?.categories;
  if (!bar) {
    if (axis !== undefined && axis !== "value") return "xAxis.type must be 'value' for a line";
    if (categories !== undefined) return "xAxis.categories applies to bars only";
  } else {
    if (axis !== undefined && axis !== "category") return "xAxis.type must be 'category' for bars";
    if (!Array.isArray(categories) || !categories.every((c) => typeof c === "string")) {
      return "xAxis.categories must be an array of strings for bars";
    }
  }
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
 * in series order: flags (1 has a colour, 2 is a bar), the colour, the name. Tag 3 is the point limit.
 */
export function encodeOptions(series: Series[], maxPoints?: number): Uint8Array {
  const encoder = new TextEncoder();
  const names = series.map((s) => encoder.encode(s.name ?? ""));
  const size = names.reduce((n, name) => n + 11 + name.length, maxPoints === undefined ? 0 : 10);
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
    const rgba = s.color === undefined ? null : parseColor(s.color);
    const value = record(2, 5 + names[i].length);
    view.setUint8(value, (rgba === null ? 0 : 1) | (s.type === "bar" ? 2 : 0));
    view.setUint32(value + 1, rgba ?? 0, true);
    bytes.set(names[i], value + 5);
  });
  if (maxPoints !== undefined) view.setUint32(record(3, 4), maxPoints, true);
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
