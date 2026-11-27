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
  series: Series[]; // step 1: exactly one
  xAxis?: XAxis;
  width?: number; // CSS pixels
  height?: number; // CSS pixels
  fontFamily?: string;
  mode?: CreationMode; // default 'deferred'
  onError?: (code: number, message: string) => void;
}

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

/** `null`, or a message naming the first invalid option. Never throws. */
export function checkOptions(o: ChartOptions): string | null {
  if (!o || typeof o !== "object") return "options must be an object";
  const { series, xAxis } = o;
  if (!Array.isArray(series) || series.length !== 1) return "series must hold exactly one entry";
  const s = series[0];
  if (!s || typeof s !== "object") return "series[0] must be an object";
  if (s.type !== "line" && s.type !== "bar") return "series[0].type must be 'line' or 'bar'";
  if (!isNumbers(s.y)) return "series[0].y must be an array of numbers";
  if (s.type === "line" && s.x !== undefined && !isNumbers(s.x)) return "series[0].x must be an array of numbers";
  if (s.color !== undefined && (typeof s.color !== "string" || parseColor(s.color) === null)) {
    return "series[0].color must be '#RRGGBB' or '#RRGGBBAA'";
  }
  const axis = xAxis?.type;
  const categories = xAxis?.categories;
  if (s.type === "line") {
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
  if (o.mode !== undefined && !["deferred", "async", "sync"].includes(o.mode)) {
    return "mode must be 'deferred', 'async' or 'sync'";
  }
  return null;
}

/** Shallow merge; the creation mode cannot change. */
export function mergeOptions(prev: ChartOptions, next: Partial<Omit<ChartOptions, "mode">>): ChartOptions {
  return { ...prev, ...next, mode: prev.mode };
}

/** The options blob: `(tag u16, length u32, value)`, little-endian. Step 1 has tag 1, the colour. */
export function encodeOptions(rgba: number | undefined): Uint8Array {
  if (rgba === undefined) return new Uint8Array(0);
  const bytes = new Uint8Array(10);
  const view = new DataView(bytes.buffer);
  view.setUint16(0, 1, true);
  view.setUint32(2, 4, true);
  view.setUint32(6, rgba, true);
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
