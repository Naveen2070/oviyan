// Energy report: bars and a line on a category axis, with the hidden series kept by the app.
import { createChart } from "@oviyan/chart";
import { attachHover } from "@oviyan/chart/hover";
import { COLORS, MONTHS, formatNumber, monthlyReport, reportSummary } from "@oviyan-showcase/shared";
import { FONT, setKpi, tooltip } from "./common.js";

const grouped = tooltip("grouped");
const signed = (v) => (v > 0 ? "+" : "") + formatNumber(v, 1);

export function initReport(root) {
  const report = monthlyReport();

  const summary = reportSummary(report);
  setKpi(root, "generation", formatNumber(summary.generationMwh, 1));
  setKpi(root, "target", formatNumber(summary.targetMwh));
  setKpi(root, "vs", signed(summary.vsTargetPercent));
  setKpi(root, "availability", formatNumber(summary.avgAvailabilityPercent, 1));
  root.querySelector('[data-kpi-tone="vs"]').classList.add(summary.vsTargetPercent >= 0 ? "is-good" : "is-bad");

  // The table, built from the same arrays as the chart.
  root.querySelector('[data-table="report"]').replaceChildren(
    ...MONTHS.map((month, i) => {
      const diff = report.generation[i] - report.target[i];
      const row = document.createElement("tr");
      const cells = [
        [month, ""],
        [formatNumber(report.generation[i], 1), "num"],
        [formatNumber(report.target[i], 1), "num"],
        [signed(diff), `num ${diff >= 0 ? "is-good" : "is-bad"}`],
        [formatNumber(report.availability[i], 1), "num"],
      ];
      for (const [text, className] of cells) {
        const td = row.insertCell();
        td.textContent = text;
        td.className = className;
      }
      return row;
    }),
  );

  // Controlled visibility: the app owns the hidden set. A legend click only reports the set it
  // wants (onHiddenSeriesChange); the app applies it with update({ hiddenSeries }).
  let hidden = [];
  const checks = [...root.querySelectorAll("input[data-series]")];
  const setHidden = (keys) => {
    hidden = keys;
    chart.update({ hiddenSeries: hidden });
    syncChecks();
  };
  const syncChecks = () => {
    for (const c of checks) {
      c.checked = !hidden.includes(c.dataset.series);
      // like the legend, a viewer cannot hide the last shown series
      c.disabled = c.checked && hidden.length === checks.length - 1;
    }
  };

  const chart = createChart(root.querySelector('[data-chart="report"]'), {
    fontFamily: FONT,
    xAxis: { categories: [...MONTHS] },
    yAxis: [{ unit: "MWh" }, { unit: "%", side: "right", min: 90, max: 100 }],
    colorAxisUnits: true,
    legend: { position: "bottom" },
    hiddenSeries: hidden,
    onHiddenSeriesChange: setHidden,
    series: [
      { type: "bar", id: "generation", name: "Generation", color: COLORS.power, y: report.generation },
      { type: "bar", id: "target", name: "Target", color: COLORS.target, y: report.target },
      { type: "line", id: "availability", name: "Availability", color: COLORS.availability, y: report.availability, yAxis: 1 },
    ],
  });
  const detachHover = attachHover(chart, () => ({ tooltip: grouped }));

  for (const c of checks) {
    c.addEventListener("change", () =>
      setHidden(c.checked ? hidden.filter((k) => k !== c.dataset.series) : [...hidden, c.dataset.series]),
    );
  }
  syncChecks();

  return () => {
    detachHover();
    chart.destroy();
  };
}
