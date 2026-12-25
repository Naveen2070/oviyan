// Plant monitor: one week of 5-minute samples on a time axis, three series on three y axes.
import { createChart } from "@oviyan/chart";
import { attachHover } from "@oviyan/chart/hover";
import { attachInteraction } from "@oviyan/chart/interact";
import { COLORS, PLANT, formatNumber, solarWeek, weekSummary } from "@oviyan-showcase/shared";
import { FONT, formatIst, samplesIn, setKpi, showing, tooltip } from "./common.js";

const HOUR = 3_600_000;
const grouped = tooltip("grouped");

export function initPlant(root) {
  const week = solarWeek();
  const { t, stepMs } = week;
  const start = t[0];
  const end = t[t.length - 1];

  const summary = weekSummary(week);
  setKpi(root, "peak", formatNumber(summary.peakKw));
  setKpi(root, "peak-at", `at ${formatIst(summary.peakAtMs)} IST`);
  setKpi(root, "energy", formatNumber(summary.energyKwh / 1000, 1));
  setKpi(root, "temp", formatNumber(summary.avgModuleTempC, 1));
  setKpi(root, "capacity", formatNumber(PLANT.capacityKw));

  const chart = createChart(root.querySelector('[data-chart="plant"]'), {
    fontFamily: FONT,
    xAxis: { type: "time", tz: PLANT.tz, minRange: 30 * 60_000 }, // never narrower than 30 minutes
    yAxis: [{ unit: "kW" }, { unit: "W/m²", side: "right" }, { unit: "°C" }],
    colorAxisUnits: true,
    legend: { position: "bottom", layout: "line" }, // toggling is on by default with two or more series
    series: [
      { type: "area", id: "power", name: "AC power", color: COLORS.power, x: t, y: week.power },
      { type: "line", id: "irradiance", name: "Irradiance", color: COLORS.irradiance, x: t, y: week.irradiance, yAxis: 1 },
      { type: "line", id: "temp", name: "Module temperature", color: COLORS.temperature, x: t, y: week.moduleTemp, yAxis: 2 },
    ],
    onViewportChange: (e) => follow(e.min, e.max),
  });

  // Input and tooltip are separate entries, attached to the handle. tooltip: true tells the input
  // layer to wait for a few pixels of movement before panning, so a tap is not a pan.
  let detachInput = attachInteraction(chart, { drag: "pan", slider: true, tooltip: true });
  const detachHover = attachHover(chart, () => ({ tooltip: grouped }));

  // Quick ranges, each ending at the last sample.
  const ranges = { day: 24 * HOUR, days3: 72 * HOUR, week: end - start };
  const rangeButtons = root.querySelectorAll("[data-range]");
  for (const button of rangeButtons) {
    button.addEventListener("click", () => chart.setViewport({ min: end - ranges[button.dataset.range], max: end }));
  }

  // The drag mode: turn the input off and on again with the new setting.
  const dragButtons = root.querySelectorAll("[data-drag]");
  const setDrag = (drag) => {
    detachInput();
    detachInput = attachInteraction(chart, { drag, slider: true, tooltip: true });
    for (const b of dragButtons) b.classList.toggle("is-active", b.dataset.drag === drag);
  };
  for (const b of dragButtons) b.addEventListener("click", () => setDrag(b.dataset.drag));
  dragButtons[0].classList.add("is-active");

  root.querySelector('[data-action="reset"]').addEventListener("click", () => chart.clearViewport());

  // The readout and the active quick range follow the window the chart reports.
  const readout = root.querySelector('[data-readout="plant"]');
  function follow(min, max) {
    const n = samplesIn(min, max, start, stepMs, t.length);
    readout.textContent = `${showing(min, max)} · ${formatNumber(n)} samples`;
    for (const b of rangeButtons) {
      const match = Math.abs(max - min - ranges[b.dataset.range]) <= stepMs && Math.abs(end - max) <= stepMs;
      b.classList.toggle("is-active", match);
    }
  }
  follow(start, end); // the first draw sends no event: it shows the whole week

  return () => {
    detachHover();
    detachInput();
    chart.destroy();
  };
}
