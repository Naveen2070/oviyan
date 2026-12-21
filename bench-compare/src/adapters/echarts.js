import * as echarts from "echarts/core";
import { LineChart } from "echarts/charts";
import { GridComponent, DataZoomInsideComponent } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";
import { start } from "../harness.js";
echarts.use([LineChart, GridComponent, DataZoomInsideComponent, CanvasRenderer]);
let c;
start({
  name: "ECharts",
  create(el, xs, ys, width, height) {
    const data = new Array(xs.length);
    for (let i = 0; i < xs.length; i++) data[i] = [xs[i], ys[i]];
    c = echarts.init(el, null, { renderer: "canvas", width, height });
    c.setOption({
      animation: false,
      grid: { left: 50, right: 10, top: 10, bottom: 30 },
      xAxis: { type: "value", min: "dataMin", max: "dataMax" },
      yAxis: { type: "value", scale: true },
      dataZoom: [{ type: "inside", xAxisIndex: 0, filterMode: "filter", zoomLock: true }],
      series: [{ type: "line", data, showSymbol: false, sampling: "lttb", lineStyle: { width: 1, color: "#2C5282" }, large: true, silent: true }],
    });
  },
  setWindow(min, max) { c.dispatchAction({ type: "dataZoom", startValue: min, endValue: max }); },
});
