import rawData from "../../../docs/baseline-data.json";

export interface ChartResultRow {
  points: number;
  frames: number;
  firstMs: number;
  layoutP50: number;
  layoutP95: number;
  replayP50: number;
  replayP95: number;
}

export interface ViewportRow {
  charts: number;
  points: number;
  tz: boolean;
  frames: number;
  p50: number;
  p95: number;
}

export interface MachineBaseline {
  id: string;
  label: string;
  date: string;
  phone: boolean;
  details: Record<string, string>;
  results: ChartResultRow[];
  viewport: ViewportRow[];
  sizes?: {
    wasmGzip: number;
    jsGzip: number;
    interactJsGzip: number;
  };
}

type RawEntry = {
  spec?: { label?: string; details?: Record<string, string> };
  date?: string;
  chart?: {
    results?: ChartResultRow[];
    viewport?: ViewportRow[];
    phone?: boolean;
    sizes?: {
      wasmGzip: number;
      jsGzip: number;
      interactJsGzip: number;
    };
  };
};

export function getChartBaselines(): MachineBaseline[] {
  const entries = rawData as Record<string, RawEntry>;
  return Object.entries(entries)
    .filter(([, entry]) => entry.chart?.results?.length)
    .map(([id, entry]) => ({
      id,
      label: entry.spec?.label ?? id,
      date: entry.date ?? "",
      phone: Boolean(entry.chart?.phone),
      details: entry.spec?.details ?? {},
      results: entry.chart?.results ?? [],
      viewport: entry.chart?.viewport ?? [],
      sizes: entry.chart?.sizes,
    }));
}

export function formatKiB(bytes: number): string {
  return `${(bytes / 1024).toFixed(1)} KiB`;
}

export function formatPointCount(n: number): string {
  if (n >= 1_000_000) return `${n / 1_000_000}M`;
  if (n >= 1_000) return `${n / 1_000}k`;
  return String(n);
}
