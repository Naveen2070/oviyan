// The hover entry (docs/web-api.md): a tooltip, a crosshair and markers for a chart with `tooltip`.
// A separate entry, loaded only for such a chart. It reaches the chart through its control and
// only listens: it never captures a pointer and never prevents a default.
import type { ChartHandle } from "../chart.ts";
import { CONTROL, type Control } from "../control.ts";
import type { HoverEvent, HoverHit, TooltipOptions } from "../options.ts";
import type { GestureChannel } from "../interact/index.ts";
import { createBox, fillBox, placeBox } from "./box.ts";
import { createOverlay } from "./overlay.ts";
import { attachTouch } from "./touch.ts";

// a host callback that throws must not take the chart's draw down with it
const safe = (f: () => void): void => {
  try {
    f();
  } catch (e) {
    console.warn("oviyan: a tooltip callback threw", e);
  }
};

const css = (c: number) => `#${c.toString(16).padStart(c > 0xffffff ? 8 : 6, "0")}`;

/** The name or position of the row and column of a heatmap cell. */
function cellOf({ heat, categories }: ReturnType<Control["describe"]>, index: number): { row: string | number; column: string | number } {
  const { columns, x, rows } = heat!;
  const [column, row] = [index % columns, Math.floor(index / columns)];
  const at = (axis: { start: number; step: number } | undefined, i: number) => (axis ? axis.start + i * axis.step : i);
  return { row: Array.isArray(rows) ? rows[row] : at(rows, row), column: categories.length ? categories[column] : at(x, column) };
}

/**
 * Shows the tooltip for `chart` and returns the function that removes it. `read` is asked on every
 * pointer event, so the host can swap its tooltip object without attaching again.
 */
export function attachHover(
  chart: ChartHandle,
  read: () => { tooltip: TooltipOptions; onHover?: (e: HoverEvent | null) => void },
): () => void {
  const control = (chart as unknown as Record<symbol, (() => Control) | undefined>)[CONTROL]?.();
  if (!control) return () => {};
  const { canvas, container } = control;
  const overlay = createOverlay(control);
  const touchAction = canvas.style.touchAction;
  if (!touchAction) canvas.style.touchAction = "pan-y"; // a page without `interactive` must still scroll over the plot
  let box: HTMLElement | undefined;
  let pos: { x: number; y: number } | null = null; // the pointer, CSS pixels of the canvas
  let pinned = false; // a tap put the tooltip here; only a tap or a viewport change moves it
  let shown = false;
  let seq = 0;
  let frame: number | null = null;
  let dirty = false;
  let dragging = false; // the interact entry has a pan or pinch under way: the mouse tooltip waits
  let channel: GestureChannel | undefined;
  let unlisten = () => {};

  const hide = (): void => {
    if (box) box.style.display = "none";
    overlay.show(null);
    if (shown) {
      shown = false;
      safe(() => read().onHover?.(null));
    }
  };
  const dismiss = (): void => {
    pos = null;
    pinned = false;
    hide();
  };

  const query = (): void => {
    dirty = false;
    if (!pos || dragging) return;
    const { tooltip, onHover } = read();
    const mode = tooltip.mode === "solo" ? 1 : 0;
    const result = control.hitTest(pos.x, pos.y, mode);
    overlay.show(result?.overlay ?? null);
    if (!result || !result.hits.length) return pinned ? dismiss() : hide();
    seq = chart.getViewport().seq;
    const d = control.describe();
    const hits: HoverHit[] = [];
    for (let i = 0; i < result.hits.length; i += 10) {
      const [series, index, x, y, px, py, open, high, low, rows] = result.hits.subarray(i, i + 10);
      const s = d.series[series];
      const candle = s.kind === "candlestick" ? { open, high, low, rows } : undefined;
      // a pie slice has its share in the open slot
      const slice = s.kind === "pie" ? { share: open } : undefined;
      // a heatmap's high, low and rows are its block's max, min and count
      const cell = d.heat && { ...cellOf(d, index), min: low, max: high, count: rows };
      hits.push({ series, name: s.name, color: css(s.color), kind: s.kind, index, x, y, px, py, ...candle, ...cell, ...slice });
    }
    const anchor = hits[Math.max(result.nearest, 0)];
    const event: HoverEvent = { mode: mode ? "solo" : "grouped", x: anchor.x, px: pos.x, py: pos.y, hits, nearest: result.nearest };
    box ??= createBox(container);
    const b = box;
    safe(() => {
      if (tooltip.render) tooltip.render(event, b);
      else {
        // a heatmap's header is its column, not the block's centre
        const at = typeof anchor.column === "number" ? anchor.column : anchor.x;
        const category = d.axis === "category" ? d.categories[d.heat ? anchor.index % d.heat.columns : Math.round(anchor.x)] : undefined;
        fillBox(b, { ...event, x: at }, tooltip, { axis: d.axis, tz: d.tz, category, index: anchor.index }, d.series.map((s) => s.unit));
      }
    });
    placeBox(box, container, canvas, pos.x, pos.y);
    shown = true;
    safe(() => onHover?.(event));
  };

  const request = (): void => {
    dirty = true;
    frame ??= requestAnimationFrame(() => {
      frame = null;
      if (dirty) query(); // the draw hook already answered when a draw came first
    });
  };

  const local = (e: PointerEvent) => {
    const r = canvas.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const onMove = (e: PointerEvent): void => {
    if (e.pointerType === "touch") return;
    // the interact entry may attach after this one: pick its channel up when it appears
    const c = (canvas as unknown as Record<symbol, GestureChannel | undefined>)[Symbol.for("oviyan.gesture")];
    if (c !== channel) {
      unlisten();
      unlisten = c?.onGesture((active) => {
        dragging = active;
        if (active) hide();
        else request();
      }) ?? (() => {});
      channel = c;
    }
    pinned = false;
    pos = local(e);
    request();
  };
  const onLeave = (e: PointerEvent): void => {
    if (e.pointerType === "touch" || pinned) return;
    pos = null;
    hide();
  };
  const onKey = (e: KeyboardEvent): void => {
    if (e.key === "Escape") dismiss();
  };
  const onOutside = (e: Event): void => {
    if (pinned && e.target !== canvas) dismiss();
  };

  const off = control.onDraw(() => {
    overlay.show(null); // a rebuild leaves nothing of the old overlay
    if (!pos) return;
    if (pinned && chart.getViewport().seq !== seq) return dismiss(); // the data under a pinned tooltip moved
    query();
  });
  const bound: [string, (e: never) => void][] = [
    ["pointermove", onMove],
    ["pointerleave", onLeave],
    ["keydown", onKey],
    ["contextmenu", (e: Event) => e.preventDefault()], // a long press must not open the menu
  ];
  const at = (pin: boolean) => (x: number, y: number): void => {
    pos = { x, y };
    pinned = pin;
    request();
  };
  const offTouch = attachTouch(canvas, { start: at(false), move: at(false), end: dismiss, pinTap: at(true) });
  const userSelect = canvas.style.userSelect;
  canvas.style.userSelect = "none"; // a long press must not select text
  for (const [type, fn] of bound) canvas.addEventListener(type, fn as EventListener);
  document.addEventListener?.("pointerdown", onOutside);
  document.addEventListener?.("keydown", onKey);

  return () => {
    for (const [type, fn] of bound) canvas.removeEventListener(type, fn as EventListener);
    document.removeEventListener?.("pointerdown", onOutside);
    document.removeEventListener?.("keydown", onKey);
    off();
    offTouch();
    unlisten();
    canvas.style.userSelect = userSelect;
    if (frame !== null) cancelAnimationFrame(frame);
    frame = null;
    overlay.remove();
    box?.remove();
    if (!touchAction && canvas.style.touchAction === "pan-y") canvas.style.touchAction = "";
    pos = null;
    if (shown) safe(() => read().onHover?.(null));
  };
}
