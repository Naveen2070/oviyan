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
