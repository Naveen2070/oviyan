// Deterministic sample generators (matching showcase/shared/data.js) for live docs & hero demos.

export function createRng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export const OVIYAN_COLORS = {
  power: "#2C5282",
  irradiance: "#D9621E",
  temperature: "#0A9E86",
  target: "#8C6D00",
  availability: "#8A63F2",
  alert: "#C4262E",
} as const;

export interface SolarWeekData {
  t: Float64Array;
  power: Float32Array;
  irradiance: Float32Array;
  moduleTemp: Float32Array;
  stepMs: number;
}

const HOUR = 3_600_000;
const START_UTC_MS = Date.UTC(2026, 2, 1, 18, 30);

export function generateSolarWeek(days = 7, stepMinutes = 5, seed = 7): SolarWeekData {
  const random = createRng(seed);
  const stepMs = stepMinutes * 60_000;
  const n = Math.floor((days * 24 * HOUR) / stepMs);
  const clear = [0.96, 0.92, 0.55, 0.82, 0.97, 0.68, 0.93];
  const t = new Float64Array(n);
  const irradiance = new Float32Array(n);
  const moduleTemp = new Float32Array(n);
  const power = new Float32Array(n);
  let cloud = 1;

  for (let i = 0; i < n; i++) {
    const ms = START_UTC_MS + i * stepMs;
    const hour = ((i * stepMs) / HOUR) % 24;
    const day = Math.floor((i * stepMs) / (24 * HOUR));
    const sun = Math.max(0, Math.sin((Math.PI * (hour - 6)) / 12));
    cloud += (random() - 0.5) * 0.18;
    cloud = Math.min(1, Math.max(0.35, cloud));
    const dayIndex = day % clear.length;
    const factor = clear[dayIndex] * (dayIndex === 2 || dayIndex === 5 ? cloud : 0.97 + 0.03 * cloud);
    const g = 1050 * Math.pow(sun, 1.15) * factor;
    const ambient = 24 + 7 * Math.sin((Math.PI * (hour - 9)) / 12);
    const temp = ambient + 0.032 * g;
    const derate = 1 - 0.0038 * (temp - 25);

    t[i] = ms;
    irradiance[i] = g;
    moduleTemp[i] = temp;
    power[i] = Math.max(0, Math.min(980, 860 * (g / 1000) * derate));
  }

  return { t, power, irradiance, moduleTemp, stepMs };
}

export interface HighRateData {
  x: Float64Array;
  signal: Float32Array;
  envelope: Float32Array;
}

/** Deterministic high-rate sensor waveform up to 1,000,000 points for the interactive hero. */
export function generateHighRateWave(count: number, seed = 42): HighRateData {
  const random = createRng(seed);
  const x = new Float64Array(count);
  const signal = new Float32Array(count);
  const envelope = new Float32Array(count);

  const startMs = Date.UTC(2026, 5, 1, 0, 0, 0);
  const stepMs = 10; // 100 Hz
  let drift = 0;

  for (let i = 0; i < count; i++) {
    const t = i / count;
    drift += (random() - 0.5) * 0.04;
    drift *= 0.998;
    const carrier = Math.sin(t * Math.PI * 36) * 28 + Math.cos(t * Math.PI * 190) * 11;
    const burst = Math.exp(-Math.pow((t - 0.34) * 18, 2)) * Math.sin(t * 2400) * 42;
    const spike = i === Math.floor(count * 0.68) ? 58 : i === Math.floor(count * 0.68) + 1 ? -46 : 0;
    const base = 120 + drift * 35 + Math.sin(t * Math.PI * 6) * 18;

    x[i] = startMs + i * stepMs;
    signal[i] = base + carrier + burst + spike + (random() - 0.5) * 6;
    envelope[i] = base + Math.abs(carrier) * 0.65 + 22;
  }

  return { x, signal, envelope };
}

export function generateMonthlyEnergy() {
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const random = createRng(11);
  const sunHours = [5.6, 6.2, 6.6, 6.7, 6.5, 4.8, 4.2, 4.3, 5.0, 5.3, 5.1, 5.2];
  const days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  const generation: number[] = [];
  const target: number[] = [];
  const availability: number[] = [];

  for (let m = 0; m < 12; m++) {
    const base = (1000 * sunHours[m] * days[m]) / 1000;
    target.push(Math.round(base * 0.82 * 10) / 10);
    generation.push(Math.round(base * (0.76 + random() * 0.1) * 10) / 10);
    availability.push(Math.round((97 + random() * 2.9) * 10) / 10);
  }

  return { months, generation, target, availability };
}
