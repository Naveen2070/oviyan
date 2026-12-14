// Synthetic sample data for the showcase apps. Everything here is generated from a fixed seed, so
// every run, and every stack (plain JS, React, Angular), draws the same picture. None of it is
// measured data: the apps say "sample data" on screen.

/** A small seeded random number generator (mulberry32): the same seed gives the same numbers. */
export function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The sample plant. Capacity is the nameplate AC power. */
export const PLANT = {
  name: "Sample plant, 1 MW",
  capacityKw: 1000,
  tz: "Asia/Kolkata",
  /** 2026-03-02 00:00 in India (UTC+5:30), as epoch milliseconds. */
  startUtcMs: Date.UTC(2026, 2, 1, 18, 30),
};

/** Series colours, the library palette, so the legend and the page agree. */
export const COLORS = {
  power: "#2C5282",
  irradiance: "#D9621E",
  temperature: "#0A9E86",
  target: "#8C6D00",
  availability: "#8A63F2",
  current: "#2C5282",
  voltage: "#D9621E",
  inverterTemp: "#C4262E",
};

const HOUR = 3_600_000;

/**
 * One week of a solar plant at 5 minute steps: irradiance on the panels (W/m2), module temperature
 * (deg C) and AC power (kW). The shape is a sun curve between 06:00 and 18:00 local time, scaled
 * by a clearness factor for each day and broken up by passing clouds.
 */
export function solarWeek({ days = 7, stepMinutes = 5, seed = 7 } = {}) {
  const random = rng(seed);
  const stepMs = stepMinutes * 60_000;
  const n = Math.floor((days * 24 * HOUR) / stepMs);
  const clear = [0.96, 0.92, 0.55, 0.82, 0.97, 0.68, 0.93];
  const t = new Float64Array(n);
  const irradiance = new Float32Array(n);
  const moduleTemp = new Float32Array(n);
  const power = new Float32Array(n);
  let cloud = 1; // a slow random walk between 0.35 and 1
  for (let i = 0; i < n; i++) {
    const ms = PLANT.startUtcMs + i * stepMs;
    const hour = (i * stepMs) / HOUR % 24;
    const day = Math.floor((i * stepMs) / (24 * HOUR));
    const sun = Math.max(0, Math.sin((Math.PI * (hour - 6)) / 12));
    cloud += (random() - 0.5) * 0.18;
    cloud = Math.min(1, Math.max(0.35, cloud));
    const factor = clear[day % clear.length] * (day % clear.length === 2 || day % clear.length === 5 ? cloud : 0.97 + 0.03 * cloud);
    const g = 1050 * Math.pow(sun, 1.15) * factor;
    const ambient = 24 + 7 * Math.sin((Math.PI * (hour - 9)) / 12);
    const temp = ambient + 0.032 * g;
    const derate = 1 - 0.0038 * (temp - 25);
    t[i] = ms;
    irradiance[i] = g;
    moduleTemp[i] = temp;
    power[i] = Math.max(0, Math.min(PLANT.capacityKw * 0.98, PLANT.capacityKw * 0.86 * (g / 1000) * derate));
  }
  return { t, irradiance, moduleTemp, power, stepMs };
}

/** Numbers for the cards above the week chart, worked out from the samples. */
export function weekSummary(week) {
  const { t, power, moduleTemp, stepMs } = week;
  let peak = 0;
  let peakAt = t[0];
  let kwh = 0;
  let tempSum = 0;
  let tempN = 0;
  for (let i = 0; i < power.length; i++) {
    kwh += (power[i] * stepMs) / HOUR;
    if (power[i] > peak) {
      peak = power[i];
      peakAt = t[i];
    }
    if (power[i] > 0) {
      tempSum += moduleTemp[i];
      tempN++;
    }
  }
  return { peakKw: peak, peakAtMs: peakAt, energyKwh: kwh, avgModuleTempC: tempN ? tempSum / tempN : 0 };
}

/** The twelve months of a year, for the report. */
export const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/**
 * A year of monthly energy for the sample plant: generation and target in MWh, and availability in
 * percent. Peak sun hours per day fall in the monsoon (June to September).
 */
export function monthlyReport({ seed = 11 } = {}) {
  const random = rng(seed);
  const sunHours = [5.6, 6.2, 6.6, 6.7, 6.5, 4.8, 4.2, 4.3, 5.0, 5.3, 5.1, 5.2];
  const days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  const generation = [];
  const target = [];
  const availability = [];
  for (let m = 0; m < 12; m++) {
    const base = (PLANT.capacityKw * sunHours[m] * days[m]) / 1000; // MWh at performance ratio 1
    target.push(Math.round(base * 0.82 * 10) / 10);
    generation.push(Math.round(base * (0.76 + random() * 0.1) * 10) / 10);
    availability.push(Math.round((97 + random() * 2.9) * 10) / 10);
  }
  return { months: MONTHS, generation, target, availability };
}

/** Totals for the report cards. */
export function reportSummary(report) {
  const sum = (a) => a.reduce((s, v) => s + v, 0);
  const generation = sum(report.generation);
  const target = sum(report.target);
  return {
    generationMwh: generation,
    targetMwh: target,
    vsTargetPercent: ((generation - target) / target) * 100,
    avgAvailabilityPercent: sum(report.availability) / report.availability.length,
  };
}

/**
 * High rate channels of one inverter string, one sample a second: DC current (A), DC voltage (V)
 * and inverter temperature (deg C). Three series of one million points each by default.
 */
export function highRate({ points = 1_000_000, seed = 23 } = {}) {
  const random = rng(seed);
  const t = new Float64Array(points);
  const current = new Float32Array(points);
  const voltage = new Float32Array(points);
  const temperature = new Float32Array(points);
  let wobble = 0;
  for (let i = 0; i < points; i++) {
    const hour = (i / 3600) % 24;
    const sun = Math.max(0, Math.sin((Math.PI * (hour - 6)) / 12));
    wobble = wobble * 0.98 + (random() - 0.5) * 0.6;
    t[i] = PLANT.startUtcMs + i * 1000;
    current[i] = 9.5 * sun + wobble * sun + (random() - 0.5) * 0.05;
    voltage[i] = 640 - 18 * sun + (random() - 0.5) * 1.2;
    temperature[i] = 31 + 22 * sun + wobble * 0.5;
  }
  // a few short dropouts, so there is something to find by zooming
  for (const at of [Math.floor(points * 0.18), Math.floor(points * 0.47), Math.floor(points * 0.81)]) {
    for (let k = 0; k < 40; k++) current[at + k] = 0.2;
  }
  return { t, current, voltage, temperature, points };
}

/** A number with a thousands separator, for the cards. */
export function formatNumber(value, digits = 0) {
  return new Intl.NumberFormat("en-IN", { maximumFractionDigits: digits, minimumFractionDigits: digits }).format(value);
}
