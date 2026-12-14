import type { TooltipOptions } from "@oviyan/angular";
import { PLANT, formatNumber } from "@oviyan-showcase/shared";

/** The CSS `--font` stack; every chart measures and draws its text with it. */
export const FONT = 'system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';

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

/** An instant as `2026-03-03 14:05`, India time. */
export function formatIst(utcMs: number): string {
  const part: Record<string, string> = {};
  for (const { type, value } of dateTime.formatToParts(utcMs)) part[type] = value;
  return `${part["year"]}-${part["month"]}-${part["day"]} ${part["hour"]}:${part["minute"]}`;
}

/** A duration as its two largest units: `2 d 3 h`, `6 h 20 min`, `45 s`. */
export function formatDuration(ms: number): string {
  if (ms < MINUTE) return `${Math.round(ms / 1000)} s`;
  const units: [number, string][] = [
    [Math.floor(ms / DAY), "d"],
    [Math.floor((ms % DAY) / HOUR), "h"],
    [Math.floor((ms % HOUR) / MINUTE), "min"],
  ];
  const first = units.findIndex(([n]) => n > 0);
  return units
    .slice(first, first + 2)
    .filter(([n]) => n > 0)
    .map(([n, unit]) => `${n} ${unit}`)
    .join(" ");
}

/** How many samples, `step` apart from `start`, lie inside `[min, max]`; clamped to `count`. */
export function samplesIn(min: number, max: number, start: number, step: number, count: number): number {
  const first = Math.max(0, Math.ceil((min - start) / step));
  const last = Math.min(count - 1, Math.floor((max - start) / step));
  return Math.max(0, last - first + 1);
}

/** Tooltip values with one decimal and their axis unit, instead of the raw sample. */
export function tooltip(mode: "grouped" | "solo"): TooltipOptions {
  return { mode, formatY: (y, series) => `${formatNumber(y, 1)} ${series.unit ?? ""}`.trim() };
}
