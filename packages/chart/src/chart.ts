// The orchestrator: owns the canvas, observers, frame scheduling, errors and destroy.
import { Bridge, initOviyan, isReady, whenLoaded, type BuildData } from "./bridge.ts";
import { ERRORS, errorMessage } from "./errors.ts";
import { createMeasure } from "./measure.ts";
import { checkOptions, encodeLabels, encodeOptions, mergeOptions, parseColor, type ChartOptions } from "./options.ts";
import { draw } from "./player.ts";
import { decode } from "./reader.ts";

export interface ChartHandle {
  readonly ready: Promise<void>;
  update(options: Partial<Omit<ChartOptions, "mode">>): void;
  destroy(): void;
}

const DEFAULT_FONT = "sans-serif";

let timing = false;

/** Records one User Timing entry, only while `recordTimings` is on: entries are never evicted. */
function measureSince(name: string, start: number): void {
  if (timing) performance.measure(name, { start, end: performance.now() });
}

const charts = new Set<Chart>();
/** Set when the WASM module traps: it is shared, so no chart can use it again. */
let trapped = false;

function crash(error: unknown): void {
  trapped = true;
  // a copy: a chart created inside onError reports for itself
  for (const chart of [...charts]) chart.report(ERRORS.ChartEngineCrashed, String(error));
}

/** The engine's view of the options, which `checkOptions` has accepted. */
function toData({ series: [s], xAxis }: ChartOptions): BuildData {
  const y = s.y instanceof Float32Array ? s.y : Float32Array.from(s.y);
  const blob = encodeOptions(s.color === undefined ? undefined : (parseColor(s.color) ?? undefined));
  if (s.type === "bar") {
    return { x: new Float64Array(0), y, blob, labels: encodeLabels(xAxis?.categories ?? []) };
  }
  const x =
    s.x === undefined
      ? Float64Array.from({ length: y.length }, (_, i) => i)
      : s.x instanceof Float64Array
        ? s.x
        : Float64Array.from(s.x);
  return { x, y, blob };
}

/**
 * The container's content box. `clientWidth` includes padding, and a canvas that large would grow
 * an auto-sized container on every frame.
 */
function contentBox(element: HTMLElement): [width: number, height: number] {
  const style = globalThis.getComputedStyle?.(element);
  const px = (v: string | undefined) => parseFloat(v ?? "") || 0;
  return [
    element.clientWidth - px(style?.paddingLeft) - px(style?.paddingRight),
    element.clientHeight - px(style?.paddingTop) - px(style?.paddingBottom),
  ];
}

class Chart implements ChartHandle {
  readonly ready: Promise<void>;
  #container: HTMLElement;
  /** What the host passed first, used until something valid arrives. */
  #initial: ChartOptions;
  /** The last accepted options. */
  #options: ChartOptions | null = null;
  #canvas: HTMLCanvasElement;
  #context: CanvasRenderingContext2D | null;
  #bridge: Bridge | null = null;
  #kind: 0 | 1 = 0;
  /** The engine does not yet hold the current data. */
  #stale = true;
  #frame: number | null = null;
  #destroyed = false;
  #measureFailed = false;
  /**
   * The size last drawn on each axis the container sized (not an option), and the content box right
   * after that draw.
   */
  #own: { drawn: (number | undefined)[]; box: [number, number] } | undefined;
  #resize: ResizeObserver | undefined;
  #ratio: MediaQueryList | undefined;
  /** Cancels the redraw that waits for the engine. */
  #stopWaiting: (() => void) | undefined;
  /** For components: the height of a box that has a width but no height. */
  #defaultHeight: number | undefined;
  #warnedNoHeight = false;

  constructor(container: HTMLElement, options: ChartOptions) {
    this.#container = container;
    this.#initial = options;
    this.#canvas = document.createElement("canvas");
    this.#canvas.setAttribute("role", "img");
    this.#canvas.style.display = "block"; // an inline canvas would keep growing an auto-height box
    this.#canvas.width = 0; // the default 300x150 would size an empty auto-height box
    this.#canvas.height = 0;
    this.#context = this.#canvas.getContext("2d");
    this.#accept(options);
    // without ResizeObserver (some test DOMs) the chart draws but does not follow its container
    this.#resize = globalThis.ResizeObserver ? new ResizeObserver(() => this.schedule()) : undefined;
    this.#resize?.observe(container);
    this.#watchRatio();
    document.fonts?.addEventListener("loadingdone", this.#onFonts);
    container.appendChild(this.#canvas); // last, so a throw above leaves nothing behind
    charts.add(this);

    if (trapped) this.report(ERRORS.ChartEngineCrashed);
    if (isReady()) {
      this.ready = Promise.resolve();
      this.schedule();
    } else {
      // not tied to this load: if it fails and the host retries, the chart still draws
      this.#stopWaiting = whenLoaded(() => this.schedule());
      this.ready = initOviyan().catch((error: unknown) => {
        this.report(ERRORS.ChartEngineCrashed, String(error));
        throw error;
      });
      this.ready.catch(() => {}); // reported through onError; a host need not await `ready`
    }
  }

  update(next: Partial<Omit<ChartOptions, "mode">>): void {
    if (this.#destroyed) throw new Error("oviyan: update called after destroy");
    const font = this.#options?.fontFamily;
    const changes = next ?? {};
    if (!this.#accept(mergeOptions(this.#options ?? this.#initial ?? ({} as ChartOptions), changes))) return;
    if (changes.series !== undefined || changes.xAxis !== undefined) this.#stale = true;
    if (this.#options?.fontFamily !== font) this.#bridge?.clearMeasureCache();
    this.schedule();
  }

  destroy(): void {
    if (this.#destroyed) return;
    this.#destroyed = true;
    if (this.#frame !== null) cancelAnimationFrame(this.#frame);
    this.#frame = null;
    this.#stopWaiting?.();
    this.#resize?.disconnect();
    this.#ratio?.removeEventListener("change", this.#onRatio);
    document.fonts?.removeEventListener("loadingdone", this.#onFonts);
    this.#free();
    this.#canvas.remove();
    charts.delete(this);
  }

  setDefaultHeight(height: number): void {
    this.#defaultHeight = height;
  }

  /** Queues one redraw for the next frame. */
  schedule(): void {
    if (this.#destroyed || trapped || this.#frame !== null || !isReady()) return;
    this.#frame = requestAnimationFrame(() => {
      this.#frame = null;
      this.#render();
    });
  }

  /** Tells the host, unless the chart is destroyed. Never throws, whatever the callback does. */
  report(code: number, detail?: string): void {
    if (this.#destroyed) return;
    const message = detail ? `${errorMessage(code)} (${detail})` : errorMessage(code);
    try {
      const onError = (this.#options ?? this.#initial)?.onError;
      if (onError) onError(code, message);
      else console.warn(`oviyan: ${message}`);
    } catch (error) {
      console.warn("oviyan: onError threw", error);
    }
  }

  #accept(options: ChartOptions): boolean {
    const problem = checkOptions(options);
    if (problem) {
      this.report(ERRORS.InvalidOption, problem);
      return false;
    }
    this.#options = options;
    this.#canvas.setAttribute("aria-label", `${options.series[0].type} chart`);
    return true;
  }

  #render(): void {
    const options = this.#options;
    const context = this.#context;
    if (this.#destroyed || trapped || !options) return;
    if (!context) return this.report(ERRORS.ChartEngineCrashed, "no 2d canvas context");
    // a box that changed only because of our own canvas keeps the drawn size, or a box sized by
    // its content would grow on every frame
    const box = contentBox(this.#container).map((v, i) => (v === this.#own?.box[i] ? (this.#own.drawn[i] ?? v) : v));
    const width = options.width ?? box[0];
    let height = options.height ?? box[1];
    // a width but no height anywhere: not hidden, just never given one
    if (this.#defaultHeight && options.height === undefined && width > 0 && !(height > 0)) {
      height = this.#defaultHeight;
      if (!this.#warnedNoHeight) {
        this.#warnedNoHeight = true;
        console.warn(
          `oviyan: the chart's element has no height, so it is drawn ${height}px tall. Set height, or give the element a height with CSS.`,
        );
      }
    }
    const dpr = globalThis.devicePixelRatio || 1;
    const deviceWidth = Math.round(width * dpr);
    const deviceHeight = Math.round(height * dpr);
    if (!(deviceWidth > 0 && deviceHeight > 0)) return; // hidden or not laid out yet
    const cssWidth = deviceWidth / dpr;
    const cssHeight = deviceHeight / dpr;
    this.#measureFailed = false;
    try {
      const start = performance.now();
      const kind = options.series[0].type === "bar" ? 1 : 0;
      if (this.#bridge && this.#kind !== kind) this.#free();
      if (!this.#bridge) {
        const measure = createMeasure(
          context,
          () => this.#options?.fontFamily || DEFAULT_FONT,
          () => (this.#measureFailed = true),
        );
        this.#bridge = new Bridge(kind, measure);
        this.#kind = kind;
        this.#stale = true;
      }
      if (this.#stale) {
        const code = this.#bridge.setData(toData(options));
        if (code) return this.report(code);
        this.#stale = false;
      }
      const built = this.#bridge.build(cssWidth, cssHeight, dpr);
      measureSince("oviyan:layout", start);
      if (this.#measureFailed) this.report(ERRORS.HostCallbackFailed, "text measuring");
      if (this.#destroyed) return; // onError may have destroyed the chart
      if (!built.bytes) return this.report(built.code);
      const replayStart = performance.now();
      const list = decode(built.bytes);
      // resizing clears the canvas, so only after a successful build
      if (this.#canvas.width !== deviceWidth || this.#canvas.height !== deviceHeight) {
        this.#canvas.width = deviceWidth;
        this.#canvas.height = deviceHeight;
      }
      this.#canvas.style.width = `${cssWidth}px`;
      this.#canvas.style.height = `${cssHeight}px`;
      this.#own = {
        drawn: [
          options.width === undefined ? cssWidth : undefined,
          options.height === undefined ? cssHeight : undefined,
        ],
        box: contentBox(this.#container),
      };
      draw(context, list, dpr, options.fontFamily || DEFAULT_FONT);
      measureSince("oviyan:replay", replayStart);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) crash(error);
      else this.report(ERRORS.ChartEngineCrashed, String(error));
    }
  }

  #free(): void {
    try {
      this.#bridge?.free();
    } catch {
      // a trapped module cannot free; there is nothing left to release
    }
    this.#bridge = null;
  }

  #watchRatio(): void {
    this.#ratio?.removeEventListener("change", this.#onRatio);
    this.#ratio = globalThis.matchMedia?.(`(resolution: ${globalThis.devicePixelRatio || 1}dppx)`);
    this.#ratio?.addEventListener("change", this.#onRatio);
  }

  #onRatio = (): void => {
    this.#watchRatio(); // the query matches one ratio only
    this.#remeasure();
  };

  #onFonts = (): void => this.#remeasure();

  #remeasure(): void {
    this.#bridge?.clearMeasureCache();
    this.schedule();
  }
}

export function createChart(container: HTMLElement, options: ChartOptions & { mode: "async" }): Promise<ChartHandle>;
export function createChart(container: HTMLElement, options: ChartOptions): ChartHandle;
export function createChart(container: HTMLElement, options: ChartOptions): ChartHandle | Promise<ChartHandle> {
  if (!container) throw new Error("oviyan: createChart needs a container element");
  const mode = options?.mode;
  if (mode === "sync" && !isReady()) {
    throw new Error("oviyan: await initOviyan() before createChart in mode 'sync'");
  }
  if (mode !== "async") return new Chart(container, options);
  return initOviyan().then(
    () => new Chart(container, options),
    (error: unknown) => {
      options.onError?.(ERRORS.ChartEngineCrashed, `${errorMessage(ERRORS.ChartEngineCrashed)} (${error})`);
      throw error;
    },
  );
}

/** Internal, for the benchmark: turns the `oviyan:layout` and `oviyan:replay` timings on or off. */
export function recordTimings(on: boolean): void {
  timing = on;
}

/** Internal, for the components: how tall to draw in a box that has no height. */
export function setDefaultHeight(handle: ChartHandle, height: number): void {
  (handle as Chart).setDefaultHeight(height);
}

/** Internal, for the benchmark: redraws with unchanged data on the next frame. */
export function invalidate(handle: ChartHandle): void {
  (handle as Chart).schedule();
}
