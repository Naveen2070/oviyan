// The only file that touches WASM.
import init, { initSync, version, WasmChart } from "./wasm/oviyan_ffi.js";
import { encodeLabels, type LegendItem, type RegularX } from "./options.ts";

const KINDS = ["line", "bar", "area", "scatter", "candlestick", "heatmap", "pie"] as const;

/** Must equal `WASM_API_VERSION` in crates/oviyan-ffi/src/engine.rs. */
export const WASM_API_VERSION = 15;

let memory: WebAssembly.Memory | null = null;
let pending: Promise<void> | null = null;
const waiting = new Set<() => void>();

function adopt(loaded: WebAssembly.Memory): void {
  const found = version();
  if (found !== WASM_API_VERSION) {
    throw new Error(`oviyan: the WASM module has API version ${found}, this package needs ${WASM_API_VERSION}`);
  }
  memory = loaded;
  waiting.forEach((callback) => callback());
  waiting.clear();
}

/** Runs `callback` once, when a load (a first try or a retry) succeeds. Returns a cancel. */
export function whenLoaded(callback: () => void): () => void {
  waiting.add(callback);
  return () => void waiting.delete(callback);
}

/** A module that only a SIMD-capable engine accepts: `i8x16.splat` then `i8x16.popcnt`. */
const SIMD_PROBE = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]);

/** The scalar file, or with `wasmUrl` the file the caller named. The SIMD file is tried first where the browser runs it, and any failure to load it falls back to the scalar one. */
async function load(wasmUrl?: string | URL) {
  if (!wasmUrl && WebAssembly.validate(SIMD_PROBE)) {
    try {
      return await init({ module_or_path: new URL("./wasm/oviyan_ffi_bg.simd.wasm", import.meta.url) });
    } catch {
      // the file is missing or refused: the scalar one below is the same engine
    }
  }
  return init({ module_or_path: wasmUrl ?? new URL("./wasm/oviyan_ffi_bg.wasm", import.meta.url) });
}

/** Loads the engine once; every caller shares the same promise. A failed load can be retried. */
export function initOviyan(options?: { wasmUrl?: string | URL }): Promise<void> {
  if (memory) return Promise.resolve();
  pending ??= load(options?.wasmUrl)
    .then((out) => adopt(out.memory))
    .catch((error: unknown) => {
      pending = null;
      throw error;
    });
  return pending;
}

/** Synchronous load from bytes, for tests. */
export function initFromBytes(bytes: BufferSource): void {
  adopt(initSync({ module: bytes }).memory);
}

export const isReady = (): boolean => memory !== null;

export const memoryBytes = (): number => memory?.buffer.byteLength ?? 0;

export interface BuildData {
  /** In the order of the blob's series records. */
  series: {
    x: Float64Array | RegularX;
    y: Float32Array;
    candles?: { open: Float32Array; high: Float32Array; low: Float32Array };
    /** y is then the grid; a NaN `min` or `max` is the data's. */
    heat?: {
      columns: number;
      x0: number;
      dx: number;
      y0: number;
      dy: number;
      diverging: boolean;
      min: number;
      max: number;
      center: number;
      rowNames?: { joined: string; offsets: Uint32Array };
    };
    /** y is then the values and `labels` the slice names. */
    pie?: { inner: number };
  }[];
  labels?: { joined: string; offsets: Uint32Array };
  blob: Uint8Array;
  /** Time axis host callbacks, already guarded: a throw never reaches the engine. */
  offset?: (utcMs: number) => number;
  formatTick?: (utcMs: number, tierCode: number) => string | undefined;
}

/** The room a legend takes, in CSS pixels: its box, the scrolling area and the content. */
export interface LegendBox {
  width: number;
  height: number;
  viewWidth: number;
  viewHeight: number;
  contentWidth: number;
  contentHeight: number;
}

/** What the engine knows of a legend item: the series id is the chart's. */
export type BridgeItem = Omit<LegendItem, "id">;

/** The cell of one legend item in the legend list's frame, in CSS pixels (the scroll offset does not move it). */
export interface LegendRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Where the last line build put its plot and which data ranges it showed, in CSS pixels and data units. */
export interface View {
  plot: { left: number; top: number; width: number; height: number };
  x: { min: number; max: number };
  y: { min: number; max: number }[];
}

export interface Built {
  code: number;
  bytes: Uint8Array | null;
  /** The width a chart leaves for its plot (also when only the height leaves no room), else 0. */
  plotWidth: number;
  /** Null for a failed or zero-size build. */
  view: View | null;
  /** The legend's place and its display list, or null without one. */
  legend: { box: LegendBox; bytes: Uint8Array; rects: LegendRect[] } | null;
  /** One per series, with or without a legend; the chart adds each `id`. */
  items: BridgeItem[];
}

/** The pointer's hits (for a pie slice, `open` is its share): the overlay display list (null for none), `hits` at stride 10 (series, index, x, y, px, py, then open, high, low and rows, NaN unless a candle) and the position in it of the nearest, or -1. */
export interface HitResult {
  overlay: Uint8Array | null;
  hits: Float64Array;
  nearest: number;
}

const NO_LABELS = new Uint32Array(1);

/** The step when every x is exactly `x[0] + i * step` (bit for bit, as the engine computes it), else 0. Such a series is sent without x. */
export function step(x: Float64Array): number {
  const dx = x[1]! - x[0]!;
  if (!(dx > 0 && dx < Infinity)) return 0;
  for (let i = 1; i < x.length; i++) if (x[i] !== x[0]! + i * dx) return 0;
  return dx;
}

/** One chart inside the engine. */
export class Bridge {
  #chart: WasmChart;
  /** The items of the current data and hidden set, once a build has read them. */
  #items: BridgeItem[] | null = null;
  /** The last hidden mask sent (bit i hides series i); the engine starts with none. */
  #mask = 0;

  /** The last hidden slice names sent; the engine starts with none. */
  #slices = "[]";

  constructor(measure: (text: string, size: number) => number) {
    this.#chart = new WasmChart();
    this.#chart.set_measure(measure);
  }

  /** Copies options and data into the engine. 0, or an error code. */
  setData({ series, labels, blob, offset, formatTick }: BuildData): number {
    this.#items = null;
    this.#chart.set_offset(offset);
    this.#chart.set_format_tick(formatTick);
    const code = this.#chart.set_options(blob);
    if (code) return code;
    this.#chart.clear_series();
    for (const { x, y, candles, heat, pie } of series) {
      if (!ArrayBuffer.isView(x)) this.#chart.add_series_regular(x.start, x.step, y);
      else {
        const dx = x.length > 1 && x.length === y.length ? step(x) : 0;
        if (dx) this.#chart.add_series_regular(x[0]!, dx, y);
        else this.#chart.add_series(x, y);
      }
      if (heat) {
        const { columns, x0, dx, y0, dy, diverging, min, max, center, rowNames } = heat;
        const refused = this.#chart.set_heatmap(columns, x0, dx, y0, dy, diverging, min, max, center);
        if (refused) return refused;
        if (rowNames) {
          const bad = this.#chart.set_row_labels(rowNames.joined, rowNames.offsets);
          if (bad) return bad;
        }
      }
      if (pie) {
        const refused = this.#chart.set_pie(pie.inner);
        if (refused) return refused;
      }
      if (candles) {
        const refused = this.#chart.set_candles(candles.open, candles.high, candles.low);
        if (refused) return refused;
      }
    }
    // always sent: an empty list clears the labels of the last data, or a line would meet a stale category count
    return this.#chart.set_labels(labels?.joined ?? "", labels?.offsets ?? NO_LABELS);
  }

  /** Swaps the time axis callbacks; the data stays where it is. */
  setTime(offset: BuildData["offset"], formatTick: BuildData["formatTick"]): void {
    this.#chart.set_offset(offset);
    this.#chart.set_format_tick(formatTick);
  }

  /** Lays the chart out in this x window until cleared (bars and lines alike); no data is copied. Finite, ordered values only. */
  setViewport(min: number, max: number): void {
    this.#chart.set_viewport(min, max);
  }

  /** Hides series i for each set bit i (32 at most); no data is copied. Does nothing for the mask already sent. */
  setHidden(mask: number): void {
    mask >>>= 0; // 1 << 31 is negative in JavaScript
    if (mask === this.#mask) return;
    this.#mask = mask;
    this.#items = null; // their visible flags changed
    this.#chart.set_hidden(mask);
  }

  /** Hides the pie slices of these names; does nothing for the names already sent. */
  setHiddenSlices(names: string[]): void {
    const sent = JSON.stringify(names);
    if (sent === this.#slices) return;
    this.#slices = sent;
    this.#items = null; // their visible flags changed
    const { joined, offsets } = encodeLabels(names);
    this.#chart.set_hidden_slices(joined, offsets);
  }

  /** Back to laying out the whole data. */
  clearViewport(): void {
    this.#chart.clear_viewport();
  }

  clearMeasureCache(): void {
    this.#chart.clear_measure_cache();
  }

  /** Lays the chart out, bars and lines, and returns copies of its display lists, or an error code. */
  build(width: number, height: number, dpr: number): Built {
    const code = this.#chart.build(width, height, dpr);
    if (code || !memory) return { code, bytes: null, plotWidth: 0, view: null, legend: null, items: [] };
    const plotWidth = this.#chart.plot_width();
    const axes = this.#chart.y_axis_count();
    const c = this.#chart;
    const view =
      axes > 0 && plotWidth > 0
        ? {
            plot: { left: c.plot_left(), top: c.plot_top(), width: plotWidth, height: c.plot_height() },
            x: { min: c.used_x_min(), max: c.used_x_max() },
            y: Array.from({ length: axes }, (_, i) => ({ min: c.used_y_min(i), max: c.used_y_max(i) })),
          }
        : null;
    const [w, h, viewWidth, viewHeight, contentWidth, contentHeight, ...cells] = this.#chart.legend_box();
    const items = (this.#items ??= this.#readItems()); // they change with the data and the hidden set only
    // copied last: the calls above allocate, which can move the engine's memory
    const copy = (at: number, length: number) => new Uint8Array(memory!.buffer, at, length).slice();
    const bytes = copy(this.#chart.dl_ptr(), this.#chart.dl_len());
    const legend =
      w === undefined
        ? null
        : {
            box: { width: w, height: h, viewWidth, viewHeight, contentWidth, contentHeight },
            bytes: copy(this.#chart.legend_ptr(), this.#chart.legend_len()),
            // four numbers per item: x, y, width, height
            rects: Array.from({ length: cells.length >> 2 }, (_, i) => ({
              x: cells[4 * i],
              y: cells[4 * i + 1],
              width: cells[4 * i + 2],
              height: cells[4 * i + 3],
            })),
          };
    return { code, bytes, plotWidth, view, legend, items };
  }

  /** Hit-tests a pointer in CSS pixels (mode 0 grouped, 1 solo); everything is copied out, as the next call reuses the engine's bytes. */
  hitTest(px: number, py: number, mode: 0 | 1): HitResult {
    const c = this.#chart;
    c.hit_test(px, py, mode);
    const [hits, nearest, length] = [c.hits(), c.nearest(), c.hover_len()];
    const overlay = length && memory ? new Uint8Array(memory.buffer, c.hover_ptr(), length).slice() : null;
    return { overlay, hits, nearest };
  }

  #readItems(): BridgeItem[] {
    const [units, meta] = [this.#chart.legend_units(), this.#chart.legend_meta()];
    // four words per item: colour, axis, visible, kind (the index in KINDS)
    return this.#chart.legend_names().map((name, i) => ({
      name,
      color: `#${meta[4 * i].toString(16).padStart(8, "0")}`,
      unit: units[i],
      axis: meta[4 * i + 1],
      visible: meta[4 * i + 2] === 1,
      kind: KINDS[meta[4 * i + 3]!] ?? "line",
    }));
  }

  free(): void {
    this.#chart.free();
  }
}
