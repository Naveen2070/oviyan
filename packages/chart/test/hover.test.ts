// The hover entry with the real wasm and the fake page: events are plain objects fired at the plot
// canvas, frames run by the fake's tick.
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChartOptions, HoverEvent, TooltipOptions } from "../src/options.ts";
import { canvasOf, descendants, fakeDom, type FakeElement } from "./doubles.ts";

const wasm = () => readFileSync(new URL("../src/wasm/oviyan_ffi_bg.wasm", import.meta.url));

async function setup() {
  vi.resetModules();
  const dom = fakeDom();
  const bridge = await import("../src/bridge.ts");
  const chart = await import("../src/chart.ts");
  const hover = await import("../src/hover/index.ts");
  const format = await import("../src/hover/format.ts");
  const box = await import("../src/hover/box.ts");
  bridge.initFromBytes(wasm());
  return { dom, bridge, ...chart, ...hover, ...format, ...box };
}
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const data = (): ChartOptions["series"] => [
  { type: "line", name: "a", x: [0, 1, 2, 3, 4], y: [1, 3, 2, 5, 4] },
  { type: "line", name: "b", x: [0, 1, 2, 3, 4], y: [2, 2, 3, 3, 4] },
];

async function started(extra: Partial<ChartOptions> = {}, tooltip: TooltipOptions = {}) {
  const t = await setup();
  const box = t.dom.container();
  const chart = t.createChart(box, { series: data(), ...extra });
  t.dom.tick();
  const canvas = canvasOf(box);
  canvas.rect = { left: 100, top: 50, width: 320, height: 180 };
  box.rect = { left: 100, top: 50, width: 320, height: 180 };
  const state = { tooltip, onHover: vi.fn<(e: HoverEvent | null) => void>() };
  const detach = t.attachHover(chart, () => state);
  const view = t.viewportControl(chart).getView()!;
  /** Page coordinates of a plot fraction (x) and the plot's middle (y). */
  const at = (f: number): [number, number] => [100 + view.plot.left + f * view.plot.width, 50 + view.plot.top + view.plot.height / 2];
  const pointer = (type: string, [clientX, clientY]: [number, number], extra: object = {}) =>
    canvas.fire(type, { type, pointerId: 1, pointerType: "mouse", isPrimary: true, clientX, clientY, button: 0, ...extra });
  const overlay = () => descendants(box).find((e) => e.tag === "canvas" && e.attributes["aria-hidden"] === "true" && e.attributes.role !== "img");
  const tip = () => descendants(box).find((e) => e.className === t.HOVER_CLASS);
  return { ...t, box, chart, canvas, detach, state, at, pointer, overlay, tip, view };
}

const text = (e: FakeElement): string => [e.textContent, ...e.children.map(text)].join("|");
const clears = (e: FakeElement | undefined) => e?.calls.filter((c) => c[0] === "clearRect").length ?? 0;

describe("mouse", () => {
  it("shows the box and calls onHover once per frame", async () => {
    const t = await started();
    t.pointer("pointermove", t.at(0.5));
    t.pointer("pointermove", t.at(0.52));
    expect(t.state.onHover).not.toHaveBeenCalled();
    t.dom.tick();
    expect(t.state.onHover).toHaveBeenCalledTimes(1);
    const event = t.state.onHover.mock.calls[0][0]!;
    expect(event.mode).toBe("grouped");
    expect(event.hits.map((h) => h.name)).toEqual(["a", "b"]);
    expect(t.tip()!.style.display).toBe("");
    expect(text(t.tip()!)).toContain("a: ");
    expect(t.overlay()).toBeDefined();
  });

  it("survives a throwing callback and still draws", async () => {
    const t = await started();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    t.state.onHover.mockImplementation(() => {
      throw new Error("host bug");
    });
    t.pointer("pointermove", t.at(0.5));
    expect(() => t.dom.tick()).not.toThrow();
    expect(warn).toHaveBeenCalled();
    expect(t.tip()!.style.display).toBe("");
    warn.mockRestore();
  });

  it("hides on leave and calls onHover(null)", async () => {
    const t = await started();
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    t.pointer("pointerleave", t.at(0.5));
    expect(t.tip()!.style.display).toBe("none");
    expect(t.state.onHover).toHaveBeenLastCalledWith(null);
  });

  it("hides on Escape", async () => {
    const t = await started();
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    t.canvas.fire("keydown", { key: "Escape" });
    expect(t.tip()!.style.display).toBe("none");
    expect(t.state.onHover).toHaveBeenLastCalledWith(null);
  });

  it("runs the query after the base draw in the same frame", async () => {
    const t = await started();
    const base = () => t.canvas.calls.filter((c) => c[0] === "clearRect").length;
    const before = base();
    const seen: number[] = [];
    const real = t.bridge.Bridge.prototype.hitTest;
    vi.spyOn(t.bridge.Bridge.prototype, "hitTest").mockImplementation(function (this: object, ...a: [number, number, 0 | 1]) {
      seen.push(base());
      return real.apply(this as never, a);
    });
    t.chart.update({ series: [{ type: "line", name: "a", x: [0, 1, 2], y: [1, 2, 3] }] });
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    expect(seen.length).toBeGreaterThan(0);
    expect(seen.every((n) => n > before)).toBe(true);
  });

  it("clears the overlay on a rebuild and follows a dpr change", async () => {
    const t = await started();
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    const before = clears(t.overlay());
    t.chart.update({ series: [{ type: "line", name: "a", x: [0, 1, 2], y: [1, 2, 3] }] });
    t.dom.tick();
    expect(clears(t.overlay())).toBeGreaterThan(before);
    t.dom.ratioChanged(2);
    t.dom.tick();
    expect(t.overlay()!.width).toBe(t.canvas.width);
  });

  it("is grouped by default and solo when asked", async () => {
    const g = await started();
    g.pointer("pointermove", g.at(0.5));
    g.dom.tick();
    expect(g.state.onHover.mock.calls[0][0]!.hits).toHaveLength(2);
    const s = await started({}, { mode: "solo" });
    s.pointer("pointermove", s.at(0.5));
    s.dom.tick();
    const event = s.state.onHover.mock.calls[0][0]!;
    expect(event.mode).toBe("solo");
    expect(event.hits).toHaveLength(1);
  });

  it("gives formatY and render the series and the event, and runs render every update", async () => {
    const formatY = vi.fn((y: number) => `<${y}>`);
    const t = await started({}, { formatY });
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    expect(formatY).toHaveBeenCalledWith(expect.any(Number), expect.objectContaining({ name: "a", index: 0 }));
    expect(text(t.tip()!)).toContain("a: <");
    const render = vi.fn();
    t.state.tooltip = { render };
    t.pointer("pointermove", t.at(0.4));
    t.dom.tick();
    t.pointer("pointermove", t.at(0.6));
    t.dom.tick();
    expect(render).toHaveBeenCalledTimes(2);
    expect(render.mock.calls[0][0].hits.length).toBe(2);
    expect(render.mock.calls[0][1]).toBe(t.tip());
  });

  it("reads the latest tooltip object on the next pointer event", async () => {
    const t = await started();
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    t.state.tooltip = { mode: "solo" };
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    expect(t.state.onHover.mock.calls.at(-1)![0]!.mode).toBe("solo");
  });

  it("sets box text with textContent only", async () => {
    const t = await started({ series: [{ type: "line", name: "<img onerror=x>", x: [0, 1, 2], y: [1, 2, 3] }] });
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    expect(text(t.tip()!)).toContain("<img onerror=x>: ");
    expect(descendants(t.tip()!).every((e) => e.tag !== "img")).toBe(true);
  });

  it("flips the box left or above at the container edge", async () => {
    const t = await started();
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    const tip = t.tip()!;
    Object.assign(tip, { offsetWidth: 100, offsetHeight: 40 });
    t.pointer("pointermove", t.at(0.97)); // near the right edge of the 320 px container
    t.dom.tick();
    const [left, top] = [parseFloat(tip.style.left), parseFloat(tip.style.top)];
    expect(left + 100).toBeLessThanOrEqual(320);
    t.pointer("pointermove", [100 + t.view.plot.left + 5, 50 + 175]);
    t.dom.tick();
    expect(top).toBeGreaterThanOrEqual(0);
  });

  it("never captures a pointer nor prevents a default", async () => {
    const t = await started();
    const prevent = vi.fn();
    for (const type of ["pointerdown", "pointermove", "pointerup"]) t.pointer(type, t.at(0.5), { preventDefault: prevent });
    t.dom.tick();
    expect(t.canvas.captured.size).toBe(0);
    expect(prevent).not.toHaveBeenCalled();
  });

  it("removes the overlay canvas, the box and every listener on detach", async () => {
    const t = await started();
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    t.detach();
    expect(t.overlay()).toBeUndefined();
    expect(t.tip()).toBeUndefined();
    expect(Object.values(t.canvas.listeners).every((s) => s.size === 0)).toBe(true);
    t.pointer("pointermove", t.at(0.5));
    expect(t.dom.pendingFrames()).toBe(0);
  });
});

describe("touch", () => {
  const touch = { pointerType: "touch" };

  it("pins on a tap, moves on a second tap and dismisses on a tap outside", async () => {
    const t = await started();
    vi.spyOn(performance, "now").mockReturnValue(1000);
    const tap = (p: [number, number]) => {
      t.pointer("pointerdown", p, touch);
      t.pointer("pointerup", p, touch);
      t.dom.tick();
    };
    tap(t.at(0.3));
    expect(t.tip()!.style.display).toBe("");
    const first = t.state.onHover.mock.calls.at(-1)![0]!;
    tap(t.at(0.8));
    const second = t.state.onHover.mock.calls.at(-1)![0]!;
    expect(second.x).toBeGreaterThan(first.x);
    t.pointer("pointermove", t.at(0.1), touch); // a touch move does not follow
    t.dom.tick();
    expect(t.state.onHover.mock.calls.at(-1)![0]!.x).toBe(second.x);
    tap([101, 51]); // the corner: no plot there
    expect(t.tip()!.style.display).toBe("none");
    expect(t.state.onHover).toHaveBeenLastCalledWith(null);
  });

  it("a pinned tooltip drops a series hidden from the legend by keyboard, stays pinned, and keeps the viewport seq", async () => {
    const t = await started();
    vi.spyOn(performance, "now").mockReturnValue(1000);
    const p = t.at(0.5);
    t.pointer("pointerdown", p, touch);
    t.pointer("pointerup", p, touch);
    t.dom.tick();
    expect(t.state.onHover.mock.calls.at(-1)![0]!.hits.map((h) => h.name)).toEqual(["a", "b"]);
    const seq = t.chart.getViewport().seq;
    t.viewportControl(t.chart).toggleSeries(1, false); // what Enter or Space on the second entry calls
    t.dom.tick();
    const after = t.state.onHover.mock.calls.at(-1)![0]!;
    expect(after.hits.map((h) => h.name)).toEqual(["a"]); // still pinned, no longer lists "b"
    expect(t.tip()!.style.display).toBe("");
    expect(t.chart.getViewport().seq).toBe(seq); // a toggle is not a viewport change
    t.viewportControl(t.chart).toggleSeries(1, false); // show it again
    t.dom.tick();
    expect(t.state.onHover.mock.calls.at(-1)![0]!.hits.map((h) => h.name)).toEqual(["a", "b"]);
  });

  it("does not pin when the finger moves 8 px or the press is long", async () => {
    vi.useFakeTimers();
    const t = await started();
    const [x, y] = t.at(0.5);
    t.pointer("pointerdown", [x, y], touch);
    t.pointer("pointermove", [x + 9, y], touch);
    t.pointer("pointerup", [x + 9, y], touch);
    t.dom.tick();
    expect(t.state.onHover).not.toHaveBeenCalled();
    t.pointer("pointerdown", [x, y], touch);
    vi.advanceTimersByTime(400);
    t.dom.tick();
    t.pointer("pointerup", [x, y], touch);
    t.dom.tick();
    expect(t.state.onHover).toHaveBeenLastCalledWith(null); // the follow began and ended: no pin
  });

  it("a hold of 350 ms under 8 px fires start", async () => {
    vi.useFakeTimers();
    const t = await started();
    const [x, y] = t.at(0.5);
    t.pointer("pointerdown", [x, y], touch);
    t.pointer("pointermove", [x + 7, y], touch);
    vi.advanceTimersByTime(349);
    t.dom.tick();
    expect(t.state.onHover).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    t.dom.tick();
    expect(t.tip()!.style.display).toBe("");
  });

  it("movement over 8 px before 350 ms cancels the hold", async () => {
    vi.useFakeTimers();
    const t = await started();
    const [x, y] = t.at(0.5);
    t.pointer("pointerdown", [x, y], touch);
    t.pointer("pointermove", [x + 8, y], touch);
    vi.advanceTimersByTime(500);
    t.dom.tick();
    expect(t.state.onHover).not.toHaveBeenCalled();
  });

  async function following() {
    vi.useFakeTimers();
    const t = await started();
    const [x, y] = t.at(0.2);
    t.pointer("pointerdown", [x, y], touch);
    vi.advanceTimersByTime(350);
    t.dom.tick();
    return { ...t, x, y };
  }

  it("follow moves the box with the finger and lifting ends it", async () => {
    const t = await following();
    const first = t.state.onHover.mock.calls.at(-1)![0]!;
    const prevent = vi.fn();
    t.canvas.fire("touchmove", { cancelable: true, preventDefault: prevent });
    expect(prevent).toHaveBeenCalled();
    t.pointer("pointermove", t.at(0.8), touch);
    t.dom.tick();
    expect(t.state.onHover.mock.calls.at(-1)![0]!.x).toBeGreaterThan(first.x);
    t.pointer("pointerup", t.at(0.8), touch);
    expect(t.tip()!.style.display).toBe("none");
    expect(t.state.onHover).toHaveBeenLastCalledWith(null);
    const after = vi.fn();
    t.canvas.fire("touchmove", { cancelable: true, preventDefault: after });
    expect(after).not.toHaveBeenCalled();
  });

  it("does not prevent an uncancelable touchmove", async () => {
    const t = await following();
    const prevent = vi.fn();
    t.canvas.fire("touchmove", { cancelable: false, preventDefault: prevent });
    expect(prevent).not.toHaveBeenCalled();
  });

  it("pointercancel ends the follow", async () => {
    const t = await following();
    t.pointer("pointercancel", [t.x, t.y], touch);
    expect(t.state.onHover).toHaveBeenLastCalledWith(null);
  });

  it("a second pointer ends the follow and the pinch takes over", async () => {
    const t = await following();
    t.pointer("pointerdown", t.at(0.6), { ...touch, pointerId: 2, isPrimary: false });
    expect(t.state.onHover).toHaveBeenLastCalledWith(null);
    t.pointer("pointermove", t.at(0.9), touch);
    t.dom.tick();
    expect(t.state.onHover).toHaveBeenLastCalledWith(null);
  });

  it("the context menu is suppressed while a tooltip is enabled", async () => {
    const t = await started();
    const prevent = vi.fn();
    t.canvas.fire("contextmenu", { preventDefault: prevent });
    expect(prevent).toHaveBeenCalled();
    expect(t.canvas.style.userSelect).toBe("none");
    t.detach();
    expect(t.canvas.style.userSelect).not.toBe("none");
  });

  it("a hold takes the pointer from a pending pan", async () => {
    const claim = vi.fn();
    const t = await started();
    (t.canvas as unknown as Record<symbol, unknown>)[Symbol.for("oviyan.gesture")] = { claim, onGesture: () => () => {} };
    vi.useFakeTimers();
    t.pointer("pointerdown", t.at(0.5), touch);
    vi.advanceTimersByTime(350);
    expect(claim).toHaveBeenCalledWith(1);
  });

  it("with interactive off the hover entry sets touch-action pan-y and restores it on detach", async () => {
    const t = await started();
    expect(t.canvas.style.touchAction).toBe("pan-y");
    t.detach();
    expect(t.canvas.style.touchAction).toBe("");
  });

  it("onGesture(true) hides the mouse tooltip and (false) shows it again", async () => {
    const t = await started();
    let fn = (_: boolean) => {};
    (t.canvas as unknown as Record<symbol, unknown>)[Symbol.for("oviyan.gesture")] = { claim() {}, onGesture: (f: (a: boolean) => void) => ((fn = f), () => {}) };
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    expect(t.tip()!.style.display).toBe("");
    fn(true);
    expect(t.tip()!.style.display).toBe("none");
    t.pointer("pointermove", t.at(0.6));
    t.dom.tick();
    expect(t.tip()!.style.display).toBe("none");
    fn(false);
    t.dom.tick();
    expect(t.tip()!.style.display).toBe("");
  });
});

describe("format", () => {
  it("formats x by axis", async () => {
    const { defaultFormatX } = await setup();
    const ms = Date.UTC(2026, 0, 1, 0, 0, 0);
    expect(defaultFormatX(ms, { axis: "time", tz: "Asia/Kolkata", index: 0 })).toBe("2026-01-01 05:30:00");
    expect(defaultFormatX(ms, { axis: "time", index: 0 })).toBe("2026-01-01 00:00:00");
    expect(defaultFormatX(2.5, { axis: "value", index: 0 })).toBe("2.5");
    expect(defaultFormatX(0.1 + 0.2, { axis: "value", index: 0 })).toBe("0.3");
    expect(defaultFormatX(1, { axis: "category", category: "feb", index: 1 })).toBe("feb");
  });
});

describe("bundle", () => {
  it("is not imported by the core entry", () => {
    const src = readFileSync(new URL("../src/index.ts", import.meta.url), "utf8");
    expect(src).not.toMatch(/hover/);
  });
});

describe("candlestick", () => {
  it("reports open, high, low and close", async () => {
    const t = await started({ series: [{ type: "candlestick", name: "p", x: [0, 1, 2], open: [2, 4, 3.5], high: [5, 6, 7], low: [1, 3, 3], y: [4, 3.5, 6] }] });
    t.pointer("pointermove", t.at(0.5));
    t.dom.tick();
    const hit = t.state.onHover.mock.calls[0][0]!.hits[0];
    expect(hit).toMatchObject({ kind: "candlestick", index: 1, open: 4, high: 6, low: 3, y: 3.5, rows: 1 });
    expect(text(t.tip()!)).toContain("p: O 4  H 6  L 3  C 3.5");
    expect(text(t.tip()!)).not.toContain("rows");
  });
});

describe("heatmap", () => {
  const series = (extra: object = {}): ChartOptions["series"] => [{ type: "heatmap", name: "load", columns: 2, y: [1, 2, 3, 4], ...extra } as ChartOptions["series"][number]];

  it("names the row and column of a cell", async () => {
    const t = await started({ series: series({ rows: ["Mon", "Tue"] }), xAxis: { categories: ["am", "pm"] } });
    t.pointer("pointermove", [350, 150]); // the right column, the lower row
    t.dom.tick();
    const hit = t.state.onHover.mock.calls[0][0]!.hits[0];
    expect(hit).toMatchObject({ kind: "heatmap", row: "Tue", column: "pm", y: 4, count: 1, min: 4, max: 4 });
    expect(hit.open).toBeUndefined();
    expect(text(t.tip()!)).toContain("pm");
    expect(text(t.tip()!)).toContain("Tue: 4");
  });

  it("gives numbered rows and columns their positions", async () => {
    const t = await started({ series: series({ x: { start: 10, step: 5 }, rows: { start: 100, step: 50 } }) });
    t.pointer("pointermove", [350, 90]); // the right column; numbered rows rise, so the upper one
    t.dom.tick();
    const hit = t.state.onHover.mock.calls[0][0]!.hits[0];
    expect(hit).toMatchObject({ row: 150, column: 15, x: 15, y: 4 });
  });
});

describe("pie", () => {
  it("shows the slice name, its value and share", async () => {
    const formatX = vi.fn(() => "x");
    const t = await started(
      { series: [{ type: "pie", names: ["<b>", "rest"], y: [3, 1] }], legend: false },
      { formatX, formatY: (v) => v + " kWh" },
    );
    // no view: a pie has nothing to zoom. Right of the centre is the first slice, which covers
    // three quarters from 12 o'clock
    const style = t.canvas.style as unknown as Record<string, string>;
    t.pointer("pointermove", [100 + parseFloat(style.width) / 2 + 30, 50 + parseFloat(style.height) / 2]);
    t.dom.tick();
    const event = t.state.onHover.mock.calls[0]![0]!;
    expect(event.hits).toHaveLength(1);
    expect(event.hits[0]).toMatchObject({ series: 0, name: "<b>", kind: "pie", index: 0, y: 3, share: 0.75 });
    expect(event.hits[0]!.open).toBeUndefined();
    expect(text(t.tip()!)).toContain("<b>");
    expect(text(t.tip()!)).toContain("3 kWh (75%)");
    expect(formatX).not.toHaveBeenCalled();
  });
});

describe("pie tooltip percent", () => {
  it("shows 1% for a value that is exactly 1% of the total", async () => {
    const t = await setup();
    const box = t.dom.container();
    t.fillBox(
      box as unknown as HTMLElement,
      { mode: "grouped", x: 0, px: 0, py: 0, nearest: 0, hits: [{ series: 0, name: "b", color: "#000", kind: "pie", index: 1, x: 0, y: 1, px: 0, py: 0, share: Math.fround(0.01) }] },
      {},
      { axis: "value", index: 0 },
      [],
    );
    expect(text(box)).toContain("(1%)");
  });
});
