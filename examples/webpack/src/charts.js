import { createChart } from "@oviyan/chart";

const y = [1, 3, 2, 5];

export function drawCharts() {
  createChart(document.getElementById("line"), { series: [{ type: "line", y, color: "#ff0000" }] });
  createChart(document.getElementById("bar"), {
    series: [{ type: "bar", y, color: "#0000ff" }],
    xAxis: { categories: ["a", "b", "c", "d"] },
  });
}
