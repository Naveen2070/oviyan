import { createChart, initOviyan } from "/oviyan/index.js";
import { start } from "../harness.js";
let c;
start({
  name: "Oviyan",
  async init() { await initOviyan(); },
  async create(el, xs, ys, width, height) {
    c = await createChart(el, { mode: "async", width, height, legend: false, series: [{ type: "line", x: xs, y: ys, color: "#2C5282" }] });
  },
  setWindow(min, max) { c.setViewport({ min, max }); },
});
