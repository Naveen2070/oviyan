// The public API in a real browser, including how the bundler finds the .wasm file.
import { createChart } from "../src/index.ts";
import { attachInteraction } from "../src/interact/index.ts";

const errors: string[] = [];
const onError = (code: number, message: string) => void errors.push(`${code} ${message}`);
const box = (id: string) => document.getElementById(id)!;
const y = [1, 5, 3, 8, 2];
/** Too many long names for any legend's share of the chart, so it scrolls. */
const many = Array.from({ length: 12 }, (_, i) => ({
  type: "line" as const,
  name: `Sensor reading ${i + 1}`,
  y: y.map((v) => v + i),
}));

/** One day of readings, x in epoch milliseconds. */
const day = [0, 6, 12, 18, 24].map((h) => Date.UTC(2026, 0, 1, h));
const timed = { type: "line" as const, x: day, y: [2, 6, 3, 8, 4] };

/** Two days across New York's daylight saving change (2026-03-08). */
const spring = [0, 12, 24, 36, 48].map((h) => Date.UTC(2026, 2, 7, 12 + h));

/** 200 points, to show whole and to show a window of. */
const wave = {
  type: "line" as const,
  x: Array.from({ length: 200 }, (_, i) => i),
  y: Array.from({ length: 200 }, (_, i) => 50 + 40 * Math.sin(i / 12)),
};
const zoomed = createChart(box("wave-zoom"), { series: [wave], viewport: { min: 80, max: 120 }, onError });

const charts = [
  zoomed,
  createChart(box("wave"), { series: [wave], onError }),
  createChart(box("area"), {
    series: [
      { type: "area", name: "Generation", y: [0, 6, 11, 14, 12, 7, 0] },
      { type: "area", name: "Consumption", y: [5, 6, 7, 8, 9, 9, 6] },
    ],
    onError,
  }),
  createChart(box("scatter"), {
    series: [
      { type: "scatter", name: "Array A", x: Array.from({ length: 120 }, (_, i) => (i * 373) % 1000), y: Array.from({ length: 120 }, (_, i) => ((i * 373) % 1000) / 10 + ((i * 37) % 17)) },
      { type: "scatter", name: "Array B", x: Array.from({ length: 120 }, (_, i) => (i * 619) % 1000), y: Array.from({ length: 120 }, (_, i) => ((i * 619) % 1000) / 14 + ((i * 37) % 17)) },
    ],
    onError,
  }),
  createChart(box("candles"), {
    // made-up prices: each row opens where the one before closed
    series: [
      {
        type: "candlestick",
        open: Array.from({ length: 30 }, (_, i) => 100 + 12 * Math.sin((i - 1) / 4)),
        high: Array.from({ length: 30 }, (_, i) => 108 + 12 * Math.sin(i / 4) + (i % 4)),
        low: Array.from({ length: 30 }, (_, i) => 92 + 12 * Math.sin(i / 4) - (i % 3)),
        y: Array.from({ length: 30 }, (_, i) => 100 + 12 * Math.sin(i / 4)),
      },
      { type: "line", y: Array.from({ length: 30 }, () => 100) },
    ],
    onError,
  }),
  createChart(box("heatmap"), {
    // made-up hourly load, one row a day
    series: [{ type: "heatmap", name: "Load", columns: 24, rows: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"], y: Array.from({ length: 168 }, (_, i) => 40 + 35 * Math.sin(((i % 24) - 6) / 4)) }],
    onError,
  }),
  createChart(box("pie"), {
    // made-up supply shares; the two smallest are drawn together as Other
    series: [{ type: "pie", innerRadius: 0.6, names: ["Solar", "Grid", "Wind", "Diesel", "Biogas"], y: [52, 31, 14, 1.5, 1.5] }],
    onError,
  }),
  createChart(box("line"), { series: [{ type: "line", y }], onError }),
  createChart(box("bar"), { series: [{ type: "bar", y }], xAxis: { categories: ["a", "é", "ஒ", "d", "e"] }, onError }),
  createChart(box("bar-value"), { series: [{ type: "bar", x: [0, 1, 4, 5, 9], y: [3, 7, 5, 9, 1] }], xAxis: { type: "value" }, onError }),
  createChart(box("time"), { series: [timed], xAxis: { type: "time" }, onError }),
  createChart(box("time-ist"), { series: [timed], xAxis: { type: "time", offset: () => 19_800_000 }, onError }),
  createChart(box("time-ny"), {
    series: [{ type: "line", x: spring, y: [2, 6, 3, 8, 4] }],
    xAxis: { type: "time", tz: "America/New_York" },
    onError,
  }),
  createChart(box("auto"), { series: [{ type: "line", y }], onError }),
  createChart(box("titled"), { series: [{ type: "line", y }], onError }),
  createChart(box("two"), {
    series: [
      { type: "line", y: [1, 2, 1, 2] },
      { type: "line", y: [8, 9, 8, 9] },
    ],
    onError,
  }),
  createChart(box("axes"), {
    series: [
      { type: "line", y: [220, 238, 225, 240, 228] },
      { type: "line", y: [2, 6, 3, 7, 4], yAxis: 1 },
    ],
    yAxis: [{ unit: "V" }, { unit: "A" }],
    colorAxisUnits: true,
    onError,
  }),
  createChart(box("legend"), { series: many, onError }),
  createChart(box("line-legend"), { series: many, legend: { layout: "line" }, onError }),
  createChart(box("left-legend"), { series: many, legend: { position: "left" }, onError }),
  createChart(box("right-legend"), { series: many, legend: { position: "right" }, onError }),
  createChart(box("no-legend"), { series: many, legend: false, onError }),
];
await Promise.all(charts.map((c) => c.ready));
// let several frames and resize observations run
for (let i = 0; i < 20; i++) await new Promise(requestAnimationFrame);
const live = createChart(box("live"), { series: [wave], onError });
attachInteraction(live);
const barZoom = createChart(box("bar-zoom"), {
  series: [{ type: "bar", x: Array.from({ length: 60 }, (_, i) => i), y: Array.from({ length: 60 }, (_, i) => 20 + ((i * 37) % 61)) }],
  xAxis: { type: "value" },
  onError,
});
attachInteraction(barZoom);
attachInteraction(createChart(box("slid"), { series: [wave], onError }), { slider: true });
// the final chart: bars and a line, zoom, slider, tooltip and legend toggling together
const everything = createChart(box("everything"), {
  series: [
    { type: "bar", name: "Bars", x: Array.from({ length: 60 }, (_, i) => i), y: Array.from({ length: 60 }, (_, i) => 20 + ((i * 37) % 61)) },
    { type: "line", name: "Line", x: Array.from({ length: 60 }, (_, i) => i), y: Array.from({ length: 60 }, (_, i) => 50 + 25 * Math.sin(i / 6)) },
  ],
  xAxis: { type: "value" },
  onError,
});
await everything.ready;
const { attachHover } = await import("../src/hover/index.ts");
attachHover(everything, () => ({ tooltip: {} }));
attachInteraction(everything, { slider: true, tooltip: true });
Object.assign(window, { __create: createChart, __errors: errors, __ready: true, __zoomed: zoomed, __live: live, __barZoom: barZoom });
