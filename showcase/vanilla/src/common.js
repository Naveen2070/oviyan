// Small helpers the three views share.
import { PLANT, formatNumber } from "@oviyan-showcase/shared";

/** The CSS --font stack. Every chart gets it as fontFamily, so the labels it measures are the ones it draws. */
export const FONT = 'system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';

const istParts = new Intl.DateTimeFormat("en-GB", {
  timeZone: PLANT.tz,
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});

/** An epoch-ms instant as "2026-03-03 14:05" in India time. */
export function formatIst(ms) {
  const p = Object.fromEntries(istParts.formatToParts(ms).map(({ type, value }) => [type, value]));
  return `${p.year}-${p.month}-${p.day} ${p.hour}:${p.minute}`;
}

/**
 * The tooltip options for attachHover. formatY replaces the default text (all ten significant
 * digits of a float) with one decimal and the axis unit.
 */
export const tooltip = (mode) => ({
  mode,
  formatY: (y, series) => `${formatNumber(y, 1)}${series.unit ? ` ${series.unit}` : ""}`,
});

/** "Showing <from> to <to> IST", the line under a chart. */
export const showing = (min, max) => `Showing ${formatIst(min)} to ${formatIst(max)} IST`;

/** A duration as its two largest units, such as "6 h 20 min" or "2 d 4 h". */
export function formatDuration(ms) {
  const s = Math.round(ms / 1000);
  const parts = [
    [Math.floor(s / 86_400), "d"],
    [Math.floor(s / 3600) % 24, "h"],
    [Math.floor(s / 60) % 60, "min"],
    [s % 60, "s"],
  ];
  const first = parts.findIndex(([v]) => v > 0);
  if (first < 0) return "0 s";
  return parts
    .slice(first, first + 2)
    .filter(([v]) => v > 0)
    .map(([v, unit]) => `${v} ${unit}`)
    .join(" ");
}

/** How many samples of an evenly stepped series (n samples from t0, every step ms) lie in [min, max]. */
export function samplesIn(min, max, t0, step, n) {
  const first = Math.max(0, Math.ceil((min - t0) / step));
  const last = Math.min(n - 1, Math.floor((max - t0) / step));
  return Math.max(0, last - first + 1);
}

/** Writes text into the element marked data-kpi="name" inside root. */
export const setKpi = (root, name, text) => (root.querySelector(`[data-kpi="${name}"]`).textContent = text);
