// The SVG export entry, loaded only by a page that imports it. Like the input layer it reaches the
// chart through its control, never by importing chart.ts.
import type { ChartHandle } from "../chart.ts";
import { CONTROL, type Control } from "../control.ts";
import { compose, writeSvg } from "./write.ts";

export interface SvgOptions {
  /** Starts every clip id; give each chart its own when inlining several SVGs in one page. */
  idPrefix?: string;
}

/** The chart as drawn now, as an SVG string; null before the first draw and after `destroy`. */
export function toSvg(chart: ChartHandle, { idPrefix = "oviyan" }: SvgOptions = {}): string | null {
  const shown = (chart as unknown as Record<symbol, () => Control>)[CONTROL]!().shown();
  if (!shown) return null;
  return writeSvg(compose(shown), shown.width, shown.height, shown.font, idPrefix);
}
