// Six linked charts of 1.4M points (8.4M in all), then one replaces its data: the peak of the wasm memory.
import { createChart, initOviyan } from "../src/index.ts";
import { memoryBytes } from "../src/internal.ts";

const POINTS = 1_400_000;
const CHARTS = 6;
const nextFrame = () => new Promise(requestAnimationFrame);

/** A noisy ramp, deterministic, so every chart has its own shape. */
function series(seed: number) {
  const x = new Float64Array(POINTS);
  const y = new Float32Array(POINTS);
  let s = seed;
  for (let i = 0; i < POINTS; i++) {
    s = (s * 1664525 + 1013904223) >>> 0;
    x[i] = i;
    y[i] = 100 + seed + (s / 4294967296 - 0.5) * 10 + Math.sin(i / 5000) * 30;
  }
  return [{ type: "line" as const, x, y }];
}

const errors: string[] = [];
await initOviyan();
const stage = document.getElementById("stage")!;
const charts = Array.from({ length: CHARTS }, (_, i) => {
  const box = stage.appendChild(document.createElement("div"));
  return createChart(box, {
    series: series(i),
    width: 320,
    height: 180,
    group: "memory",
    mode: "sync",
    onError: (code, message) => void errors.push(`${code} ${message}`),
  });
});
await nextFrame();
await nextFrame();
const drawn = memoryBytes();
charts[0].update({ series: series(99) }); // the old and the new data are alive together for a moment
charts[1].setViewport({ min: 400_000, max: 900_000 });
await nextFrame();
await nextFrame();
// wasm memory never shrinks, so this read is the peak
Object.assign(window, { __memory: { drawn, peak: memoryBytes(), points: POINTS * CHARTS }, __errors: errors, __done: true });
