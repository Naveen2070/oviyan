// What the input layer (the lazy interact entry) may do to a chart. The chart hands this out
// under `CONTROL`, so the interact entry never imports chart.ts and shares no module state with it.
import type { HitResult, View } from "./bridge.ts";
import type { LegendItem, RegularX, ViewportRange } from "./options.ts";
import type { Shown } from "./svg/write.ts";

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
  /** Hit-tests a pointer in CSS pixels of the plot canvas; null before a draw or after destroy. */
  hitTest(px: number, py: number, mode: 0 | 1): HitResult | null;
  /** What the last draw shows, for labelling hits. */
  describe(): {
    axis: "time" | "value" | "category";
    tz?: string;
    categories: string[];
    /** How a heatmap's cells are numbered or named. */
    heat?: { columns: number; x?: RegularX; rows?: string[] | RegularX };
    series: { name: string; color: number; kind: LegendItem["kind"]; unit?: string }[];
  };
  /** Toggles series `index` (or solos it) from what is drawn; refuses to hide the last visible one. */
  toggleSeries(index: number, solo: boolean): void;
  /** What the last draw shows, for the SVG entry; null before a draw or after destroy. */
  shown(): Shown | null;
  /** The plot canvas (the legend has its own) and the container it sits in. */
  canvas: HTMLCanvasElement;
  container: HTMLElement;
}
