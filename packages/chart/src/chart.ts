// The orchestrator: owns the canvas, observers, frame scheduling, errors and destroy.
import { offsetFor } from "./tz.ts";
import { Bridge, step, initOviyan, isReady, whenLoaded, type BuildData } from "./bridge.ts";
import { ERRORS, errorMessage } from "./errors.ts";
import { guard, guardText } from "./host.ts";
import { LegendView } from "./legend.ts";
import { createMeasure } from "./measure.ts";
import {
  checkOptions,
  DEFAULT_MAX_POINTS,
  encodeLabels,
  encodeOptions,
  barXMismatch,
  isCategory,
  mergeOptions,
  resolveLegend,
  type ChartOptions,
  type Legend,
  type LegendItem,
  type RegularX,
  type Series,
  type TimeTier,
  type ViewportEvent,
  type ViewportRange,
} from "./options.ts";
import type { View } from "./bridge.ts";
import { CONTROL, type Control } from "./control.ts";
import * as groups from "./groups.ts";
import { draw } from "./player.ts";
import { decode } from "./reader.ts";
import type { Shown } from "./svg/write.ts";
import { clamp, parseRequest, shapeOf, type Limits, type Request, type Shape } from "./viewport.ts";

export interface ChartHandle {
  readonly ready: Promise<void>;
  update(options: Partial<Omit<ChartOptions, "mode">>): void;
  /** One per series of the last drawn chart, with or without a legend. */
  getLegendItems(): LegendItem[];
  /** The window the chart draws, with the `seq` of the last event; before the first draw with no request, 0 to 1. */
  getViewport(): { min: number; max: number; seq: number };
  /** Asks for a window; the chart draws the nearest one its data and limits allow. */
  setViewport(viewport: ViewportRange): void;
  /** Back to the whole data. */
  clearViewport(): void;
  /** Calls `fn` with each viewport event, after the draw. Returns the unsubscribe function. */
  subscribe(fn: (event: ViewportEvent) => void): () => void;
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

/** What the engine sees of a legend: a change here rebuilds the data, one in `toggle` alone does not. */
const legendSig = (o: ChartOptions): string => {
  const l = resolveLegend(o);
  return l ? [l.position, l.layout, l.height, l.width].join("|") : "";
};
const keyOf = (s: { id?: string }, i: number): string => s.id ?? "#" + i;

const charts = new Set<Chart>();
/** Set when the WASM module traps: it is shared, so no chart can use it again. */
let trapped = false;

function crash(error: unknown): void {
  trapped = true;
  // a copy: a chart created inside onError reports for itself
  for (const chart of [...charts]) chart.report(ERRORS.ChartEngineCrashed, String(error));
}

/** The bar count above which the chart logs one warning: drawing that many bars is not recommended. */
const BAR_WARN = 10_000;

/** The guarded time axis callbacks of the options, or undefined ones. */
function timeHooks({ xAxis }: ChartOptions, failed: (what: string) => void) {
  const time = xAxis?.type === "time";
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

/** What the engine is told of a heatmap's grid besides its values. Assumes checked options. */
function heatData({ columns, x, rows, colorScale = {} }: Series): NonNullable<BuildData["series"][number]["heat"]> {
  const at = (x as RegularX | undefined) ?? { start: 0, step: 1 };
  const named = Array.isArray(rows);
  const by = (named ? undefined : rows) ?? { start: 0, step: 1 };
  const { type, min = NaN, max = NaN, center = 0 } = colorScale;
  const rowNames = named ? encodeLabels(rows) : undefined;
  return { columns: columns!, x0: at.start, dx: at.step, y0: by.start, dy: by.step, diverging: type === "diverging", min, max, center, rowNames };
}

/**
 * The engine's view of the options, which `checkOptions` has accepted. `failed` hears which host
 * callback threw.
 */
function toData(options: ChartOptions, failed: (what: string) => void): BuildData {
  const { series, xAxis, maxPoints } = options;
  const pie = series[0]!.type === "pie" ? series[0] : undefined;
  // a pie has no axes, so what was said about them is not sent
  const { yAxis, colorAxisUnits } = pie ? ({} as ChartOptions) : options;
  const category = isCategory(options); // a category axis sends no x for any series: the engine builds the index
  const time = xAxis?.type === "time";
  const { offset, formatTick } = timeHooks(options, failed);
  const floats = (v: Float32Array | number[]) => (v instanceof Float32Array ? v : Float32Array.from(v));
  const data = series.map((s) => {
    const y = floats(s.y);
    // a heatmap's x places columns, not values: nothing to send as x
    if (s.type === "heatmap") return { x: new Float64Array(0), y, heat: heatData(s) };
    if (s.type === "pie") return { x: new Float64Array(0), y, pie: { inner: s.innerRadius ?? 0 } };
    const candles = s.type === "candlestick" ? { open: floats(s.open!), high: floats(s.high!), low: floats(s.low!) } : undefined;
    const x = category
      ? new Float64Array(0)
      : s.x === undefined
        ? { start: 0, step: 1 }
        : s.x instanceof Float64Array || !Array.isArray(s.x)
          ? s.x
          : Float64Array.from(s.x);
    // found here so that the extent below is read from two numbers; a bar keeps its array
    const dx = s.type !== "bar" && "length" in x && x.length > 1 && x.length === y.length ? step(x) : 0;
    return { x: dx ? { start: (x as Float64Array)[0]!, step: dx } : x, y, candles };
  });
  const blob = encodeOptions(series, maxPoints, yAxis, colorAxisUnits, resolveLegend(options), time);
  const names = pie ? pie.names : category ? (xAxis?.categories ?? []) : undefined;
  return { series: data, blob, labels: names && encodeLabels(names), offset, formatTick };
}

/**
 * The error code of data too large to copy into the engine, whose memory every chart shares; 0 if
 * it may be copied. A line's x counts too, so a long x beside a short y is refused here; so do
 * the open, high and low of a candlestick.
 */
function overBudget(options: ChartOptions): number {
  const { series, maxPoints } = options;
  const category = isCategory(options); // a category chart's x is not copied
  let points = 0;
  let mismatch = false;
  for (const { type, x, y, open, high, low } of series) {
    const xs = category || !(Array.isArray(x) || ArrayBuffer.isView(x)) ? undefined : (x as ArrayLike<number>).length;
    const lengths = [xs, ...(type === "candlestick" ? [open!.length, high!.length, low!.length] : [])].filter((n) => n !== undefined);
    mismatch ||= lengths.some((n) => n !== y.length);
    points += Math.max(y.length, ...lengths);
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

class Chart implements ChartHandle, groups.GroupMember {
  #shown: Shown | undefined;
  readonly ready: Promise<void>;
  #container: HTMLElement;
  /** What the host passed first, used until something valid arrives. */
  #initial: ChartOptions;
  /** The last accepted options. */
  #options: ChartOptions | null = null;
  #canvas: HTMLCanvasElement;
  #context: CanvasRenderingContext2D | null;
  #bridge: Bridge | null = null;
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
  #warnedBars = false;
  /** Present while a legend is shown. */
  #legend: LegendView | undefined;
  #items: LegendItem[] = [];
  /** The uncontrolled hidden set (series keys); `hiddenSeries` wins while it is given. */
  #hidden: string[] = [];
  #defaulted = false;
  /** The mask of the last build that worked (0 before one), and the last mask whose build failed. */
  #builtMask = 0;
  #failedMask: number | undefined;
  /** The window as the host asked for it, after swapping; never clamped. */
  #request: Request | null = null;
  /** Where a reset goes. */
  #default: Request | null = null;
  /** Null until asked for, or until a data build has worked it out from what it sends. */
  #shapeCache: Shape | null = null;
  /** A first draw has happened, so a chart without a request shows its data. */
  #drawn = false;
  /** Rises by one in each frame whose window changed. */
  #seq = 0;
  /** The window last reported, or the first one drawn. */
  #reported: Request | undefined;
  /** The last event sent, to close a gesture with the same window. */
  #lastEvent: ViewportEvent | undefined;
  /** The next event is final (false while a gesture changes the window). */
  #final = true;
  /** A gesture ended: send a closing final event after the next draw. */
  #closing = false;
  /** Where the last line build put the plot, for the pointer layer. */
  #view: View | null = null;
  #subs = new Set<(event: ViewportEvent) => void>();
  #drawHooks = new Set<() => void>();
  /** Where the viewport timing starts. */
  #viewStart: number | undefined;
  /** The last `getViewport` before `destroy`. */
  #last: { min: number; max: number; seq: number } | undefined;
  /** The group id last asked for, joined or refused. */
  #wanted: string | undefined;
  /** The group this chart is in; its request lives in the registry. */
  #group: string | undefined;
  /** The container's content box, read again after a resize, an option or a ratio or font change. */
  #content: [number, number] | undefined;
  /** A failed draw was reported and no draw has succeeded since. */
  #drawFailed = false;

  constructor(container: HTMLElement, options: ChartOptions) {
    this.#container = container;
    this.#initial = options;
    this.#canvas = document.createElement("canvas");
    this.#canvas.setAttribute("role", "img");
    this.#canvas.style.display = "block"; // an inline canvas would keep growing an auto-height box
    this.#canvas.width = 0; // the default 300x150 would size an empty auto-height box
    this.#canvas.height = 0;
    this.#context = this.#canvas.getContext("2d");
    if (this.#accept(options)) this.#startViewport(options);
    this.#regroup();
    // without ResizeObserver (some test DOMs) the chart draws but does not follow its container
    this.#resize = globalThis.ResizeObserver ? new ResizeObserver(() => ((this.#content = undefined), this.schedule())) : undefined;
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
    const wasIndexed = isCategory(this.#options ?? this.#initial ?? {});
    const prev = this.#options ?? this.#initial ?? ({} as ChartOptions);
    if (!this.#accept(mergeOptions(prev, changes))) return;
    // a host that stops controlling the set keeps what it last showed
    if (prev.hiddenSeries && changes.hiddenSeries === undefined) this.#hidden = prev.hiddenSeries;
    // the hover entry and the listener read these from the options itself: nothing to rebuild or redraw
    if (Object.keys(changes).every((key) => key === "tooltip" || key === "onHover" || key === "onHiddenSeriesChange")) return;
    const data = ["maxPoints", "yAxis", "colorAxisUnits"].some((key) => key in changes) || legendSig(prev) !== legendSig(this.#options!);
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
    if ("width" in changes || "height" in changes || this.#options?.fontFamily !== font) this.#content = undefined;
    this.#updateViewport(changes, before, wasIndexed);
    this.schedule();
  }

  getViewport(): { min: number; max: number; seq: number } {
    return this.#last ?? { ...this.#used(), seq: this.#seq };
  }

  setViewport(viewport: ViewportRange): void {
    if (this.#destroyed) return;
    this.#ask(viewport);
  }

  clearViewport(): void {
    if (!this.#destroyed && this.#req) this.#setReq(null);
  }

  /** The keys hidden now: the host's set when given, else the stored one. */
  #effective(options: ChartOptions): string[] {
    return options.hiddenSeries ?? this.#hidden;
  }

  /** One bit per series whose key is hidden; 0 for a chart of fewer than two series. */
  #maskOf(options: ChartOptions): number {
    const { series } = options;
    if (series.length < 2) return 0;
    const hidden = this.#effective(options);
    let mask = 0;
    series.forEach((s, i) => {
      if (hidden.includes(keyOf(s, i))) mask |= 1 << i;
    });
    return mask >>> 0;
  }

  /** A viewer's toggle or solo, read from the drawn state. */
  #toggleSeries(index: number, solo: boolean): void {
    const options = this.#options;
    if (this.#destroyed || !options) return;
    // a pie toggles its slices, keyed by name; anything else its series
    const pie = options.series[0]!.type === "pie";
    const keys = pie ? this.#items.map((item) => item.id) : options.series.map(keyOf);
    if (!(index >= 0 && index < keys.length)) return;
    const shown = (i: number): boolean => (pie ? this.#items[i]!.visible : i >= 32 || ((this.#builtMask >>> i) & 1) === 0);
    const visible = keys.filter((_, i) => shown(i));
    const key = keys[index]!;
    const now = this.#effective(options);
    let next: string[];
    if (solo) next = visible.length === 1 && shown(index) ? [] : keys.filter((_, i) => i !== index);
    else if (!shown(index)) next = now.filter((k) => k !== key);
    else if (visible.length < 2) return; // the last visible series stays
    else next = [...now.filter((k) => k !== key), key];
    if (next.length === now.length && next.every((k) => now.includes(k))) {
      this.schedule(); // a retry after a failed un-hide: draw again, no event
      return;
    }
    if (options.hiddenSeries === undefined) this.#hidden = next;
    this.schedule();
    try {
      options.onHiddenSeriesChange?.(next);
    } catch (error) {
      console.warn("oviyan: a hidden-series listener threw", error);
    }
  }

  /** For the input layer (see control.ts). */
  [CONTROL](): Control {
    return {
      shown: () => (this.#destroyed ? null : (this.#shown ?? null)),
      canvas: this.#canvas,
      container: this.#container,
      toggleSeries: (i: number, solo: boolean): void => this.#toggleSeries(i, solo),
      isTime: () => this.isTime(),
      onDraw: (fn: () => void): (() => void) => {
        this.#drawHooks.add(fn);
        return () => void this.#drawHooks.delete(fn);
      },
      reset: (): void => {
        if (this.#destroyed) return;
        if (this.#default) this.#setReq({ ...this.#default });
        else if (this.#req) this.#setReq(null);
      },
      home: (): Request => clamp(this.#default, "set", this.#limits(), this.#shape),
      extent: (): [number, number] | null => this.#shape.extent,
      change: (v: ViewportRange, op: "set" | "pan", final: boolean): void => {
        if (this.#destroyed) return;
        const request = this.#parse(v, "viewport");
        if (!request) return;
        // from the window drawn, so a pan keeps its width and a zoom in stays at the floor
        const next = clamp(request, op, this.#limits(), this.#shape, this.#used());
        const [old, used] = [this.#req, this.#used()];
        if ((next.min === old?.min && next.max === old?.max) || (next.min === used.min && next.max === used.max)) return;
        this.#setReq(next, final);
      },
      end: (): void => {
        if (this.#destroyed || (this.#final && (!this.#lastEvent || this.#lastEvent.final))) return; // no gesture to close
        this.#closing = true;
        this.schedule();
      },
      getView: (): View | null => (this.#destroyed ? null : this.#view),
      hitTest: (px, py, mode) => (this.#destroyed || !this.#drawn ? null : (this.#bridge?.hitTest(px, py, mode) ?? null)),
      describe: () => {
        const o = this.#options ?? this.#initial;
        const grid = o.series[0]?.type === "heatmap" ? o.series[0] : undefined;
        const axis = isCategory(o) ? "category" : o.xAxis?.type === "time" ? "time" : "value";
        return {
          axis,
          tz: o.xAxis?.tz,
          categories: o.xAxis?.categories ?? [],
          heat: grid && { columns: grid.columns!, x: grid.x as RegularX | undefined, rows: grid.rows },
          series: this.#items.map(({ name, color, kind, unit }) => ({ name, color: parseInt(color.slice(1), 16), kind, unit: unit || undefined })),
        };
      },
    };
  }

  subscribe(fn: (event: ViewportEvent) => void): () => void {
    if (this.#destroyed) return () => {};
    this.#subs.add(fn);
    return () => void this.#subs.delete(fn);
  }

  destroy(): void {
    if (this.#destroyed) return;
    this.#last = this.getViewport();
    this.#leave(false);
    this.#subs.clear();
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
    this.#viewStart ??= performance.now();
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
      // bar series with different x are the engine's code 21, found here without a build
      const shared = problem.startsWith("bar series of one chart") && problem === barXMismatch(options);
      this.report(shared ? ERRORS.BarXMismatch : ERRORS.InvalidOption, problem);
      return false;
    }
    this.#options = options;
    if (!this.#defaulted) {
      this.#defaulted = true;
      this.#hidden = options.defaultHiddenSeries ?? [];
    }
    // until something is drawn, the canvas is named after what was asked for
    if (!this.#own) this.#label(options);
    return true;
  }

  isTime(): boolean {
    const o = this.#options ?? this.#initial;
    return o.xAxis?.type === "time";
  }

  /** The group's request changed, or this chart's own: draw again on the next frame. */
  changed(final = true): void {
    this.#final = final;
    this.#viewStart = performance.now();
    this.schedule();
  }

  /** The request: the group's when in one. */
  get #req(): Request | null {
    return this.#group === undefined ? this.#request : groups.get(this.#group);
  }

  /** A heatmap or a pie has no x window: it takes no request, joins no group and sends no viewport event. */
  get #flat(): boolean {
    const type = (this.#options ?? this.#initial)?.series[0]?.type;
    return type === "heatmap" || type === "pie";
  }

  #setReq(request: Request | null, final = true): void {
    if (this.#flat) return;
    if (this.#group === undefined) {
      this.#request = request;
      this.changed(final);
    } else groups.set(this.#group, request, final);
  }

  /** Leaves the group. A chart that stays keeps the group's window as its own request. */
  #leave(keep: boolean): void {
    if (this.#group === undefined) return;
    if (keep) this.#request = groups.get(this.#group);
    groups.leave(this);
    this.#group = undefined;
  }

  /** Joins the group the options name, leaving the one it was in. A refused join draws standalone. */
  #regroup(): void {
    const id = this.#flat ? undefined : this.#options?.group;
    if (id === this.#wanted) return;
    this.#leave(true);
    this.#wanted = id;
    if (id === undefined) return;
    if (groups.join(id, this) !== "ok") return this.report(ERRORS.InvalidOption, `group "${id}" cannot mix time and non-time charts`);
    this.#group = id;
    // the first member sets the group's window; a later one adopts it
    if (this.#request && !groups.get(id)) groups.set(id, this.#request);
  }

  /** The first request and the reset target: `viewport` if valid, else `defaultViewport`, else none. */
  #startViewport(options: ChartOptions): void {
    const { viewport, defaultViewport } = options;
    this.#shapeCache = null;
    const given = defaultViewport === undefined ? null : this.#parse(defaultViewport, "defaultViewport");
    this.#default = given;
    const first = viewport === undefined ? null : this.#parse(viewport, "viewport");
    this.#request = first ?? given;
  }

  /** The request, or null after telling the host (1002) why it is not one. */
  #parse(value: unknown, name: string): Request | null {
    const parsed = parseRequest(value, name);
    if (typeof parsed === "string") {
      this.report(ERRORS.InvalidOption, parsed);
      return null;
    }
    return parsed;
  }

  /** Stores a new request from the host; an invalid or equal one changes nothing. */
  #ask(value: unknown): void {
    const request = this.#parse(value, "viewport");
    const old = this.#req;
    if (!request || (request.min === old?.min && request.max === old?.max)) return;
    // the window is derived on demand from the request, so no `current` is passed: a gesture (3b) stores its own clamped result as the request
    this.#setReq(request);
  }

  /** Applies what `update` changed about the window: data, units, limits, `viewport`, `defaultViewport`. */
  #updateViewport(changes: Partial<ChartOptions>, before: ChartOptions["xAxis"], wasIndexed: boolean): void {
    const options = this.#options;
    if (!options) return;
    if (changes.series !== undefined || isCategory(options) !== wasIndexed) this.#shapeCache = null;
    // the units changed: a window in one is meaningless in the other
    if (changes.xAxis !== undefined && (before?.type ?? "value") !== (options.xAxis?.type ?? "value")) {
      this.#leave(false);
      this.#request = null;
      this.#wanted = undefined; // the join check runs again
    }
    this.#regroup();
    if (changes.defaultViewport !== undefined) this.#default = this.#parse(changes.defaultViewport, "defaultViewport") ?? this.#default;
    if (changes.viewport !== undefined) this.#ask(changes.viewport);
  }

  #limits(): Limits {
    const { xAxis } = this.#options ?? this.#initial ?? ({} as ChartOptions);
    return { minRange: xAxis?.minRange, maxRange: xAxis?.maxRange, time: this.isTime() };
  }

  /** The data's extent and point count, scanned from the options only if no data build came first. */
  get #shape(): Shape {
    const o = this.#options;
    return (this.#shapeCache ??= o ? shapeOf(o.series, isCategory(o)) : { extent: null, maxN: 0 });
  }

  /** The window drawn: the request limited by the data, or the whole data. */
  #used(): Request {
    const request = this.#req;
    if (this.#flat || (!request && !this.#drawn)) return { min: 0, max: 1 };
    return clamp(request, "set", this.#limits(), this.#shape);
  }

  /** After a draw: tells the host when the window changed since the last one told. */
  #announce(used: Request): void {
    const last = this.#reported;
    if (!this.#flat) this.#reported = used; // a line chart comes back to what it last told
    if (!this.#flat && last && !(last.min === used.min && last.max === used.max)) {
      this.#emit({ min: used.min, max: used.max, seq: ++this.#seq, final: this.#final });
    }
    this.#final = true;
    if (this.#closing) {
      this.#closing = false;
      if (this.#lastEvent && !this.#lastEvent.final) this.#emit({ ...this.#lastEvent, final: true });
    }
    for (const fn of [...this.#drawHooks]) fn();
  }

  #emit(event: ViewportEvent): void {
    this.#lastEvent = event;
    for (const fn of [this.#options?.onViewportChange, ...this.#subs]) {
      try {
        fn?.(event);
      } catch (error) {
        console.warn("oviyan: a viewport listener threw", error);
      }
    }
  }

  /** Gives the engine the window to draw, or tells it to draw all the data. Returns the window. */
  #sendWindow(bridge: Bridge, mask: number): Request {
    const used = this.#used();
    // with series hidden the engine would narrow x to what is left: pin it to the window drawn
    if (!this.#flat && (this.#req || mask)) bridge.setViewport(used.min, used.max);
    else bridge.clearViewport();
    return used;
  }

  #label({ series }: ChartOptions): void {
    const count = series.length > 1 ? `, ${series.length} series` : "";
    const types = [...new Set(series.map((s) => s.type))].join(" and "); // in order of first appearance
    this.#canvas.setAttribute("aria-label", `${types} chart${count}`);
  }

  #render(): void {
    const options = this.#options;
    const context = this.#context;
    if (this.#destroyed || trapped || !options) return;
    if (!context) return this.report(ERRORS.ChartEngineCrashed, "no 2d canvas context");
    // a box that changed only because of our own canvas keeps the drawn size, or a box sized by
    // its content would grow on every frame
    const box = (this.#content ??= contentBox(this.#container)).map((v, i) => (v === this.#own?.box[i] ? (this.#own.drawn[i] ?? v) : v));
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
      const viewStart = this.#viewStart ?? start;
      this.#viewStart = undefined;
      if (!this.#bridge) {
        const measure = createMeasure(
          context,
          () => this.#options?.fontFamily || DEFAULT_FONT,
          () => (this.#measureFailed = true),
        );
        this.#bridge = new Bridge(measure);
        this.#stale = true;
      }
      if (this.#stale) {
        const refused = overBudget(options);
        if (refused) return this.report(refused);
        const bars = options.series.reduce((n, s) => n + (s.type === "bar" ? s.y.length : 0), 0);
        if (!this.#warnedBars && bars > BAR_WARN) {
          this.#warnedBars = true;
          console.warn(`oviyan: ${bars} bars is more than the ${BAR_WARN} that drawing and zooming are meant for`);
        }
        const data = toData(options, (what) => this.#failed.add(what));
        const sent = options.series.map(({ type, y }, i) => ({ type, y, x: data.series[i]!.x }));
        this.#shapeCache = shapeOf(sent, isCategory(options));
        const code = this.#bridge.setData(data);
        if (code) return this.report(code);
        this.#stale = false;
      }
      this.#drawn = true;
      const mask = this.#maskOf(options);
      this.#bridge.setHidden(mask);
      const pie = options.series[0]!.type === "pie";
      this.#bridge.setHiddenSlices(pie ? this.#effective(options) : []);
      const used = this.#sendWindow(this.#bridge, mask);
      const built = this.#bridge.build(cssWidth, cssHeight, dpr);
      this.#view = built.view;
      measureSince("oviyan:layout", start);
      if (this.#measureFailed) this.report(ERRORS.HostCallbackFailed, "text measuring");
      for (const what of this.#failed) this.report(ERRORS.HostCallbackFailed, what);
      if (this.#destroyed) return; // onError may have destroyed the chart
      if (!built.bytes) {
        // a failed un-hide keeps the last good canvas and is reported once per failing mask
        if (mask !== this.#builtMask) {
          if (this.#failedMask === mask) return;
          this.#failedMask = mask;
        }
        return this.report(built.code);
      }
      this.#builtMask = mask;
      this.#failedMask = undefined;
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
        this.#legend.show({
          box,
          list: legendList,
          settings,
          labels,
          width: cssWidth,
          height: cssHeight,
          dpr,
          fontFamily,
          rects: built.legend!.rects,
          visible: built.items.map((item) => item.visible),
          toggle: settings.toggle !== false && (pie ? built.items.length : options.series.length) > 1,
          onToggle: (i, solo) => this.#toggleSeries(i, solo),
        });
      } else {
        this.#removeLegend();
      }
      this.#items = built.items.map((item, i) => ({ ...item, id: pie ? item.name : keyOf(options.series[i]!, i) }));
      this.#own = {
        drawn: [
          options.width === undefined ? cssWidth : undefined,
          options.height === undefined ? cssHeight : undefined,
        ],
        box: contentBox(this.#container),
      };
      draw(context, list, dpr, fontFamily);
      this.#shown = { list, legend: legendList ?? undefined, box, position: settings?.position, width: cssWidth, height: cssHeight, font: fontFamily };
      this.#label(options);
      measureSince("oviyan:replay", replayStart);
      measureSince("oviyan:viewport", viewStart);
      this.#drawFailed = false;
      if (!this.#destroyed) this.#announce(used);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) crash(error);
      else if (!this.#drawFailed) {
        this.#drawFailed = true;
        this.report(ERRORS.ChartEngineCrashed, String(error));
      }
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
    this.#content = undefined;
    this.#bridge?.clearMeasureCache();
    this.schedule();
  }
}

/** For the input layer: the way a gesture changes the window of `chart`. Not a public API. */
export function viewportControl(chart: ChartHandle): Control {
  return (chart as unknown as Record<symbol, () => Control>)[CONTROL]();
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

/** Internal, for the benchmark and tests: the window drawn and how many groups exist. */
export function debugViewport(handle: ChartHandle): { min: number; max: number; groups: number } {
  const { min, max } = handle.getViewport();
  return { min, max, groups: groups.stats().groups };
}
