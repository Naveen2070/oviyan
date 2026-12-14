import type { TooltipOptions } from "@oviyan/react";
import { PLANT, formatNumber } from "@oviyan-showcase/shared";

/** The CSS `--font` stack: the chart measures its labels with the font the page draws them in. */
export const FONT = 'system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';

/** The tooltip, with y values rounded to one decimal and the axis unit (default: 10 significant digits). */
export function tooltip(mode: "grouped" | "solo"): TooltipOptions {
  return { mode, formatY: (y, series) => `${formatNumber(y, 1)} ${series.unit ?? ""}`.trim() };
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const dateTime = new Intl.DateTimeFormat("en-GB", {
  timeZone: PLANT.tz,
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});

/** `2026-03-03 14:05` in India time. */
export function formatTime(utcMs: number): string {
  const p = Object.fromEntries(dateTime.formatToParts(utcMs).map(({ type, value }) => [type, value]));
  return `${p.year}-${p.month}-${p.day} ${p.hour}:${p.minute}`;
}

const UNITS: [number, string][] = [
  [DAY, "d"],
  [HOUR, "h"],
  [MINUTE, "min"],
  [1000, "s"],
];

/** A window length in its two largest units, such as `6 h 20 min`, `2 d 4 h`, `30 min` or `45 s`. */
export function formatDuration(ms: number): string {
  const i = UNITS.findIndex(([size]) => ms >= size);
  if (i < 0 || i === UNITS.length - 1) return `${Math.round(ms / 1000)} s`;
  const [[size, unit], [next, nextUnit]] = [UNITS[i], UNITS[i + 1]];
  const rest = Math.floor((ms % size) / next);
  return `${Math.floor(ms / size)} ${unit}` + (rest ? ` ${rest} ${nextUnit}` : "");
}

/** How many samples of an evenly spaced series (first at `t0`, `n` of them) fall inside `[min, max]`. */
export function samplesIn(min: number, max: number, t0: number, stepMs: number, n: number): number {
  const first = Math.max(0, Math.ceil((min - t0) / stepMs));
  const last = Math.min(n - 1, Math.floor((max - t0) / stepMs));
  return Math.max(0, last - first + 1);
}

/** The readout line under a time chart. */
export function showing(min: number, max: number): string {
  return `Showing ${formatTime(min)} to ${formatTime(max)} IST`;
}
