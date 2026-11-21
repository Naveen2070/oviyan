export interface SeriesData {
  x: Float64Array;
  y: Float32Array;
  yMin: number;
  yMax: number;
}

/**
 * Generates deterministic synthetic time-series data with periodic spikes
 * to verify min/max downsampling preserves peaks.
 */
export function generateSeries(count: number): SeriesData {
  const x = new Float64Array(count);
  const y = new Float32Array(count);

  let val = 100;
  let yMin = Infinity;
  let yMax = -Infinity;

  let seed = 42;
  const nextRand = (): number => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 4294967296;
  };

  for (let i = 0; i < count; i++) {
    x[i] = i;
    val += (nextRand() - 0.5) * 2.0;
    const v = i % 5000 === 0 ? val + 40 : i % 7500 === 0 ? val - 35 : val;
    y[i] = v;
    if (v < yMin) yMin = v;
    if (v > yMax) yMax = v;
  }

  const pad = (yMax - yMin) * 0.05 || 1;
  return { x, y, yMin: yMin - pad, yMax: yMax + pad };
}
