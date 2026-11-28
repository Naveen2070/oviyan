// The public API in a real browser, including how the bundler finds the .wasm file.
import { createChart } from "../src/index.ts";

const errors: string[] = [];
const onError = (code: number, message: string) => void errors.push(`${code} ${message}`);
const box = (id: string) => document.getElementById(id)!;
const y = [1, 5, 3, 8, 2];

const charts = [
  createChart(box("line"), { series: [{ type: "line", y }], onError }),
  createChart(box("bar"), { series: [{ type: "bar", y }], xAxis: { categories: ["a", "é", "ஒ", "d", "e"] }, onError }),
  createChart(box("auto"), { series: [{ type: "line", y }], onError }),
  createChart(box("titled"), { series: [{ type: "line", y }], onError }),
  createChart(box("two"), {
    series: [
      { type: "line", y: [1, 2, 1, 2] },
      { type: "line", y: [8, 9, 8, 9] },
    ],
    onError,
  }),
];
await Promise.all(charts.map((c) => c.ready));
// let several frames and resize observations run
for (let i = 0; i < 20; i++) await new Promise(requestAnimationFrame);
Object.assign(window, { __errors: errors, __ready: true });
