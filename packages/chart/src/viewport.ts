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

const unit = (time: boolean) => (time ? TIME_MIN_MS : 1);

/** A request with reversed input swapped, or the 1002 message that names the cause. */
export function parseRequest(v: unknown, name = "viewport"): Request | string {
  if (!v || typeof v !== "object") return `${name} must be an object with numeric min and max`;
  const { min, max } = v as Record<string, unknown>;
  for (const [key, n] of [["min", min], ["max", max]] as const) {
    if (typeof n !== "number" || !Number.isFinite(n) || Math.abs(n) > LIMIT) {
      return `${name}.${key} must be a finite number within ±1e17`;
    }
  }
  const [a, b] = [min as number, max as number];
  return a <= b ? { min: a, max: b } : { min: b, max: a };
}

/**
 * The extent and point count of the data. An omitted x is 0 to n-1 and a non-finite x is skipped.
 * A bar chart has no x on the web side yet, so its extent is the index range of its values.
 */
export function shapeOf(series: { x?: ArrayLike<number>; y: ArrayLike<number> }[], bar: boolean): Shape {
  let lo = Infinity;
  let hi = -Infinity;
  let maxN = 0;
  for (const { x, y } of series) {
    const n = y.length;
    maxN = Math.max(maxN, n);
    if (n === 0) continue;
    if (bar || !x) {
      lo = Math.min(lo, 0);
      hi = Math.max(hi, n - 1);
      continue;
    }
    for (let i = 0; i < x.length; i++) {
      const v = x[i];
      if (!Number.isFinite(v)) continue;
      if (v < lo) lo = v;
      if (v > hi) hi = v;
    }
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
  const one = unit(limits.time);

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
    w = Math.max(w, minRange, limits.time ? TIME_MIN_MS : 0);
    if (w === 0) w = one;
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
    const wmin = Math.max(floor5, minRange, limits.time ? TIME_MIN_MS : 0);
    const zoomIn = current !== undefined && b - a < current.max - current.min;
    const wfloor = zoomIn ? Math.min(wmin, current.max - current.min) : wmin;
    // 4. cap
    const wmax = Math.min(maxRange, e1 - e0);
    // 5. width
    w = Math.max(Math.min(b - a, wmax), wfloor);
    if (w === 0) w = one;
    whole = w >= e1 - e0 || e1 - e0 < wmin;
  }
  if (whole) return { min: e0, max: e1 };

  // 6. position
  const out = place((a + b) / 2, w, e0, e1);
  return Number.isFinite(out.min) && Number.isFinite(out.max) ? out : { min: e0, max: e1 };
}
