import { Chart, LineController, LineElement, PointElement, LinearScale, Decimation } from "chart.js";
import { start } from "../harness.js";
Chart.register(LineController, LineElement, PointElement, LinearScale, Decimation);
let c;
start({
  name: "Chart.js",
  create(el, xs, ys, width, height) {
    const data = new Array(xs.length);
    for (let i = 0; i < xs.length; i++) data[i] = { x: xs[i], y: ys[i] };
    const canvas = document.createElement("canvas");
    canvas.width = width; canvas.height = height;
    el.appendChild(canvas);
    c = new Chart(canvas, {
      type: "line",
      data: { datasets: [{ data, parsing: false, normalized: true, pointRadius: 0, borderWidth: 1, borderColor: "#2C5282" }] },
      options: {
        animation: false, responsive: false, events: [],
        scales: { x: { type: "linear", min: 0, max: xs.length }, y: { type: "linear" } },
        plugins: { legend: { display: false }, tooltip: { enabled: false }, decimation: { enabled: true, algorithm: "min-max" } },
      },
    });
  },
  setWindow(min, max) { c.options.scales.x.min = min; c.options.scales.x.max = max; c.update("none"); },
});
