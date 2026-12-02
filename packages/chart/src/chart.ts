// The orchestrator: owns the canvas, observers, frame scheduling, errors and destroy.
import { offsetFor } from "./tz.ts";
import { Bridge, initOviyan, isReady, whenLoaded, type BuildData } from "./bridge.ts";
import { ERRORS, errorMessage } from "./errors.ts";
import { guard, guardText } from "./host.ts";
import { LegendView } from "./legend.ts";
import { createMeasure } from "./measure.ts";
import {
  checkOptions,
  DEFAULT_MAX_POINTS,
  encodeLabels,
  encodeOptions,
  mergeOptions,
  resolveLegend,
  type ChartOptions,
  type Legend,
  type LegendItem,
  type TimeTier,
} from "./options.ts";
import { draw } from "./player.ts";
import { decode } from "./reader.ts";

export interface ChartHandle {
  readonly ready: Promise<void>;
  update(options: Partial<Omit<ChartOptions, "mode">>): void;
  /** One per series of the last drawn line chart, with or without a legend. */
  getLegendItems(): LegendItem[];
  destroy(): void;
}

const DEFAULT_FONT = "sans-serif";
/** Tier names by the engine's tier code. */
const TIERS: TimeTier[] = ["year", "month", "day", "hour", "minute", "second"];
/** Several y axes or a side legend leaving a plot narrower than this, in CSS pixels, get a warning. */
const NARROW_PLOT_PX = 120;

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

/** The guarded time axis callbacks of a line chart's options, or undefined ones. */
function timeHooks({ series, xAxis }: ChartOptions, failed: (what: string) => void) {
  const time = series[0].type !== "bar" && xAxis?.type === "time";
  const zone = time && xAxis.tz ? offsetFor(xAxis.tz) : undefined;
  const given = zone ?? (time ? xAxis.offset : undefined);
  const offset = given ? guard(given, () => failed("time offset")) : undefined;
  const formatTick =
    time && xAxis.formatTick
      ? guardText(
          (ms: number, code: number) => xAxis.formatTick!(ms, TIERS[code]),
          () => failed("tick labels"),
        )
      : undefined;
  return { offset, formatTick };
}

/**
 * The engine's view of the options, which `checkOptions` has accepted. `failed` hears which host
 * callback threw.
 */
function toData(options: ChartOptions, failed: (what: string) => void): BuildData {
  const { series, xAxis, yAxis, colorAxisUnits, maxPoints } = options;
  const bar = series[0].type === "bar";
  const time = !bar && xAxis?.type === "time";
  const { offset, formatTick } = timeHooks(options, failed);
  const data = series.map((s) => {
    const y = s.y instanceof Float32Array ? s.y : Float32Array.from(s.y);
    const x = bar
      ? new Float64Array(0)
      : s.x === undefined
        ? Float64Array.from({ length: y.length }, (_, i) => i)
        : s.x instanceof Float64Array
          ? s.x
          : Float64Array.from(s.x);
    return { x, y };
  });
  const blob = encodeOptions(series, maxPoints, yAxis, colorAxisUnits, resolveLegend(options), time);
  return { series: data, blob, labels: bar ? encodeLabels(xAxis?.categories ?? []) : undefined, offset, formatTick };
}

/**
 * The error code of data too large to copy into the engine, whose memory every chart shares; 0 if
 * it may be copied. A line's x counts too, so a long x beside a short y is refused here.
 */
function overBudget({ series, maxPoints }: ChartOptions): number {
  const bar = series[0].type === "bar"; // a bar chart's x is not copied
  let points = 0;
  let mismatch = false;
  for (const { x, y } of series) {
    const xs = bar ? undefined : x?.length;
    mismatch ||= xs !== undefined && xs !== y.length;
    points += Math.max(xs ?? 0, y.length);
  }
  if (points <= (maxPoints ?? DEFAULT_MAX_POINTS)) return 0;
  return mismatch ? ERRORS.LengthMismatch : ERRORS.TooManyItems;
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
  /** The time axis callbacks that threw during this render. */
  #failed = new Set<string>();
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
  #warnedNarrow = false;
  /** Present while a legend is shown. */
  #legend: LegendView | undefined;
  #items: LegendItem[] = [];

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
    const before = this.#options?.xAxis;
    if (!this.#accept(mergeOptions(this.#options ?? this.#initial ?? ({} as ChartOptions), changes))) return;
    const data = ["maxPoints", "yAxis", "colorAxisUnits", "legend"].some((key) => key in changes);
    // a new offset or formatter alone does not change what the engine holds: swap it in place
    const after = this.#options?.xAxis;
    const hooksOnly =
      !this.#stale &&
      before?.type === "time" &&
      after?.type === "time" &&
      before.categories === after.categories &&
      changes.series === undefined &&
      !data;
    if (hooksOnly && changes.xAxis !== undefined && this.#options) {
      const { offset, formatTick } = timeHooks(this.#options, (what) => this.#failed.add(what));
      this.#bridge?.setTime(offset, formatTick);
    } else if (changes.series !== undefined || changes.xAxis !== undefined || data) this.#stale = true;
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
    this.#removeLegend(); // puts the canvas back where the wrapper is
    this.#canvas.remove();
    this.#items = [];
    charts.delete(this);
  }

  getLegendItems(): LegendItem[] {
    return this.#items.map((item) => ({ ...item }));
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
    // until something is drawn, the canvas is named after what was asked for
    if (!this.#own) this.#label(options);
    return true;
  }

  #label({ series }: ChartOptions): void {
    const count = series.length > 1 ? `, ${series.length} series` : "";
    this.#canvas.setAttribute("aria-label", `${series[0].type} chart${count}`);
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
    this.#failed.clear();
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
        const refused = overBudget(options);
        if (refused) return this.report(refused);
        const code = this.#bridge.setData(toData(options, (what) => this.#failed.add(what)));
        if (code) return this.report(code);
        this.#stale = false;
      }
      const built = this.#bridge.build(cssWidth, cssHeight, dpr);
      measureSince("oviyan:layout", start);
      if (this.#measureFailed) this.report(ERRORS.HostCallbackFailed, "text measuring");
      for (const what of this.#failed) this.report(ERRORS.HostCallbackFailed, what);
      if (this.#destroyed) return; // onError may have destroyed the chart
      if (!built.bytes) return this.report(built.code);
      const settings = built.legend ? resolveLegend(options) : undefined;
      this.#checkWidth(options, settings, built.plotWidth);
      const replayStart = performance.now();
      const list = decode(built.bytes);
      const legendList = built.legend && decode(built.legend.bytes);
      // the legend takes its room from the chart's own canvas
      const box = built.legend?.box;
      const side = settings?.position === "left" || settings?.position === "right";
      const plotDeviceWidth = Math.round((cssWidth - (box && side ? box.width : 0)) * dpr);
      const plotDeviceHeight = Math.round((cssHeight - (box && !side ? box.height : 0)) * dpr);
      // resizing clears the canvas, so only after a successful build
      if (this.#canvas.width !== plotDeviceWidth || this.#canvas.height !== plotDeviceHeight) {
        this.#canvas.width = plotDeviceWidth;
        this.#canvas.height = plotDeviceHeight;
      }
      this.#canvas.style.width = `${plotDeviceWidth / dpr}px`;
      this.#canvas.style.height = `${plotDeviceHeight / dpr}px`;
      const fontFamily = options.fontFamily || DEFAULT_FONT;
      if (box && legendList && settings) {
        const axes = options.yAxis?.length ?? 0;
        const labels = built.items.map(({ name, unit }) => (axes > 1 && unit ? `${name} (${unit})` : name));
        this.#legend ??= new LegendView(this.#canvas);
        this.#legend.show({ box, list: legendList, settings, labels, width: cssWidth, height: cssHeight, dpr, fontFamily });
      } else {
        this.#removeLegend();
      }
      this.#items = built.items;
      this.#own = {
        drawn: [
          options.width === undefined ? cssWidth : undefined,
          options.height === undefined ? cssHeight : undefined,
        ],
        box: contentBox(this.#container),
      };
      draw(context, list, dpr, fontFamily);
      this.#label(options);
      measureSince("oviyan:replay", replayStart);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) crash(error);
      else this.report(ERRORS.ChartEngineCrashed, String(error));
    }
  }

  /** Warns, once, that several y axes or a side legend leave too little room for the plot. */
  #checkWidth({ yAxis }: ChartOptions, legend: Legend | undefined, plotWidth: number): void {
    const axes = yAxis?.length ?? 0;
    const position = legend?.position ?? "bottom";
    const causes = [axes > 1 && `${axes} y axes`, position !== "bottom" && `a ${position} legend`].filter(Boolean);
    if (this.#warnedNarrow || !causes.length || plotWidth >= NARROW_PLOT_PX) return;
    this.#warnedNarrow = true;
    console.warn(
      `oviyan: the plot is only ${Math.floor(plotWidth)}px wide with ${causes.join(" and ")}. Show it wider (for example in landscape), or give the chart a larger width inside a horizontal scroll box.`,
    );
  }

  #removeLegend(): void {
    this.#legend?.remove();
    this.#legend = undefined;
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
