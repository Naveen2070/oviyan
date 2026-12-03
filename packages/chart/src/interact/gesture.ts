// The maths of the gestures, with no DOM. Pixels are CSS pixels in the plot canvas's own frame;
// windows are `{ min, max }` in x units.
import type { View } from "../bridge.ts";

export interface Range {
  min: number;
  max: number;
}

/** The narrowest drag box, in CSS pixels. A narrower one is a click. */
export const MIN_BOX = 8;
/** A key step pans this fraction of the visible width. */
export const PAN_STEP = 0.1;
/** A key step zooms by this factor around the centre. */
export const ZOOM_STEP = 1.25;
/** How long a wheel burst must be quiet to count as ended, in ms. */
export const WHEEL_IDLE = 150;

/** The x value under pixel `px` (plot canvas frame), by the domain the last build drew. */
export function pixelToX(view: View, px: number): number {
  const { plot, x } = view;
  return x.min + ((px - plot.left) / plot.width) * (x.max - x.min);
}

/** Zooms by `factor` (above 1 zooms in) keeping `anchor` at the same fraction of the window. */
export function zoomAround(win: Range, anchor: number, factor: number): Range {
  const width = win.max - win.min;
  const next = width / factor;
  const min = anchor - ((anchor - win.min) / width) * next;
  return { min, max: min + next };
}

/** Moves the window against a drag of `dx` pixels over a plot `plotWidth` wide; the width stays. */
export function panBy(win: Range, dx: number, plotWidth: number): Range {
  const shift = (-dx / plotWidth) * (win.max - win.min);
  return { min: win.min + shift, max: win.max + shift };
}

/** The window of a drag box from `a` to `b` (plot canvas frame), clipped to the plot; null when too narrow. */
export function boxWindow(view: View, a: number, b: number): Range | null {
  const { left, width } = view.plot;
  const [lo, hi] = [a, b].map((v) => Math.min(Math.max(v, left), left + width)).sort((p, q) => p - q);
  return hi - lo < MIN_BOX ? null : { min: pixelToX(view, lo), max: pixelToX(view, hi) };
}

/** The zoom of one wheel event: about 1.16 for a mouse notch, smooth for a trackpad. */
export function wheelFactor(e: { deltaY: number; deltaMode: number }, plotHeight: number): number {
  const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? plotHeight : 1;
  return 1.0015 ** (-e.deltaY * unit);
}

/**
 * Zooms `start` by `ratio` and moves it with the fingers: the point at fraction `from` of the plot
 * when the pinch began ends up at fraction `to`.
 */
export function pinchWindow(start: Range, from: number, to: number, ratio: number): Range {
  const width = start.max - start.min;
  const next = width / ratio;
  const min = start.min + from * width - to * next;
  return { min, max: min + next };
}

/** What a key does to window `win`: a pan or zoom to a new window, a reset, or null. */
export function keyAction(key: string, win: Range): { op: "pan" | "set"; to: Range } | { op: "reset" } | null {
  const width = win.max - win.min;
  const centre = (win.min + win.max) / 2;
  switch (key) {
    case "ArrowLeft":
      return { op: "pan", to: { min: win.min - PAN_STEP * width, max: win.max - PAN_STEP * width } };
    case "ArrowRight":
      return { op: "pan", to: { min: win.min + PAN_STEP * width, max: win.max + PAN_STEP * width } };
    case "+":
    case "=":
      return { op: "set", to: zoomAround(win, centre, ZOOM_STEP) };
    case "-":
    case "_":
      return { op: "set", to: zoomAround(win, centre, 1 / ZOOM_STEP) };
    case "Home":
    case "0":
      return { op: "reset" };
    default:
      return null;
  }
}
