export function lowerBound(arr: Float64Array, target: number): number {
  let lo = 0;
  let hi = arr.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (arr[mid] < target) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/**
 * Re-slices visible [x0, x1] via binary search and applies min/max per pixel column.
 * Writes (px, py) pairs into preallocated `out` (capacity >= widthPx * 4).
 * Returns the number of points written.
 */
export function downsampleMinMax(
  x: Float64Array,
  y: Float32Array,
  x0: number,
  x1: number,
  widthPx: number,
  heightPx: number,
  yMin: number,
  yMax: number,
  out: Float32Array
): number {
  if (widthPx <= 0 || heightPx <= 0 || x1 <= x0 || x.length === 0) return 0;

  const start = Math.max(0, lowerBound(x, x0) - 1);
  const end = Math.min(x.length - 1, lowerBound(x, x1));
  const count = end - start + 1;
  if (count <= 0) return 0;

  const xScale = widthPx / (x1 - x0);
  const yScale = heightPx / (yMax - yMin || 1);
  let outIdx = 0;

  if (count <= widthPx * 2) {
    for (let i = start; i <= end; i++) {
      out[outIdx++] = (x[i] - x0) * xScale;
      out[outIdx++] = heightPx - (y[i] - yMin) * yScale;
    }
    return outIdx >>> 1;
  }

  const step = count / widthPx;
  for (let col = 0; col < widthPx; col++) {
    const bStart = start + Math.floor(col * step);
    const bEnd = Math.min(end, start + Math.floor((col + 1) * step) - 1);
    if (bStart > bEnd) continue;

    let minVal = Infinity;
    let maxVal = -Infinity;
    let minIdx = bStart;
    let maxIdx = bStart;

    for (let i = bStart; i <= bEnd; i++) {
      const v = y[i];
      if (v < minVal) {
        minVal = v;
        minIdx = i;
      }
      if (v > maxVal) {
        maxVal = v;
        maxIdx = i;
      }
    }

    const first = minIdx < maxIdx ? minIdx : maxIdx;
    const second = minIdx < maxIdx ? maxIdx : minIdx;

    out[outIdx++] = (x[first] - x0) * xScale;
    out[outIdx++] = heightPx - (y[first] - yMin) * yScale;

    if (second !== first) {
      out[outIdx++] = (x[second] - x0) * xScale;
      out[outIdx++] = heightPx - (y[second] - yMin) * yScale;
    }
  }

  return outIdx >>> 1;
}


/** Min/max pyramid (TS port of oviyan-core's Pyramid). levels[k-1] = [minIdx, maxIdx] per full 2^k block. */
export class Pyramid {
  levels: Uint32Array[] = [];
  constructor(readonly y: Float32Array) {
    let len = y.length >> 1;
    if (len === 0) return;
    const l1 = new Uint32Array(len * 2);
    for (let b = 0; b < len; b++) {
      const i = 2 * b, j = i + 1;
      l1[2 * b] = y[j] < y[i] ? j : i;
      l1[2 * b + 1] = y[j] > y[i] ? j : i;
    }
    this.levels.push(l1);
    while (len >> 1 > 0) {
      len >>= 1;
      const prev = this.levels[this.levels.length - 1];
      const next = new Uint32Array(len * 2);
      for (let b = 0; b < len; b++) {
        const l = 2 * (2 * b), r = l + 2;
        next[2 * b] = y[prev[r]] < y[prev[l]] ? prev[r] : prev[l];
        next[2 * b + 1] = y[prev[r + 1]] > y[prev[l + 1]] ? prev[r + 1] : prev[l + 1];
      }
      this.levels.push(next);
    }
  }

  /** Writes min/max raw indices over [lo, hi) into res[0], res[1]. Requires lo < hi. */
  range(lo: number, hi: number, res: Uint32Array): void {
    const y = this.y;
    let mn = -1, mx = -1;
    let k = 0;
    while (lo < hi) {
      if (lo & 1) {
        const a = k === 0 ? lo : this.levels[k - 1][2 * lo];
        const b = k === 0 ? lo : this.levels[k - 1][2 * lo + 1];
        if (mn < 0 || y[a] < y[mn] || (y[a] === y[mn] && a < mn)) mn = a;
        if (mx < 0 || y[b] > y[mx] || (y[b] === y[mx] && b < mx)) mx = b;
        lo++;
      }
      if (hi & 1) {
        hi--;
        const a = k === 0 ? hi : this.levels[k - 1][2 * hi];
        const b = k === 0 ? hi : this.levels[k - 1][2 * hi + 1];
        if (mn < 0 || y[a] < y[mn] || (y[a] === y[mn] && a < mn)) mn = a;
        if (mx < 0 || y[b] > y[mx] || (y[b] === y[mx] && b < mx)) mx = b;
      }
      lo >>= 1;
      hi >>= 1;
      k++;
    }
    res[0] = mn;
    res[1] = mx;
  }
}

const rangeRes = new Uint32Array(2);

/** M4 (first, min, max, last per column) using a prebuilt Pyramid. `out` needs capacity >= widthPx * 8. */
/** false = emit only min/max per column (2 points) instead of M4 (4); set by `?m4=0` for experiments. */
export const pyramidOptions = { m4: true };
const m4Idx = new Int32Array(4);

export function downsampleMinMaxPyramid(
  p: Pyramid,
  x: Float64Array,
  y: Float32Array,
  x0: number,
  x1: number,
  widthPx: number,
  heightPx: number,
  yMin: number,
  yMax: number,
  out: Float32Array
): number {
  if (widthPx <= 0 || heightPx <= 0 || x1 <= x0 || x.length === 0) return 0;
  const start = Math.max(0, lowerBound(x, x0) - 1);
  const end = Math.min(x.length - 1, lowerBound(x, x1));
  const count = end - start + 1;
  if (count <= 0) return 0;
  if (count <= widthPx * 2) return downsampleMinMax(x, y, x0, x1, widthPx, heightPx, yMin, yMax, out);

  const xScale = widthPx / (x1 - x0);
  const yScale = heightPx / (yMax - yMin || 1);
  const step = count / widthPx;
  let o = 0;
  for (let col = 0; col < widthPx; col++) {
    const bStart = start + Math.floor(col * step);
    const bEnd = Math.min(end, start + Math.floor((col + 1) * step) - 1);
    if (bStart > bEnd) continue;
    p.range(bStart, bEnd + 1, rangeRes);
    if (pyramidOptions.m4) {
      m4Idx[0] = bStart;
      m4Idx[1] = rangeRes[0];
      m4Idx[2] = rangeRes[1];
      m4Idx[3] = bEnd;
      m4Idx.sort();
      for (let k = 0; k < 4; k++) {
        const i = m4Idx[k];
        if (k > 0 && i === m4Idx[k - 1]) continue;
        out[o++] = (x[i] - x0) * xScale;
        out[o++] = heightPx - (y[i] - yMin) * yScale;
      }
    } else {
      const a = rangeRes[0], b = rangeRes[1];
      const first = a < b ? a : b;
      const second = a < b ? b : a;
      out[o++] = (x[first] - x0) * xScale;
      out[o++] = heightPx - (y[first] - yMin) * yScale;
      if (second !== first) {
        out[o++] = (x[second] - x0) * xScale;
        out[o++] = heightPx - (y[second] - yMin) * yScale;
      }
    }
  }
  return o >>> 1;
}
