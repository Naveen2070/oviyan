// Sample data shared by the two demo pages.
export const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

export const randomValues = (): number[] => months.map(() => 10 + Math.round(Math.random() * 90));

// Constants, so the components never copy them into the engine again.
const base = [1, 5, 3, 8, 2];

/** Bars at uneven x on a value axis: the gaps between bars follow the gaps in x. */
export const unevenBars = [{ type: "bar" as const, x: [0, 1, 4, 5, 9], y: [3, 7, 5, 9, 1] }];
export const valueAxis = { type: "value" as const };

/** Sixty bars on a value axis: enough to zoom (the narrowest window is five bar spacings). */
export const zoomBars = [
  { type: "bar" as const, x: Array.from({ length: 60 }, (_, i) => i), y: Array.from({ length: 60 }, (_, i) => 20 + ((i * 37) % 61)) },
];

/** Sixty bars with a line over them on a value axis: a mixed chart to zoom and pan. */
export const zoomMixed = [
  { type: "bar" as const, name: "Bars", x: Array.from({ length: 60 }, (_, i) => i), y: Array.from({ length: 60 }, (_, i) => 20 + ((i * 37) % 61)) },
  { type: "line" as const, name: "Line", x: Array.from({ length: 60 }, (_, i) => i), y: Array.from({ length: 60 }, (_, i) => 50 + 25 * Math.sin(i / 6)) },
];

/** Tooltip settings for the hover demos; constants, so the components never see a new object. */
export const hoverTip = {};
export const soloTip = { mode: "solo" as const };

/** Several line series: one per step 2a-2c page section. */
export const two = [
  { type: "line" as const, name: "Inlet", y: [1, 2, 1, 2, 1] },
  { type: "line" as const, name: "Outlet", y: [8, 9, 8, 9, 8] },
];

/** Two y axes, one per unit, with the series coloured by axis. */
export const volts = [
  { type: "line" as const, name: "Voltage", y: [220, 238, 225, 240, 228] },
  { type: "line" as const, name: "Current", y: [2, 6, 3, 7, 4], yAxis: 1 },
];
export const unitAxes = [{ unit: "V" }, { unit: "A" }];

/** Twelve long names, too many for any legend's share, so the legend scrolls. */
export const many = Array.from({ length: 12 }, (_, i) => ({
  type: "line" as const,
  name: `Sensor reading ${i + 1}`,
  y: base.map((v) => v + i),
}));
/** Series keys hidden at the start: the second series has no id, so its key is "#1". */
export const startHidden = ["#1"];
export const lineLegend = { layout: "line" as const };
export const rightLegend = { position: "right" as const };

/** One day of readings, x in epoch milliseconds (2026-01-01, UTC). */
export const day = [0, 6, 12, 18, 24].map((h) => Date.UTC(2026, 0, 1, h));
export const timed = [{ type: "line" as const, x: day, y: [2, 6, 3, 8, 4] }];
export const utcAxis = { type: "time" as const };
/** India Standard Time, +5.5 h, given as an offset callback. */
export const istAxis = { type: "time" as const, offset: () => 19_800_000 };

/** Two days across New York's daylight saving change (2026-03-08), in New York time. */
export const spring = [{ type: "line" as const, x: [0, 12, 24, 36, 48].map((h) => Date.UTC(2026, 2, 7, 12 + h)), y: [2, 6, 3, 8, 4] }];
export const nyAxis = { type: "time" as const, tz: "America/New_York" };

/** 200 points to zoom into, and the window the demo buttons ask for. */
export const wave = [
  {
    type: "line" as const,
    x: Array.from({ length: 200 }, (_, i) => i),
    y: Array.from({ length: 200 }, (_, i) => 50 + 40 * Math.sin(i / 12)),
  },
];
export const middle = { min: 80, max: 120 };

/** Revenue bars with a trend line on a right axis in percent. */
export const quarters = ["Q1", "Q2", "Q3", "Q4"];
export const revenue = [
  { type: "bar" as const, name: "Revenue", y: [30, 45, 38, 52] },
  { type: "line" as const, name: "Trend", y: [1.2, 1.5, 1.4, 1.9], yAxis: 1 },
];
export const revenueAxes = [{ unit: "USD k" }, { unit: "%", side: "right" as const }];
export const quarterAxis = { categories: quarters };

/** Two bar series compared, side by side. */
export const years = [
  { type: "bar" as const, name: "2025", y: [30, 45, 38, 52] },
  { type: "bar" as const, name: "2026", y: [36, 41, 47, 60] },
];

/** Thirty days of made-up prices with their five-day mean. */
const closes = Array.from({ length: 30 }, (_, i) => Math.round((100 + 12 * Math.sin(i / 4) + ((i * 37) % 11)) * 10) / 10);
const opens = closes.map((c, i) => (i ? closes[i - 1]! : c - 2));
export const prices = [
  {
    type: "candlestick" as const,
    name: "Price",
    open: opens,
    high: closes.map((c, i) => Math.max(c, opens[i]!) + 1 + ((i * 7) % 4)),
    low: closes.map((c, i) => Math.min(c, opens[i]!) - 1 - ((i * 5) % 4)),
    y: closes,
  },
  { type: "line" as const, name: "5-day mean", y: closes.map((_, i) => closes.slice(Math.max(i - 4, 0), i + 1).reduce((a, b) => a + b, 0) / Math.min(i + 1, 5)) },
];

/** A week of made-up hourly load, one row a day. */
export const load = [
  {
    type: "heatmap" as const,
    name: "Load",
    columns: 24,
    rows: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    y: Array.from({ length: 168 }, (_, i) => Math.round((40 + 35 * Math.sin(((i % 24) - 6) / 4)) * (i < 120 ? 1 : 0.6))),
  },
];

/** Made-up supply shares; the two smallest are drawn together as Other. */
export const supply = [
  { type: "pie" as const, name: "Supply", innerRadius: 0.6, names: ["Solar", "Grid", "Wind", "Diesel", "Biogas"], y: [52, 31, 14, 1.5, 1.5] },
];

/** Two filled areas on one value scale: the fill is see-through, so the one behind still shows. */
export const areas = [
  { type: "area" as const, name: "Generation", y: [0, 6, 11, 14, 12, 7, 0] },
  { type: "area" as const, name: "Consumption", y: [5, 6, 7, 8, 9, 9, 6] },
];

/** Two clouds of dots, x in no order: output against irradiance, with made-up values. */
const cloud = (gain: number, seed: number) => {
  const x = Array.from({ length: 120 }, (_, i) => (i * seed) % 1000);
  return { x, y: x.map((v, i) => Math.round((gain * v) / 10 + ((i * 37) % 17))) };
};
export const dotClouds = [
  { type: "scatter" as const, name: "Array A", ...cloud(1, 373) },
  { type: "scatter" as const, name: "Array B", ...cloud(0.7, 619) },
];
