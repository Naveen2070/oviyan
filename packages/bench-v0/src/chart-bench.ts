// `?engine=chart`: times the public API path, layout (WASM) and replay (canvas) separately.
import { createChart, initOviyan } from "@oviyan/chart";
import { invalidate, recordTimings } from "@oviyan/chart/internal";
import { generateSeries } from "./data";

const FRAMES = 300;
const nextFrame = () => new Promise(requestAnimationFrame);
const durations = (name: string) => performance.getEntriesByName(name).map((e) => e.duration);

function percentile(values: number[], p: number): number {
  const sorted = [...values].sort((a, b) => a - b);
  return Number((sorted[Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length))] ?? 0).toFixed(2));
}

/** Results are read by scripts/record-baseline.mjs from `window.__chartResults`. */
export async function runChartBench(stage: HTMLElement): Promise<void> {
  await initOviyan();
  recordTimings(true);
  const { width, height } = stage.getBoundingClientRect();
  const results = [];
  for (const points of [100_000, 1_000_000, 5_000_000]) {
    const { x, y } = generateSeries(points);
    const box = document.createElement("div");
    stage.replaceChildren(box);
    performance.clearMeasures();
    const start = performance.now();
    const chart = createChart(box, { series: [{ type: "line", x, y }], width, height, mode: "sync" });
    while (performance.getEntriesByName("oviyan:replay").length === 0) await nextFrame();
    const first = performance.getEntriesByName("oviyan:replay")[0];
    const firstMs = Number((first.startTime + first.duration - start).toFixed(1));

    performance.clearMeasures();
    for (let i = 0; i < FRAMES; i++) {
      invalidate(chart); // same data, a fresh layout and replay
      await nextFrame();
    }
    const layout = durations("oviyan:layout");
    const replay = durations("oviyan:replay");
    results.push({
      points,
      frames: replay.length,
      firstMs,
      layoutP50: percentile(layout, 50),
      layoutP95: percentile(layout, 95),
      replayP50: percentile(replay, 50),
      replayP95: percentile(replay, 95),
    });
    chart.destroy();
  }
  console.table(results);
  (window as unknown as { __chartResults: unknown }).__chartResults = results;
}
