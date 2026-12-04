// `?engine=chart`: times the public API path, layout (WASM) and replay (canvas) separately.
import { createChart, initOviyan } from "@oviyan/chart";
import { invalidate, recordTimings } from "@oviyan/chart/internal";
import { generateSeries } from "./data";

const FRAMES = 300;
const START = Date.UTC(2026, 0, 1);
const nextFrame = () => new Promise(requestAnimationFrame);
const durations = (name: string) => performance.getEntriesByName(name).map((e) => e.duration);

function percentile(values: number[], p: number): number {
  const sorted = [...values].sort((a, b) => a - b);
  return Number((sorted[Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length))] ?? 0).toFixed(2));
}

/**
 * The JS time of one frame of a moving window: from the start of the first chart's layout to the end
 * of the last chart's replay. (`oviyan:viewport` starts at the `setViewport` call, so it also counts the
 * wait for the frame, which is always about 16 ms.) `charts` of them are linked; `tz` puts a time axis with a zone on each.
 */
async function runViewportCase(stage: HTMLElement, charts: number, points: number, tz: boolean) {
  const { x, y } = generateSeries(points);
  const times = tz ? Float64Array.from(x, (v) => START + v * 1000) : x;
  const { width, height } = stage.getBoundingClientRect();
  const boxes = Array.from({ length: charts }, () => document.createElement("div"));
  stage.replaceChildren(...boxes);
  const handles = boxes.map((box) =>
    createChart(box, {
      series: [{ type: "line", x: times, y }],
      xAxis: tz ? { type: "time", tz: "Asia/Kolkata" } : undefined,
      group: charts > 1 ? "bench" : undefined,
      width: width / Math.min(charts, 3),
      height: height / Math.ceil(charts / 3),
      mode: "sync",
    }),
  );
  await nextFrame();
  await nextFrame(); // the first draws copy the data and build the pyramids: not part of the frame
  const extent = times[points - 1] - times[0];
  const span = extent / 10;
  const frames: number[] = [];
  for (let i = 0; i < FRAMES; i++) {
    performance.clearMeasures();
    const min = times[0] + (extent - span) * (i / (FRAMES - 1));
    handles[0].setViewport({ min, max: min + span });
    await nextFrame(); // registered after the charts' own frame callbacks, so it runs after their replays
    const layouts = performance.getEntriesByName("oviyan:layout");
    const replays = performance.getEntriesByName("oviyan:replay");
    if (replays.length === 0) continue;
    frames.push(Math.max(...replays.map((e) => e.startTime + e.duration)) - Math.min(...layouts.map((e) => e.startTime)));
  }
  for (const h of handles) h.destroy();
  return { charts, points, tz, frames: frames.length, p50: percentile(frames, 50), p95: percentile(frames, 95) };
}

/**
 * The JS time of one frame of a bar chart on a value axis, as `runViewportCase` times a line: with every
 * bar in view (all `bars` are drawn: the worst frame) and with a window one tenth of the extent sliding
 * across them through `setViewport`. `withLine` adds one line series over the same x, drawn through the mixed path.
 */
async function runBarCase(stage: HTMLElement, bars: number, withLine = false) {
  const x = Float64Array.from({ length: bars }, (_, i) => i);
  const y = Float32Array.from({ length: bars }, (_, i) => 20 + ((i * 37) % 61));
  const { width, height } = stage.getBoundingClientRect();
  const box = document.createElement("div");
  stage.replaceChildren(box);
  const chart = createChart(box, { series: [{ type: "bar", x, y }, ...(withLine ? [{ type: "line" as const, x, y: y.map((v) => v * 0.8) }] : [])], xAxis: { type: "value" }, width, height, mode: "sync" });
  await nextFrame();
  await nextFrame(); // the first draw copies the data: not part of the frame
  const frameTimes = async (step: (i: number) => void) => {
    const frames: number[] = [];
    for (let i = 0; i < FRAMES; i++) {
      performance.clearMeasures();
      step(i);
      await nextFrame();
      const layouts = performance.getEntriesByName("oviyan:layout");
      const replays = performance.getEntriesByName("oviyan:replay");
      if (replays.length === 0) continue;
      frames.push(Math.max(...replays.map((e) => e.startTime + e.duration)) - Math.min(...layouts.map((e) => e.startTime)));
    }
    return frames;
  };
  const whole = await frameTimes(() => invalidate(chart));
  const span = bars / 10;
  const slid = await frameTimes((i) => {
    const min = (bars - span) * (i / (FRAMES - 1));
    chart.setViewport({ min, max: min + span });
  });
  chart.destroy();
  return [
    { bars, view: withLine ? "bars + line, all in view" : "all bars", frames: whole.length, p50: percentile(whole, 50), p95: percentile(whole, 95) },
    { bars, view: withLine ? "bars + line, one tenth" : "one tenth", frames: slid.length, p50: percentile(slid, 50), p95: percentile(slid, 95) },
  ];
}

/** Results are read by scripts/record-baseline.mjs from `window.__chartResults`, `__viewportResults` and `__barResults`. */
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
  // the frame budget: one chart at three sizes, six linked charts at two, each without and with a zone
  const viewport = [];
  for (const [charts, points] of [[1, 100_000], [1, 1_000_000], [1, 5_000_000], [6, 100_000], [6, 1_000_000]]) {
    for (const tz of [false, true]) viewport.push(await runViewportCase(stage, charts, points, tz));
  }
  console.table(viewport);
  const barRows = [];
  for (const bars of [1_000, 10_000, 100_000]) barRows.push(...(await runBarCase(stage, bars)));
  barRows.push(...(await runBarCase(stage, 10_000, true)));
  console.table(barRows);
  Object.assign(window, { __viewportResults: viewport, __barResults: barRows, __chartResults: results });
}
