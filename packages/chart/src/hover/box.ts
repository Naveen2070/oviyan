// The default tooltip box: one div that sits in the chart container. Text goes in through
// `textContent` only, never as HTML.
import type { HoverContext, HoverEvent, TooltipOptions } from "../options.ts";
import { defaultFormatX, defaultFormatY } from "./format.ts";

export const HOVER_CLASS = "oviyan-tooltip";
const GAP = 12;

export function createBox(container: HTMLElement): HTMLElement {
  const box = document.createElement("div");
  box.className = HOVER_CLASS;
  box.setAttribute("aria-hidden", "true");
  Object.assign(box.style, {
    position: "absolute",
    pointerEvents: "none",
    zIndex: "1",
    display: "none",
    whiteSpace: "nowrap",
    padding: "6px 8px",
    borderRadius: "4px",
    fontSize: "12px",
    fontFamily: "var(--oviyan-tooltip-font, inherit)",
    color: "var(--oviyan-tooltip-color, #1a202c)",
    background: "var(--oviyan-tooltip-bg, rgba(255, 255, 255, 0.96))",
    border: "1px solid var(--oviyan-tooltip-border, #cbd5e0)",
  });
  container.appendChild(box);
  return box;
}

const div = (text: string, style: Record<string, string> = {}): HTMLElement => {
  const e = document.createElement("div");
  e.textContent = text;
  Object.assign(e.style, style);
  return e;
};

/** The percent rule of the slice labels (crates/oviyan-core/src/layout/pie.rs). */
const percent = (share: number) => (share < 0.01 - 1e-6 ? "<1%" : `${Math.floor(share * 100 + 0.5)}%`);

/** Replaces the box's content: a bold x line (a pie's slice name), then a swatch, name and value for each hit. */
export function fillBox(box: HTMLElement, event: HoverEvent, tooltip: TooltipOptions, ctx: HoverContext, units: (string | undefined)[]): void {
  const [fx, fy] = [tooltip.formatX ?? defaultFormatX, tooltip.formatY ?? defaultFormatY];
  box.replaceChildren(
    // a pie has no x: its header is the slice
    div(event.hits[0]?.share === undefined ? fx(event.x, ctx) : event.hits[0].name, { fontWeight: "bold" }),
    ...event.hits.map((h) => {
      const line = div("");
      const swatch = document.createElement("span");
      Object.assign(swatch.style, { display: "inline-block", width: "8px", height: "8px", marginRight: "6px", background: h.color });
      const text = document.createElement("span");
      const value = (v: number) => fy(v, { name: h.name, index: h.series, unit: units[h.series] });
      const merged = (h.rows ?? 1) > 1 ? ` (${h.rows} rows)` : "";
      const block = (h.count ?? 1) > 1 ? ` (min ${value(h.min!)}, max ${value(h.max!)}, ${h.count} cells)` : "";
      const row = typeof h.row === "number" ? defaultFormatY(h.row, { name: h.name, index: h.series }) : h.row;
      text.textContent =
        h.share !== undefined
          ? `${value(h.y)} (${percent(h.share)})`
          : row !== undefined
          ? `${row}: ${value(h.y)}${block}`
          : h.open === undefined
            ? `${h.name}: ${value(h.y)}`
            : `${h.name}: O ${value(h.open)}  H ${value(h.high!)}  L ${value(h.low!)}  C ${value(h.y)}${merged}`;
      text.style.whiteSpace = "pre"; // the two spaces between values
      line.append(swatch, text);
      return line;
    }),
  );
}

/** Puts the box beside the pointer (CSS pixels of the canvas), flipped left or above when it would leave the container. */
export function placeBox(box: HTMLElement, container: HTMLElement, canvas: HTMLElement, x: number, y: number): void {
  const [c, p] = [container.getBoundingClientRect(), canvas.getBoundingClientRect()];
  let [left, top] = [p.left - c.left - container.clientLeft + x + GAP, p.top - c.top - container.clientTop + y + GAP];
  box.style.display = ""; // a hidden box measures 0 by 0, so show it before reading its size
  if (left + box.offsetWidth > container.clientWidth) left -= box.offsetWidth + 2 * GAP;
  if (top + box.offsetHeight > container.clientHeight) top -= box.offsetHeight + 2 * GAP;
  Object.assign(box.style, { left: `${Math.max(left, 0)}px`, top: `${Math.max(top, 0)}px` });
}
