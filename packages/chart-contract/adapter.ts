// What a framework harness provides, and the object the scenarios drive (`window.contract`).
import { memoryBytes } from "@oviyan/chart/internal";

export type Props = {
  series: unknown[];
  xAxis?: unknown;
  yAxis?: unknown[];
  colorAxisUnits?: boolean;
  legend?: boolean | { position?: "bottom" | "left" | "right"; toggle?: boolean };
  hiddenSeries?: string[];
  defaultHiddenSeries?: string[];
  width?: number;
  height?: number;
  maxPoints?: number;
  viewport?: { min: number; max: number };
  defaultViewport?: { min: number; max: number };
  group?: string;
  interactive?: boolean;
  drag?: "pan" | "zoom";
  slider?: boolean;
  /**
   * Functions cannot cross from the test page, so markers stand for them: `formatX: true` is
   * `x=<value>`, `formatX: "throw"` throws, `render: true` writes `custom:<rows>` into the box.
   */
  tooltip?: false | { mode?: "grouped" | "solo"; formatX?: true | "throw"; render?: true };
};
export type View = { min: number; max: number; seq: number };
export type Event = View & { final: boolean };
/** What `onHover` last said, cut down to what the scenarios compare. */
export type Hovered = { mode: string; x: number; rows: number } | null;
export type OnError = (code: number, message: string) => void;

/** The viewport calls of the mounted component, however its framework exposes them. */
export interface Handle {
  getViewport(): View;
  setViewport(v: { min: number; max: number }): void;
  clearViewport(): void;
  subscribe(fn: (event: Event) => void): () => void;
  toSvg(options?: { idPrefix?: string }): Promise<string | null>;
}

export interface Framework {
  /** Renders the component with these props, re-rendering when already mounted. */
  render(props: Props, onError: OnError): Promise<void>;
  unmount(): Promise<void>;
  /** The mounted component's handle: a ref in React, the instance in Angular. */
  handle(): Handle;
  /** Renders one chart per props, each in its own small box, updating those already there. */
  renderMany(props: Props[], onError: OnError): Promise<void>;
  /** The handles of the charts `renderMany` made, in order. */
  handles(): Handle[];
  /** What the framework's own channel last said: `useViewport` in React, `viewport$` in Angular. */
  watched(): View | undefined;
}

export interface Contract {
  mount(props: Props, handler: number): Promise<void>;
  /** "same" re-renders with the very same objects as last time. */
  set(props: Props | "same", handler: number): Promise<void>;
  unmount(): Promise<void>;
  /** Several charts at once (160x90 each); calling it again updates them, so a prop can go away. */
  mountMany(props: Props[], handler: number): Promise<void>;
  viewAt(i: number): View;
  setViewportAt(i: number, v: { min: number; max: number }): void;
  clearViewportAt(i: number): void;
  getViewport(): View;
  setViewport(v: { min: number; max: number }): void;
  clearViewport(): void;
  toSvg(idPrefix: string): Promise<string | null>;
  /** Starts recording events into `events`; returns an id for `unlisten`. */
  listen(): number;
  unlisten(id: number): void;
  events: (Event & { id: number })[];
  watched(): View | undefined;
  hovers: Hovered[];
  /** Every set the component's hidden-series event reported, in order. */
  hiddenEvents: string[][];
  errors: { handler: number; code: number }[];
  /** How many times any chart canvas was cleared for a redraw. */
  draws(): number;
  memory(): number;
}

export const hovers: Hovered[] = [];
export const hiddenEvents: string[][] = [];
/** The same hidden-series listener for every render, recording into `contract.hiddenEvents`. */
export const onHidden = (keys: string[]) => void hiddenEvents.push(keys);
/** The same `onHover` for every render, recording into `contract.hovers`. */
export const onHover = (e: { mode: string; x: number; hits: unknown[] } | null) =>
  void hovers.push(e && { mode: e.mode, x: e.x, rows: e.hits.length });
/** The props as the component takes them: the `formatX` marker becomes a function. */
export const tooltipOf = (p: Props["tooltip"]) =>
  p && {
    ...p,
    formatX: p.formatX
      ? (x: number) => {
          if (p.formatX === "throw") throw new Error("host formatX bug");
          return `x=${x}`;
        }
      : undefined,
    render: p.render ? (e: { hits: unknown[] }, box: HTMLElement) => void (box.textContent = `custom:${e.hits.length}`) : undefined,
  };

export const frames = async (n = 2) => {
  for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame);
};

export function install(framework: Framework): void {
  let draws = 0;
  const clearRect = CanvasRenderingContext2D.prototype.clearRect;
  CanvasRenderingContext2D.prototype.clearRect = function (...args) {
    draws++;
    clearRect.apply(this, args);
  };
  const errors: Contract["errors"] = [];
  const handlers = new Map<number, OnError>();
  const handler = (id: number) => {
    let f = handlers.get(id);
    if (!f) handlers.set(id, (f = (code) => void errors.push({ handler: id, code })));
    return f;
  };
  let last: Props;
  const events: Contract["events"] = [];
  const listeners = new Map<number, () => void>();
  let listenerId = 0;
  const contract: Contract = {
    mount: (props, id) => framework.render((last = props), handler(id)),
    set: (props, id) => framework.render(props === "same" ? last : (last = props), handler(id)),
    unmount: () => framework.unmount(),
    mountMany: (list, id) => framework.renderMany(list, handler(id)),
    viewAt: (i) => framework.handles()[i].getViewport(),
    setViewportAt: (i, v) => framework.handles()[i].setViewport(v),
    clearViewportAt: (i) => framework.handles()[i].clearViewport(),
    getViewport: () => framework.handle().getViewport(),
    setViewport: (v) => framework.handle().setViewport(v),
    clearViewport: () => framework.handle().clearViewport(),
    toSvg: (idPrefix) => framework.handle().toSvg({ idPrefix }),
    listen() {
      const id = ++listenerId;
      listeners.set(id, framework.handle().subscribe((e) => events.push({ id, ...e })));
      return id;
    },
    unlisten: (id) => (listeners.get(id)?.(), void listeners.delete(id)),
    events,
    watched: () => framework.watched(),
    hovers,
    hiddenEvents,
    errors,
    draws: () => draws,
    memory: memoryBytes,
  };
  Object.assign(window, { contract });
}
