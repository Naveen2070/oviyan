// The input layer (ADR 0017): pointer, wheel and key input for a chart. A separate entry, loaded
// only for a chart with `interactive`. It reaches the chart through its control (control.ts), never
// by importing chart.ts, so it shares no state with the core entry.
import type { View } from "../bridge.ts";
import type { ChartHandle } from "../chart.ts";
import { CONTROL, type Control } from "../control.ts";
import { mountA11y } from "./a11y.ts";
import { mountSlider } from "./slider.ts";
import { boxWindow, keyAction, panBy, pinchWindow, pixelToX, WHEEL_IDLE, wheelFactor, zoomAround, type Range } from "./gesture.ts";

export interface InteractionOptions {
  /** What a plain mouse drag does: pan (default) or draw a zoom box. Shift or alt gives the other. A touch drag always pans. */
  drag?: "pan" | "zoom";
  /** Also show a slider strip under the chart. */
  slider?: boolean;
  /** A tooltip is on: a pan starts only after PAN_SLOP pixels, so a tap and a long press are not pans. */
  tooltip?: boolean;
}

/** What the hover entry reads from the canvas: whether a drag gesture is under way, and a way to take a pointer. */
export interface GestureChannel {
  onGesture(fn: (active: boolean) => void): () => void;
  claim(pointerId: number): void;
}
const PAN_SLOP = 8;

type Gesture =
  | { kind: "pan"; id: number; x0: number; window: Range; width: number; go: boolean }
  | { kind: "box"; id: number; x0: number; view: View; box: HTMLElement }
  | { kind: "pinch"; window: Range; from: number; distance: number; view: View };

/**
 * Turns the input on for `chart` and returns the function that turns it off again. A chart with
 * no plot to read (a bar chart, or none drawn yet) does nothing when touched.
 */
export function attachInteraction(chart: ChartHandle, options: InteractionOptions = {}): () => void {
  const control = (chart as unknown as Record<symbol, (() => Control) | undefined>)[CONTROL]?.();
  if (!control) return () => {};
  const { canvas, container } = control;
  const saved = { touchAction: canvas.style.touchAction, tabIndex: canvas.tabIndex, position: container.style.position };
  // the slider, reset button, live region and selection are absolute: they need the chart's box as their frame
  if (globalThis.getComputedStyle?.(container).position === "static") container.style.position = "relative";
  canvas.style.touchAction = "pan-y"; // a horizontal drag pans the chart, a vertical one still scrolls the page
  canvas.tabIndex = 0;
  const unmountA11y = mountA11y(chart, control);
  const unmountSlider = options.slider ? mountSlider(chart, control) : undefined;

  const local = (clientX: number) => clientX - canvas.getBoundingClientRect().left;

  let idle: ReturnType<typeof setTimeout> | undefined;
  const onWheel = (e: WheelEvent): void => {
    const view = control.getView();
    if (!view) return; // nothing to read: the page scrolls as usual
    e.preventDefault();
    const next = zoomAround(chart.getViewport(), pixelToX(view, local(e.clientX)), wheelFactor(e, view.plot.height));
    control.change(next, "set", false);
    clearTimeout(idle);
    idle = setTimeout(() => control.end(), WHEEL_IDLE);
  };

  // pointers down on the plot, by id, with their last page x; at most two count
  const pointers = new Map<number, number>();
  let gesture: Gesture | null = null;

  const dropBox = (): void => {
    if (gesture?.kind === "box") gesture.box.remove();
  };
  const place = (g: Extract<Gesture, { kind: "box" }>, x: number): void => {
    const [a, b] = [local(g.x0), local(x)].map((v) => Math.min(Math.max(v, g.view.plot.left), g.view.plot.left + g.view.plot.width)).sort((p, q) => p - q);
    const [c, p] = [container.getBoundingClientRect(), canvas.getBoundingClientRect()];
    Object.assign(g.box.style, {
      left: `${p.left - c.left + a}px`,
      top: `${p.top - c.top + g.view.plot.top}px`,
      width: `${b - a}px`,
      height: `${g.view.plot.height}px`,
    });
  };
  const startPinch = (view: View): void => {
    dropBox();
    const [a, b] = [...pointers.values()];
    const mid = (local(a) + local(b)) / 2;
    gesture = {
      kind: "pinch",
      window: chart.getViewport(),
      from: (mid - view.plot.left) / view.plot.width,
      distance: Math.max(Math.abs(a - b), 1),
      view,
    };
  };

  const onDown = (e: PointerEvent): void => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    const view = control.getView();
    if (!view || pointers.size >= 2 || pointers.has(e.pointerId)) return;
    pointers.set(e.pointerId, e.clientX);
    canvas.setPointerCapture?.(e.pointerId);
    if (pointers.size === 2) return startPinch(view);
    const swap = !!(e.shiftKey || e.altKey);
    const zoom = e.pointerType === "mouse" && (options.drag === "zoom") !== swap;
    if (!zoom) {
      gesture = { kind: "pan", id: e.pointerId, x0: e.clientX, window: chart.getViewport(), width: view.plot.width, go: !options.tooltip };
      return;
    }
    const box = document.createElement("div");
    Object.assign(box.style, {
      position: "absolute",
      pointerEvents: "none",
      background: "rgba(44, 82, 130, 0.15)",
      border: "1px solid rgba(44, 82, 130, 0.6)",
      boxSizing: "border-box",
    });
    gesture = { kind: "box", id: e.pointerId, x0: e.clientX, view, box };
    place(gesture, e.clientX);
    container.appendChild(box);
  };

  const onMove = (e: PointerEvent): void => {
    if (!pointers.has(e.pointerId)) return;
    pointers.set(e.pointerId, e.clientX);
    const g = gesture;
    if (g?.kind === "pan" && e.pointerId === g.id) {
      if ((g.go ||= Math.abs(e.clientX - g.x0) >= PAN_SLOP)) control.change(panBy(g.window, e.clientX - g.x0, g.width), "pan", false);
    } else if (g?.kind === "box" && e.pointerId === g.id) place(g, e.clientX);
    else if (g?.kind === "pinch" && pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const to = ((local(a) + local(b)) / 2 - g.view.plot.left) / g.view.plot.width;
      control.change(pinchWindow(g.window, g.from, to, Math.abs(a - b) / g.distance), "set", false);
    }
  };

  const onUp = (e: PointerEvent): void => {
    if (!pointers.has(e.pointerId)) return;
    const g = gesture;
    pointers.delete(e.pointerId);
    canvas.releasePointerCapture?.(e.pointerId);
    if (g?.kind === "pan" && e.pointerId === g.id) {
      gesture = null;
      if (g.go) {
        if (e.type === "pointerup") control.change(panBy(g.window, e.clientX - g.x0, g.width), "pan", false);
        control.end();
      }
    } else if (g?.kind === "box" && e.pointerId === g.id) {
      g.box.remove();
      gesture = null;
      const next = e.type === "pointerup" ? boxWindow(g.view, local(g.x0), local(e.clientX)) : null;
      if (next) control.change(next, "set", true);
    } else if (g?.kind === "pinch") {
      gesture = null; // the finger left behind does not start a pan
      control.end();
    }
  };

  const onKey = (e: KeyboardEvent): void => {
    if (e.key === "Escape" && gesture?.kind === "box") {
      dropBox();
      gesture = null;
      return;
    }
    if (e.ctrlKey || e.metaKey || e.altKey || !control.getView()) return;
    const act = keyAction(e.key, chart.getViewport());
    if (!act) return;
    e.preventDefault();
    if (act.op === "reset") control.reset();
    else control.change(act.to, act.op, true);
  };

  // the hover entry listens here: it hides the mouse tooltip during a drag and takes a pointer for a long press
  let listener: ((active: boolean) => void) | undefined;
  let active = false;
  const sync = (): void => {
    const now = !!gesture && !(gesture.kind === "pan" && !gesture.go);
    if (now !== active) listener?.((active = now));
  };
  const channel: GestureChannel = {
    onGesture: (fn) => ((listener = fn), () => (listener = undefined)),
    claim(id) {
      if (gesture?.kind === "pan" && gesture.id === id && !gesture.go) gesture = null;
    },
  };
  (canvas as unknown as Record<symbol, unknown>)[Symbol.for("oviyan.gesture")] = channel;
  const wrap = (f: (e: never) => void) => (e: never) => (f(e), sync());
  const bound = Object.entries({ pointerdown: onDown, pointermove: onMove, pointerup: onUp, pointercancel: onUp, keydown: onKey }).map(
    ([type, f]) => [type, wrap(f as (e: never) => void) as EventListener] as const,
  );

  const onDouble = (): void => control.reset();

  canvas.addEventListener("wheel", onWheel, { passive: false });
  for (const [type, f] of bound) canvas.addEventListener(type, f);
  canvas.addEventListener("dblclick", onDouble);

  return () => {
    canvas.removeEventListener("wheel", onWheel);
    for (const [type, f] of bound) canvas.removeEventListener(type, f);
    delete (canvas as unknown as Record<symbol, unknown>)[Symbol.for("oviyan.gesture")];
    canvas.removeEventListener("dblclick", onDouble);
    clearTimeout(idle);
    dropBox();
    for (const id of pointers.keys()) canvas.releasePointerCapture?.(id);
    pointers.clear();
    gesture = null;
    sync();
    control.end(); // a gesture still open gets its closing event
    unmountSlider?.();
    unmountA11y();
    canvas.style.touchAction = saved.touchAction;
    canvas.tabIndex = saved.tabIndex;
    container.style.position = saved.position;
  };
}
