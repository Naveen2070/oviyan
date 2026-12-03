// What the input layer (the lazy interact entry) may do to a chart. The chart hands this out
// under `CONTROL`, so the interact entry never imports chart.ts and shares no module state with it.
import type { View } from "./bridge.ts";
import type { ViewportRange } from "./options.ts";

export const CONTROL = Symbol.for("oviyan.control");

export interface Control {
  /** Changes the window from the drawn one; events are not final until `end` unless `final`. */
  change(v: ViewportRange, op: "set" | "pan", final: boolean): void;
  /** Ends a gesture: one closing final event after the next draw. */
  end(): void;
  /** Where the last line build put the plot, or null (bar, failed, zero-size, before a draw). */
  getView(): View | null;
  /** Back to `defaultViewport`, else the whole data. */
  reset(): void;
  /** The window a reset shows. */
  home(): ViewportRange;
  /** The range of the data's x, or null without points. */
  extent(): [number, number] | null;
  isTime(): boolean;
  /** Calls `fn` after every draw (even one that reports no event). Returns the unsubscribe function. */
  onDraw(fn: () => void): () => void;
  /** The plot canvas (the legend has its own) and the container it sits in. */
  canvas: HTMLCanvasElement;
  container: HTMLElement;
}
