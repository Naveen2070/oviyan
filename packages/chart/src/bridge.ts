// The only file that touches WASM.
import init, { initSync, version, WasmChart } from "./wasm/oviyan_ffi.js";

/** Must equal `WASM_API_VERSION` in crates/oviyan-ffi/src/chart.rs. */
export const WASM_API_VERSION = 3;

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

/** Loads the engine once; every caller shares the same promise. A failed load can be retried. */
export function initOviyan(options?: { wasmUrl?: string | URL }): Promise<void> {
  if (memory) return Promise.resolve();
  pending ??= init({
    module_or_path: options?.wasmUrl ?? new URL("./wasm/oviyan_ffi_bg.wasm", import.meta.url),
  })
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
  series: { x: Float64Array; y: Float32Array }[];
  labels?: { joined: string; offsets: Uint32Array };
  blob: Uint8Array;
}

/** One chart inside the engine. */
export class Bridge {
  #chart: WasmChart;

  constructor(kind: 0 | 1, measure: (text: string, size: number) => number) {
    this.#chart = new WasmChart(kind);
    this.#chart.set_measure(measure);
  }

  /** Copies options and data into the engine. 0, or an error code. */
  setData({ series, labels, blob }: BuildData): number {
    const code = this.#chart.set_options(blob);
    if (code) return code;
    this.#chart.clear_series();
    for (const { x, y } of series) this.#chart.add_series(x, y);
    return labels ? this.#chart.set_labels(labels.joined, labels.offsets) : 0;
  }

  clearMeasureCache(): void {
    this.#chart.clear_measure_cache();
  }

  /**
   * Lays the chart out and returns a copy of its display list, or an error code. `plotWidth` is
   * the width a line chart leaves for its plot (also when only the height leaves no room), else 0.
   */
  build(width: number, height: number, dpr: number): { code: number; bytes: Uint8Array | null; plotWidth: number } {
    const code = this.#chart.build(width, height, dpr);
    if (code || !memory) return { code, bytes: null, plotWidth: 0 };
    const plotWidth = this.#chart.plot_width();
    const bytes = new Uint8Array(memory.buffer, this.#chart.dl_ptr(), this.#chart.dl_len()).slice();
    return { code, bytes, plotWidth };
  }

  free(): void {
    this.#chart.free();
  }
}
