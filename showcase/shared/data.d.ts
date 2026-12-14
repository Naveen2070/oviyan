export function rng(seed: number): () => number;

export const PLANT: { readonly name: string; readonly capacityKw: number; readonly tz: string; readonly startUtcMs: number };
export const COLORS: {
  readonly power: string;
  readonly irradiance: string;
  readonly temperature: string;
  readonly target: string;
  readonly availability: string;
  readonly current: string;
  readonly voltage: string;
  readonly inverterTemp: string;
};

export interface SolarWeek {
  t: Float64Array;
  irradiance: Float32Array;
  moduleTemp: Float32Array;
  power: Float32Array;
  stepMs: number;
}
export function solarWeek(options?: { days?: number; stepMinutes?: number; seed?: number }): SolarWeek;
export function weekSummary(week: SolarWeek): { peakKw: number; peakAtMs: number; energyKwh: number; avgModuleTempC: number };

export const MONTHS: readonly string[];
export interface MonthlyReport {
  months: readonly string[];
  generation: number[];
  target: number[];
  availability: number[];
}
export function monthlyReport(options?: { seed?: number }): MonthlyReport;
export function reportSummary(report: MonthlyReport): {
  generationMwh: number;
  targetMwh: number;
  vsTargetPercent: number;
  avgAvailabilityPercent: number;
};

export interface HighRate {
  t: Float64Array;
  current: Float32Array;
  voltage: Float32Array;
  temperature: Float32Array;
  points: number;
}
export function highRate(options?: { points?: number; seed?: number }): HighRate;

export function formatNumber(value: number, digits?: number): string;
