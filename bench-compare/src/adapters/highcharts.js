import Highcharts from "highcharts";
import "highcharts/modules/boost";
import { start } from "../harness.js";
let c;
start({
  name: "Highcharts + Boost",
  create(el, xs, ys, width, height) {
    const data = new Array(xs.length);
    for (let i = 0; i < xs.length; i++) data[i] = [xs[i], ys[i]];
    c = Highcharts.chart(el, {
      chart: { width, height, animation: false, zooming: { type: undefined } },
      title: { text: undefined }, credits: { enabled: false }, legend: { enabled: false }, tooltip: { enabled: false },
      boost: { enabled: true, seriesThreshold: 1, useGPUTranslations: true },
      xAxis: { min: 0, max: xs.length }, yAxis: { title: { text: undefined } },
      plotOptions: { series: { animation: false, enableMouseTracking: false, marker: { enabled: false }, lineWidth: 1, boostThreshold: 1, turboThreshold: 0 } },
      series: [{ type: "line", data, color: "#2C5282" }],
    });
  },
  setWindow(min, max) { c.xAxis[0].setExtremes(min, max, true, false); },
});
