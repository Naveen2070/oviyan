// The viewport clamp (ADR 0017): a pure function from a request to the window a chart draws. No DOM.

export interface Request {
  min: number;
  max: number;
}
/** `pan` keeps the current width; every other change (set, zoom, reset) is a `set`. */
export type Op = "set" | "pan";
export interface Limits {
  minRange?: number;
  maxRange?: number;
  time: boolean;
}
/** `extent` is [E0, E1] over all series, or null; `maxN` is the longest series' point count. */
export interface Shape {
  extent: [number, number] | null;
  maxN: number;
}

/** The largest magnitude a request may have, as on the time axis. */
const LIMIT = 1e17;
/** Five times the mean point spacing is the narrowest window the data allows. */
const FLOOR_POINTS = 5;
const TIME_MIN_MS = 1000;

/** A request with reversed input swapped, or the 1002 message that names the cause. */
export function parseRequest(v: unknown, name = "viewport"): Request | string {
  if (!v || typeof v !== "object") return `${name} must be an object with numeric min and max`;
  const r = v as Record<string, number>;
  for (const key of ["min", "max"]) {
    if (typeof r[key] !== "number" || !(Math.abs(r[key]) <= LIMIT)) return `${name}.${key} must be a finite number within ±1e17`; // the negated test is true for NaN
  }
  return { min: Math.min(r.min, r.max), max: Math.max(r.min, r.max) };
}

/** The closest gap between neighbouring finite x: a bar's slot. 1 for a single x or no x. */
function slotOf(x: ArrayLike<number> | undefined): number {
  let gap = Infinity;
  let prev = NaN;
  for (let i = 0; x && i < x.length; i++) {
    const v = x[i];
    if (!Number.isFinite(v)) continue;
    if (v > prev) gap = Math.min(gap, v - prev);
    if (!(v <= prev)) prev = v; // also true while prev is NaN
  }
  return Number.isFinite(gap) ? gap : 1;
}

/** A series as the extent rule sees it; `type` is absent for a line; an area counts as one. */
export interface ShapeSeries {
  type?: "line" | "area" | "bar" | "scatter" | "candlestick" | "heatmap" | "pie";
  x?: ArrayLike<number> | { start: number; step: number };
  y: ArrayLike<number>;
}

/**
 * A bar's slot: 1 on a category axis, else the closest gap of the bars' shared x (the first bar
 * series'; the engine refuses bar series with different x). 1 without a bar.
 */
export function barSlot(series: ShapeSeries[], byIndex: boolean): number {
  return byIndex ? 1 : slotOf(series.find((s) => s.type === "bar")?.x as ArrayLike<number> | undefined);
}

/**
 * The least and greatest finite x, or [Infinity, -Infinity] for none. Sorted x, the usual case, is
 * answered by its two ends after one comparison per point, about three times faster than the scan.
 */
function ends(x: ArrayLike<number>): [number, number] {
  const n = x.length;
  const first = x[0]!;
  const last = x[n - 1]!;
  if (Number.isFinite(first) && Number.isFinite(last)) {
    let i = 1;
    while (i < n && x[i]! >= x[i - 1]!) i++; // false for NaN
    if (i === n) return [first, last];
  }
  let a = Infinity;
  let b = -Infinity;
  for (let i = 0; i < n; i++) {
    const v = x[i]!;
    if (!Number.isFinite(v)) continue;
    if (v < a) a = v;
    if (v > b) b = v;
  }
  return [a, b];
}

/**
 * The x distance one row of a candlestick takes: the median positive step over its first 257 rows
 * (the lower middle for an even count), 1 without one. The rule of the core's `candle::spacing`.
 */
function spacing(x: ShapeSeries["x"], n: number): number {
  const at = (i: number) => (!x ? i : Array.isArray(x) || ArrayBuffer.isView(x) ? (x as ArrayLike<number>)[i]! : (x as { start: number }).start + i * (x as { step: number }).step);
  const steps: number[] = [];
  for (let i = 1; i < Math.min(n, 257); i++) {
    const d = at(i) - at(i - 1);
    if (d > 0 && d < Infinity) steps.push(d);
  }
  steps.sort((a, b) => a - b);
  return steps[Math.max(steps.length - 1, 0) >> 1] ?? 1;
}

/**
 * The extent and point count of the data, as the engine draws it at full view. An omitted x is 0
 * to n-1 and a non-finite x is skipped. A category chart (`byIndex`) uses the index range of its
 * values for every series and reaches half a slot past it; on other axes the bar series' own
 * extent is padded by half the slot and a candlestick's by half its spacing, then united with the
 * line extents as they are.
 */
export function shapeOf(series: ShapeSeries[], byIndex: boolean): Shape {
  let lo = Infinity;
  let hi = -Infinity;
  let blo = Infinity;
  let bhi = -Infinity;
  let maxN = 0;
  for (const { type, x, y } of series) {
    if (type === "heatmap" || type === "pie") continue; // no zoom: no extent
    const n = y.length;
    maxN = Math.max(maxN, n);
    if (n === 0) continue;
    let a = 0;
    let b = n - 1;
    if (!byIndex && x && !(Array.isArray(x) || ArrayBuffer.isView(x))) {
      const r = x as { start: number; step: number };
      a = r.start;
      b = a + (n - 1) * r.step;
    } else if (!byIndex && x) {
      [a, b] = ends(x as ArrayLike<number>); // the branch above took the declared form
    }
    if (type === "candlestick" && !byIndex) {
      const pad = spacing(x, n) / 2;
      a -= pad;
      b += pad;
    }
    if (type === "bar" || byIndex) {
      blo = Math.min(blo, a);
      bhi = Math.max(bhi, b);
    } else {
      lo = Math.min(lo, a);
      hi = Math.max(hi, b);
    }
  }
  const half = barSlot(series, byIndex) / 2;
  if (blo <= bhi) {
    lo = Math.min(lo, blo - half);
    hi = Math.max(hi, bhi + half);
  }
  return { extent: lo <= hi ? [lo, hi] : null, maxN };
}

/** A window of width `w` around `centre`, moved (never shrunk) to lie inside [e0, e1]. */
function place(centre: number, w: number, e0: number, e1: number): Request {
  const lo = centre - w / 2;
  if (lo < e0) return { min: e0, max: Math.min(e0 + w, e1) };
  if (lo + w > e1) return { min: Math.max(e1 - w, e0), max: e1 };
  return { min: lo, max: lo + w };
}

export function clamp(request: Request | null, op: Op, limits: Limits, shape: Shape, current?: Request): Request {
  const [e0, e1] = shape.extent ?? [NaN, NaN];
  const usable = shape.extent !== null && e1 > e0;
  const tmin = limits.time ? TIME_MIN_MS : 0; // the least width the unit allows

  // 0. no request: the whole data
  if (!request) {
    if (!shape.extent) return { min: 0, max: 1 };
    if (!usable) {
      const d = Math.max(Math.abs(e0) * 1e-6, 0.5); // the widening of the core's layout
      return { min: e0 - d, max: e0 + d };
    }
    return { min: e0, max: e1 };
  }

  const { min: a, max: b } = request;
  const minRange = limits.minRange ?? 0;
  const maxRange = limits.maxRange ?? Infinity;

  // 1. a request but no usable extent: the request, limited, then raised; the minimum wins
  if (!usable) {
    let w = Math.min(b - a, maxRange);
    w = Math.max(w, minRange, tmin) || 1;
    return place((a + b) / 2, w, -Infinity, Infinity);
  }

  let w: number;
  let whole: boolean;
  if (op === "pan" && current) {
    // 2. pan: the width stays
    w = current.max - current.min;
    whole = w >= e1 - e0;
  } else {
    // 3. floor width
    const floor5 = shape.maxN >= 2 ? (FLOOR_POINTS * (e1 - e0)) / (shape.maxN - 1) : 0;
    const wmin = Math.max(floor5, minRange, tmin);
    const zoomIn = current !== undefined && b - a < current.max - current.min;
    const wfloor = zoomIn ? Math.min(wmin, current.max - current.min) : wmin;
    // 4. cap
    const wmax = Math.min(maxRange, e1 - e0);
    // 5. width
    w = Math.max(Math.min(b - a, wmax), wfloor) || 1; // time is already at least a second
    whole = w >= e1 - e0 || e1 - e0 < wmin;
  }
  if (whole) return { min: e0, max: e1 };

  // 6. position
  const out = place((a + b) / 2, w, e0, e1);
  return Number.isFinite(out.min) && Number.isFinite(out.max) ? out : { min: e0, max: e1 };
}
