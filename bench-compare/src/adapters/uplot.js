import uPlot from "uplot";
import { start } from "../harness.js";
let u;
start({
  name: "uPlot",
  create(el, xs, ys, width, height) {
    u = new uPlot(
      { width, height, scales: { x: { time: false } }, legend: { show: false }, cursor: { show: false }, series: [{}, { stroke: "#2C5282", width: 1 }] },
      [xs, ys], el);
  },
  setWindow(min, max) { u.setScale("x", { min, max }); },
});
