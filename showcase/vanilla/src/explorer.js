// High-rate explorer: three charts of one million points each, linked by a group so they share one
// x window. main.js loads this module only when the tab is first opened.
import { createChart } from "@oviyan/chart";
import { attachHover } from "@oviyan/chart/hover";
import { attachInteraction } from "@oviyan/chart/interact";
import { COLORS, PLANT, formatNumber, highRate } from "@oviyan-showcase/shared";
import { FONT, formatDuration, samplesIn, setKpi, showing, tooltip } from "./common.js";

const DAY = 86_400_000;
const solo = tooltip("solo");
const STEP = 1000; // one sample a second
const DROPOUTS = [0.18, 0.47, 0.81]; // where highRate puts the three short dropouts, as a share of the samples

export function initExplorer(root) {
  const data = highRate();
  const { t, points } = data;
  const start = t[0];
  const end = t[points - 1];

  const spanDays = formatNumber((end - start) / DAY, 1);
  setKpi(root, "samples", formatNumber(3 * points));
  setKpi(root, "span", spanDays);
  setKpi(root, "span-hint", `${spanDays} days of 1 s data`);

  const channels = [
    { id: "current", name: "DC current", unit: "A", color: COLORS.current, y: data.current },
    { id: "voltage", name: "DC voltage", unit: "V", color: COLORS.voltage, y: data.voltage },
    { id: "temperature", name: "Inverter temperature", unit: "°C", color: COLORS.inverterTemp, y: data.temperature },
  ];
  const cleanups = [];
  const charts = channels.map((c, i) => {
    const last = i === channels.length - 1;
    const chart = createChart(root.querySelector(`[data-chart="${c.id}"]`), {
      fontFamily: FONT,
      group: "explorer", // same group, same window: zooming one zooms all three
      xAxis: { type: "time", tz: PLANT.tz },
      yAxis: [{ unit: c.unit, labelWidth: 48 }], // the same label width on all three charts lines their plots up
      legend: false,
      series: [{ type: "line", id: c.id, name: c.name, color: c.color, x: t, y: c.y }],
      // the charts move together, so one of them is enough to follow the window
      onViewportChange: last ? (e) => follow(e.min, e.max) : undefined,
    });
    cleanups.push(
      attachInteraction(chart, { slider: last, tooltip: true }), // only the bottom chart gets the slider
      attachHover(chart, () => ({ tooltip: solo })),
      () => chart.destroy(),
    );
    return chart;
  });

  // Any member moves the whole group.
  root.querySelector('[data-action="reset"]').addEventListener("click", () => charts[0].clearViewport());
  for (const button of root.querySelectorAll("[data-dropout]")) {
    const at = t[Math.floor(points * DROPOUTS[button.dataset.dropout])];
    const half = 15 * 60_000;
    button.addEventListener("click", () => charts[0].setViewport({ min: at - half, max: at + half }));
  }

  const readout = root.querySelector('[data-readout="explorer"]');
  function follow(min, max) {
    setKpi(root, "window", formatDuration(max - min));
    setKpi(root, "visible", formatNumber(samplesIn(min, max, start, STEP, points)));
    readout.textContent = showing(min, max);
  }
  follow(start, end); // the first draw sends no event: it shows all the data

  return () => cleanups.forEach((fn) => fn());
}
