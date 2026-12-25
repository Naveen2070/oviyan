// The behaviour every framework wrapper shares (ADR 0015): mount, pass new options, destroy.
import { createChart, setDefaultHeight } from "./chart.ts";
import { ERRORS } from "./errors.ts";
import type { ChartOptions, Legend, LegendItem, TooltipOptions, ViewportEvent, ViewportRange } from "./options.ts";
import type { SvgOptions } from "./svg/index.ts";

/** What a component takes: every option except the creation mode, which is always 'deferred'. */
export type ComponentOptions = Omit<ChartOptions, "mode">;

export interface Mounted {
  /** The component's full current options. Only what changed reaches the chart: compared by reference, `legend` by its values. */
  set(options: ComponentOptions): void;
  /** The window the chart draws, with the `seq` of the last event. */
  getViewport(): { min: number; max: number; seq: number };
  setViewport(viewport: ViewportRange): void;
  clearViewport(): void;
  /** The legend items of the last drawn chart; empty before the first draw. */
  getLegendItems(): LegendItem[];
  /** The drawn chart as SVG (the code loads on first use); null before the first draw and after `destroy`. */
  toSvg(options?: SvgOptions): Promise<string | null>;
  /** Returns the unsubscribe function; after `destroy` it does nothing. */
  subscribe(fn: (event: ViewportEvent) => void): () => void;
  destroy(): void;
}

/** How tall a component draws when neither a prop nor CSS gives its element a height. */
const DEFAULT_HEIGHT = 300;

type Key = Exclude<keyof ComponentOptions, "onError" | "onViewportChange" | "tooltip" | "onHover" | "onHiddenSeriesChange">; // the hover entry reads the tooltip pair; the hidden-series callback is attached once
// `satisfies` fails the type check when an option is added and not listed here
const KEYS = Object.keys({
  series: true,
  xAxis: true,
  yAxis: true,
  colorAxisUnits: true,
  legend: true,
  hiddenSeries: true,
  defaultHiddenSeries: true,
  width: true,
  height: true,
  fontFamily: true,
  maxPoints: true,
  viewport: true,
  defaultViewport: true,
  group: true,
  interactive: true,
  drag: true,
  slider: true,
} satisfies Record<Key, true>) as Key[];

/** The same value: the same object, or for `legend`, the viewports and the hidden sets two values saying the same thing. */
function same(key: Key, a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  if (key === "hiddenSeries" || key === "defaultHiddenSeries") {
    const [v, w] = [a as string[], b as string[]]; // order does not matter, so an inline array is not a change
    return v.length === w.length && v.every((k) => w.includes(k));
  }
  if (key === "viewport" || key === "defaultViewport") {
    const [v, w] = [a as ViewportRange, b as ViewportRange];
    return v.min === w.min && v.max === w.max;
  }
  if (key !== "legend") return false;
  const [x, y] = [a as Legend, b as Legend];
  return x.position === y.position && x.layout === y.layout && x.height === y.height && x.width === y.width && x.toggle === y.toggle;
}

const pick = (o: ComponentOptions) =>
  Object.fromEntries(KEYS.map((key) => [key, o[key]])) as unknown as ComponentOptions;

export function mountChart(container: HTMLElement, options: ComponentOptions): Mounted {
  let latest = options;
  /** The options the chart last accepted; new ones are compared with these. */
  let accepted = pick(options);
  let rejected = false;
  let updates = 0;
  let destroyed = false;
  // one handler for the chart's life, so a new callback never causes an update
  const onError = (code: number, message: string) => {
    if (code === ERRORS.InvalidOption) rejected = true;
    if (latest.onError) latest.onError(code, message);
    else console.warn(`oviyan: ${message}`);
  };
  // like onError: attached once, so a new callback never causes an update
  const onViewportChange = (event: ViewportEvent) => latest.onViewportChange?.(event);
  const onHiddenSeriesChange = (keys: string[]) => latest.onHiddenSeriesChange?.(keys);
  const chart = createChart(container, { ...accepted, onError, onViewportChange, onHiddenSeriesChange });
  setDefaultHeight(chart, DEFAULT_HEIGHT);

  // The input layer is a separate entry, imported only when asked for. `wanted` names the setup
  // the chart should have ("" for none); a stale import result is dropped by comparing it.
  let detach: (() => void) | undefined;
  let attachedAs = "";
  let loading = "";
  const wanted = () => (accepted.interactive ? `${accepted.drag ?? "pan"}|${!!accepted.slider}|${!!latest.tooltip}` : "");
  const syncInput = (): void => {
    const want = wanted();
    if (want === attachedAs || (want && want === loading)) return;
    detach?.();
    detach = undefined;
    attachedAs = "";
    loading = want;
    if (!want) return;
    void import("./interact/index.ts").then(({ attachInteraction }) => {
      if (destroyed || loading !== want) return;
      loading = "";
      detach = attachInteraction(chart, { drag: accepted.drag, slider: accepted.slider, tooltip: !!latest.tooltip });
      attachedAs = want;
    }).catch((e) => {
      if (loading === want) loading = ""; // a later set() retries
      console.warn("oviyan: the input layer failed to load", e);
    });
  };
  syncInput();

  // the hover entry, the same way; it reads the latest tooltip and callback, so only on/off and the mode re-attach
  let detachHover: (() => void) | undefined;
  let hoverAs = "";
  let hoverLoading = "";
  const syncHover = (): void => {
    const want = latest.tooltip ? latest.tooltip.mode === "solo" ? "solo" : "grouped" : "";
    if (want === hoverAs || (want && want === hoverLoading)) return;
    detachHover?.();
    detachHover = undefined;
    hoverAs = "";
    hoverLoading = want;
    if (!want) return;
    void import("./hover/index.ts").then(({ attachHover }) => {
      if (destroyed || hoverLoading !== want) return;
      hoverLoading = "";
      detachHover = attachHover(chart, () => ({ tooltip: latest.tooltip as TooltipOptions, onHover: latest.onHover }));
      hoverAs = want;
    }).catch((e) => {
      if (hoverLoading === want) hoverLoading = ""; // a later set() retries
      console.warn("oviyan: the hover layer failed to load", e);
    });
  };
  syncHover();

  return {
    set(next) {
      if (destroyed) return;
      latest = next;
      syncHover();
      const changed = KEYS.filter((key) => !same(key, accepted[key], next[key]));
      if (changed.length === 0) return syncInput(); // also retries a failed input import
      rejected = false;
      const update = ++updates;
      chart.update(Object.fromEntries(changed.map((key) => [key, next[key]])));
      // a rejected update changed nothing, so its keys must be sent again next time. If onError
      // called set() meanwhile, that newer call has the last word.
      if (update === updates && !rejected) accepted = pick(next);
      syncInput();
    },
    getViewport: () => chart.getViewport(),
    getLegendItems: () => chart.getLegendItems(),
    toSvg: (svg) => import("./svg/index.ts").then(({ toSvg }) => (destroyed ? null : toSvg(chart, svg))),
    setViewport: (viewport) => chart.setViewport(viewport),
    clearViewport: () => chart.clearViewport(),
    subscribe: (fn) => chart.subscribe(fn),
    destroy() {
      destroyed = true;
      detach?.();
      detachHover?.(); // before the chart goes, so onHover(null) finds it alive
      chart.destroy();
    },
  };
}
