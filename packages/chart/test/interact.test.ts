// The input layer with the real wasm and the fake page: events are plain objects fired at the
// plot canvas, frames run by a manual stub. Windows and events are asserted, never frame counts.
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChartOptions, ViewportEvent } from "../src/options.ts";
import { canvasOf, type FakeContainer, type FakeElement } from "./doubles.ts";
import { fakeDom } from "./doubles.ts";

const wasm = () => readFileSync(new URL("../src/wasm/oviyan_ffi_bg.wasm", import.meta.url));

async function setup() {
  vi.resetModules();
  const dom = fakeDom();
  const queue = new Map<number, () => void>();
  let id = 0;
  vi.stubGlobal("requestAnimationFrame", (f: () => void) => {
    queue.set(++id, f);
    return id;
  });
  vi.stubGlobal("cancelAnimationFrame", (n: number) => void queue.delete(n));
  const bridge = await import("../src/bridge.ts");
  const chart = await import("../src/chart.ts");
  const interact = await import("../src/interact/index.ts");
  bridge.initFromBytes(wasm());
  const flush = () => {
    const due = [...queue.values()];
    queue.clear();
    due.forEach((f) => f());
  };
  return { dom, flush, ...chart, ...interact };
}
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const data = (n = 100): ChartOptions["series"] => [
  { type: "line", x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, (_, i) => (i * 7) % 13) },
];

/** A drawn, interactive line chart in a 320x180 box placed at (100, 50) of the page. */
async function started(extra: Partial<ChartOptions> = {}, attach: Parameters<typeof import("../src/interact/index.ts").attachInteraction>[1] = {}) {
  const t = await setup();
  const log: ViewportEvent[] = [];
  const box = t.dom.container();
  const chart = t.createChart(box, { series: data(), onViewportChange: (e) => log.push(e), ...extra });
  t.flush();
  const canvas = canvasOf(box);
  canvas.rect = { left: 100, top: 50, width: 320, height: 180 };
  const detach = t.attachInteraction(chart, attach);
  const read = t.viewportControl(chart).getView(); // null for a bar chart
  const view = read ?? { plot: { left: 0, top: 0, width: 200, height: 100 }, x: { min: 0, max: 1 }, y: [] };
  /** The page x of a plot fraction. */
  const at = (fraction: number) => 100 + view.plot.left + fraction * view.plot.width;
  return { ...t, chart, box, canvas, log, detach, view, at };
}

const wheel = (canvas: FakeElement, clientX: number, deltaY: number) => {
  const event = { clientX, deltaY, deltaMode: 0, preventDefault: vi.fn() };
  canvas.fire("wheel", event);
  return event;
};
const pointer = (canvas: FakeElement, type: string, clientX: number, extra = {}) =>
  canvas.fire(type, { type, clientX, pointerId: 1, pointerType: "mouse", button: 0, ...extra });

describe("wheel", () => {
  it("zooms in around the cursor, stopping the page scroll", async () => {
    const { chart, canvas, flush, at } = await started();
    const x = at(0.25); // data about 25
    const event = wheel(canvas, x, -200);
    flush();
    expect(event.preventDefault).toHaveBeenCalled();
    const { min, max } = chart.getViewport();
    expect(max - min).toBeLessThan(99);
    expect((25 - min) / (max - min)).toBeCloseTo(0.25, 1); // the point under the cursor stays under it
    expect(canvas.listenerOptions.wheel).toEqual({ passive: false });
  });

  it("zooms out again, up to the whole data", async () => {
    const { chart, canvas, flush, at } = await started();
    wheel(canvas, at(0.5), -400);
    flush();
    for (let i = 0; i < 30; i++) wheel(canvas, at(0.5), 400);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
  });

  it("ends a burst after it goes quiet, with one final event", async () => {
    vi.useFakeTimers();
    const { canvas, flush, log, at } = await started();
    wheel(canvas, at(0.5), -100);
    flush();
    wheel(canvas, at(0.5), -100);
    flush();
    expect(log.map((e) => e.final)).toEqual([false, false]);
    vi.advanceTimersByTime(200);
    flush();
    expect(log.map((e) => e.final)).toEqual([false, false, true]);
    expect(log[2].seq).toBe(log[1].seq);
  });
});

describe("drag", () => {
  it("pans the window against the drag and keeps its width, then closes the gesture", async () => {
    const { chart, canvas, flush, log, view, at } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    log.length = 0;
    pointer(canvas, "pointerdown", at(0.5));
    pointer(canvas, "pointermove", at(0.5) + view.plot.width / 4); // a quarter of the plot to the right
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 10, max: 50 });
    pointer(canvas, "pointerup", at(0.5) + view.plot.width / 4);
    flush();
    expect(log.map((e) => e.final)).toEqual([false, true]);
    expect(canvas.captured.size).toBe(0);
  });

  it("does nothing for a click and for another button", async () => {
    const { chart, canvas, flush, log, at } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    log.length = 0;
    pointer(canvas, "pointerdown", at(0.5));
    pointer(canvas, "pointerup", at(0.5));
    pointer(canvas, "pointerdown", at(0.5), { button: 2 });
    pointer(canvas, "pointermove", at(0.9));
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 20, max: 60 });
    expect(log).toEqual([]);
  });

  it("cannot pan past the data", async () => {
    const { chart, canvas, flush, view, at } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    pointer(canvas, "pointerdown", at(0.5));
    pointer(canvas, "pointermove", at(0.5) - view.plot.width * 5);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 59, max: 99 });
  });
});

describe("double click", () => {
  it("goes back to the whole data, or to defaultViewport", async () => {
    const { chart, canvas, flush } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    canvas.fire("dblclick", {});
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });

    const d = await started({ defaultViewport: { min: 10, max: 30 } });
    d.chart.setViewport({ min: 50, max: 80 });
    d.flush();
    d.canvas.fire("dblclick", {});
    d.flush();
    expect(d.chart.getViewport()).toMatchObject({ min: 10, max: 30 });
  });
});

describe("attaching", () => {
  it("leaves the legend canvas alone", async () => {
    const two = [...data(), { type: "line" as const, y: [1, 2, 3] }];
    const { box, chart, flush } = await started({ series: two });
    const all = (e: FakeElement): FakeElement[] => [e, ...e.children.flatMap(all)];
    const legend = all(box as FakeContainer).find((e) => e.attributes["aria-label"] === "legend");
    expect(legend).toBeDefined();
    wheel(legend!, 200, -300);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    expect(Object.values(legend!.listeners).every((s) => s.size === 0)).toBe(true);
  });

  it("sets touch-action while on and restores it, and removes every listener when turned off", async () => {
    const { chart, canvas, flush, detach, at } = await started();
    expect(canvas.style.touchAction).toBe("pan-y");
    detach();
    expect(canvas.style.touchAction).toBeUndefined();
    expect(Object.values(canvas.listeners).every((s) => s.size === 0)).toBe(true);
    wheel(canvas, at(0.5), -300);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
  });

  it("positions a static container for the overlays and gives it back, leaving a positioned one alone", async () => {
    vi.stubGlobal("getComputedStyle", (el: FakeElement) => ({ position: el.style.position || "static" }));
    const a = await started();
    expect(a.box.style.position).toBe("relative");
    a.detach();
    expect(a.box.style.position).toBeUndefined();
    vi.resetModules();
    const t = await setup();
    const box = t.dom.container();
    box.style.position = "absolute";
    const chart = t.createChart(box, { series: data() });
    t.flush();
    t.attachInteraction(chart)();
    expect(box.style.position).toBe("absolute");
  });

  it("closes a gesture still open when turned off", async () => {
    const { canvas, flush, log, detach, at } = await started();
    pointer(canvas, "pointerdown", at(0.5));
    wheel(canvas, at(0.5), -300);
    flush();
    detach();
    flush();
    expect(log.at(-1)?.final).toBe(true);
  });

  it("zooms a bar chart with the wheel, and does nothing for a handle that is not a chart", async () => {
    const { canvas, flush, at, chart } = await started({ series: [{ type: "bar", x: Array.from({ length: 40 }, (_, i) => i), y: Array.from({ length: 40 }, (_, i) => i % 9) }], xAxis: { type: "value" } });
    const event = wheel(canvas, at(0.5), -300);
    flush();
    expect(event.preventDefault).toHaveBeenCalled();
    const { min, max } = chart.getViewport();
    expect(max - min).toBeLessThan(40);
    const { attachInteraction } = await import("../src/interact/index.ts");
    expect(() => attachInteraction({} as never)()).not.toThrow();
  });
});

const all = (e: FakeElement): FakeElement[] => [e, ...e.children.flatMap(all)];
const find = (box: FakeElement, pick: (e: FakeElement) => boolean) => all(box).find(pick);
const hidden = (e: FakeElement) => (e as unknown as { hidden: boolean }).hidden;

describe("drag box", () => {
  it("zooms to the box on release, with a selection shown meanwhile", async () => {
    const { chart, box, canvas, flush, log, view, at } = await started({}, { drag: "zoom" });
    const w = view.plot.width;
    pointer(canvas, "pointerdown", at(0.25));
    pointer(canvas, "pointermove", at(0.5));
    const overlay = find(box, (e) => e.tag === "div" && e.style.pointerEvents === "none");
    expect(overlay).toBeDefined();
    expect(parseFloat(overlay!.style.width)).toBeCloseTo(w / 4, 0);
    pointer(canvas, "pointerup", at(0.5));
    flush();
    expect(find(box, (e) => e.style.pointerEvents === "none")).toBeUndefined();
    const got = chart.getViewport();
    expect(got.min).toBeCloseTo(99 * 0.25, 0);
    expect(got.max).toBeCloseTo(99 * 0.5, 0);
    expect(log.at(-1)?.final).toBe(true);
  });

  it("does nothing under the minimum width, and shift swaps it for a pan", async () => {
    const { chart, canvas, flush, log, at } = await started({}, { drag: "zoom" });
    pointer(canvas, "pointerdown", at(0.5));
    pointer(canvas, "pointerup", at(0.5) + 5);
    flush();
    expect(log).toEqual([]);
    chart.setViewport({ min: 20, max: 60 });
    flush();
    pointer(canvas, "pointerdown", at(0.5), { shiftKey: true }); // pan, not box
    pointer(canvas, "pointermove", at(0.5) + 50, { shiftKey: true });
    flush();
    expect(chart.getViewport().min).toBeLessThan(20);
    pointer(canvas, "pointerup", at(0.5) + 50);
    const d = await started({}, {}); // drag "pan" by default: shift draws the box
    pointer(d.canvas, "pointerdown", d.at(0.25), { shiftKey: true });
    pointer(d.canvas, "pointermove", d.at(0.5), { shiftKey: true });
    pointer(d.canvas, "pointerup", d.at(0.5), { shiftKey: true });
    d.flush();
    expect(d.chart.getViewport().max).toBeCloseTo(99 * 0.5, 0);
  });

  it("is cancelled by Escape and by a cancelled pointer, and a touch never boxes", async () => {
    const { chart, box, canvas, flush, at } = await started({}, { drag: "zoom" });
    pointer(canvas, "pointerdown", at(0.25));
    pointer(canvas, "pointermove", at(0.5));
    canvas.fire("keydown", { key: "Escape", preventDefault: vi.fn() });
    expect(find(box, (e) => e.style.pointerEvents === "none")).toBeUndefined();
    pointer(canvas, "pointerup", at(0.5));
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    pointer(canvas, "pointerdown", at(0.25));
    pointer(canvas, "pointercancel", at(0.5));
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    chart.setViewport({ min: 20, max: 60 });
    flush();
    pointer(canvas, "pointerdown", at(0.5), { pointerType: "touch" });
    pointer(canvas, "pointermove", at(0.75), { pointerType: "touch" });
    flush();
    expect(chart.getViewport().min).toBeLessThan(20); // it panned
    expect(find(box, (e) => e.style.pointerEvents === "none")).toBeUndefined();
  });
});

describe("gated pan (tooltip)", () => {
  const touch = { pointerType: "touch" };
  type Channel = { onGesture(f: (a: boolean) => void): () => void; claim(id: number): void };
  const gesture = (canvas: FakeElement) => (canvas as unknown as Record<symbol, Channel | undefined>)[Symbol.for("oviyan.gesture")];

  it("without tooltip a pan starts on the first move", async () => {
    const { chart, canvas, flush, at } = await started({}, {});
    chart.setViewport({ min: 20, max: 60 });
    flush();
    pointer(canvas, "pointerdown", at(0.5), touch);
    pointer(canvas, "pointermove", at(0.5) + 1, touch);
    flush();
    expect(chart.getViewport().min).not.toBe(20);
  });

  it("with tooltip 7 px is not a pan and 8 px is", async () => {
    const { chart, canvas, flush, at } = await started({}, { tooltip: true });
    chart.setViewport({ min: 20, max: 60 });
    flush();
    const events: boolean[] = [];
    gesture(canvas)!.onGesture((a) => events.push(a));
    pointer(canvas, "pointerdown", at(0.5), touch);
    pointer(canvas, "pointermove", at(0.5) + 7, touch);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 20, max: 60 });
    expect(events).toEqual([]);
    pointer(canvas, "pointermove", at(0.5) + 8, touch);
    flush();
    expect(chart.getViewport().min).toBeLessThan(20);
    expect(events).toEqual([true]);
    pointer(canvas, "pointerup", at(0.5) + 8, touch);
    expect(events).toEqual([true, false]);
  });

  it("claim cancels a pending pan of that pointer", async () => {
    const { chart, canvas, flush, at } = await started({}, { tooltip: true });
    chart.setViewport({ min: 20, max: 60 });
    flush();
    pointer(canvas, "pointerdown", at(0.5), touch);
    gesture(canvas)!.claim(1);
    pointer(canvas, "pointermove", at(0.5) + 40, touch);
    pointer(canvas, "pointerup", at(0.5) + 40, touch);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 20, max: 60 });
  });

  it("removes the channel on detach", async () => {
    const { canvas, detach } = await started({}, { tooltip: true });
    expect(gesture(canvas)).toBeDefined();
    detach();
    expect(gesture(canvas)).toBeUndefined();
  });
});

describe("pinch", () => {
  const touch = (canvas: FakeElement, type: string, id: number, clientX: number) =>
    canvas.fire(type, { type, clientX, pointerId: id, pointerType: "touch", button: 0 });

  it("zooms by the change of distance around the midpoint, and closes when a finger lifts", async () => {
    const { chart, canvas, flush, log, at } = await started();
    touch(canvas, "pointerdown", 1, at(0.4));
    touch(canvas, "pointerdown", 2, at(0.6));
    touch(canvas, "pointermove", 1, at(0.3));
    touch(canvas, "pointermove", 2, at(0.7)); // the distance doubled
    flush();
    const { min, max } = chart.getViewport();
    expect(max - min).toBeCloseTo(99 / 2, 0);
    expect((49.5 - min) / (max - min)).toBeCloseTo(0.5, 1); // the midpoint stayed where it was
    touch(canvas, "pointerup", 2, at(0.7));
    flush();
    expect(log.at(-1)?.final).toBe(true);
    // the finger left behind does not start a pan
    touch(canvas, "pointermove", 1, at(0.9));
    flush();
    expect(chart.getViewport()).toMatchObject({ min, max });
  });

  it("follows the fingers when they move together", async () => {
    const { chart, canvas, flush, at } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    touch(canvas, "pointerdown", 1, at(0.4));
    touch(canvas, "pointerdown", 2, at(0.6));
    touch(canvas, "pointermove", 1, at(0.5));
    touch(canvas, "pointermove", 2, at(0.7)); // same distance, moved right by a tenth
    flush();
    expect(chart.getViewport().min).toBeLessThan(20);
    expect(chart.getViewport().max - chart.getViewport().min).toBeCloseTo(40, 0);
  });

  it("ignores a third finger", async () => {
    const { chart, canvas, flush, at } = await started();
    touch(canvas, "pointerdown", 1, at(0.4));
    touch(canvas, "pointerdown", 2, at(0.6));
    touch(canvas, "pointerdown", 3, at(0.9));
    touch(canvas, "pointermove", 3, at(0.1));
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
  });
});

describe("keyboard", () => {
  const key = (canvas: FakeElement, k: string, extra = {}) => {
    const e = { key: k, preventDefault: vi.fn(), ...extra };
    canvas.fire("keydown", e);
    return e;
  };

  it("makes the chart focusable and gives it back on detach", async () => {
    const { canvas, detach } = await started();
    expect(canvas.tabIndex).toBe(0);
    detach();
    expect(canvas.tabIndex).toBe(-1);
  });

  it("pans a tenth with the arrows, zooms with plus and minus, resets with Home and 0", async () => {
    const { chart, canvas, flush, log } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    log.length = 0;
    key(canvas, "ArrowRight");
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 24, max: 64 });
    key(canvas, "ArrowLeft");
    key(canvas, "ArrowLeft");
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 16, max: 56 });
    key(canvas, "+");
    flush();
    const zoomed = chart.getViewport();
    expect(zoomed.max - zoomed.min).toBeCloseTo(32, 5);
    expect((zoomed.min + zoomed.max) / 2).toBeCloseTo(36, 5);
    key(canvas, "-");
    flush();
    expect(chart.getViewport().max - chart.getViewport().min).toBeCloseTo(40, 5);
    key(canvas, "Home");
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    chart.setViewport({ min: 20, max: 60 });
    flush();
    key(canvas, "0");
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    expect(log.every((e) => e.final)).toBe(true);
  });

  it("ignores other keys and shortcuts with ctrl, meta or alt", async () => {
    const { chart, canvas, flush } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    const other = key(canvas, "a");
    key(canvas, "ArrowRight", { ctrlKey: true });
    key(canvas, "ArrowRight", { metaKey: true });
    const alt = key(canvas, "+", { altKey: true });
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 20, max: 60 });
    expect(other.preventDefault).not.toHaveBeenCalled();
    expect(alt.preventDefault).not.toHaveBeenCalled();
  });
});

describe("reset button and live region", () => {
  const parts = (box: FakeElement) => ({
    button: find(box, (e) => e.tag === "button")!,
    status: find(box, (e) => e.attributes.role === "status")!,
  });

  it("shows a button named Reset zoom only while the window is not the home window, and resets", async () => {
    const { chart, box, flush } = await started();
    const { button } = parts(box);
    expect(button.textContent).toBe("Reset zoom");
    expect(button.type).toBe("button");
    expect(hidden(button)).toBe(true);
    chart.setViewport({ min: 20, max: 60 });
    flush();
    expect(hidden(button)).toBe(false);
    button.fire("click");
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    expect(hidden(button)).toBe(true);
  });

  it("measures home from defaultViewport", async () => {
    const { chart, box, flush } = await started({ defaultViewport: { min: 10, max: 30 } });
    const { button } = parts(box);
    chart.setViewport({ min: 50, max: 80 });
    flush();
    expect(hidden(button)).toBe(false);
    chart.setViewport({ min: 10, max: 30 });
    flush();
    expect(hidden(button)).toBe(true);
  });

  it("tells the live region the range when a gesture ends, not on every frame", async () => {
    const { chart, box, flush, viewportControl } = await started();
    const { status } = parts(box);
    expect(status.attributes["aria-live"]).toBe("polite");
    expect(status.textContent).toBe("");
    const control = viewportControl(chart);
    control.change({ min: 20, max: 60 }, "set", false);
    flush();
    expect(status.textContent).toBe("");
    control.end();
    flush();
    expect(status.textContent).toBe("Showing 20 to 60");
  });

  it("prints a time axis as UTC dates and removes both parts on detach", async () => {
    const day = 86_400_000;
    const x = Array.from({ length: 50 }, (_, i) => Date.UTC(2026, 0, 1) + i * day);
    const { chart, box, flush, detach } = await started({
      series: [{ type: "line", x, y: x.map((_, i) => i % 7) }],
      xAxis: { type: "time" },
    });
    chart.setViewport({ min: Date.UTC(2026, 0, 5), max: Date.UTC(2026, 0, 20, 6, 30) });
    flush();
    expect(parts(box).status.textContent).toBe("Showing 2026-01-05 00:00 to 2026-01-20 06:30");
    detach();
    expect(find(box, (e) => e.tag === "button")).toBeUndefined();
    expect(find(box, (e) => e.attributes.role === "status")).toBeUndefined();
  });
});

describe("slider strip", () => {
  const inputs = (box: FakeElement) => all(box).filter((e) => e.tag === "input");
  const set = (el: FakeElement, value: number) => {
    (el as unknown as { value: string }).value = String(value);
    el.fire("input");
  };
  const value = (el: FakeElement) => Number((el as unknown as { value: string }).value);

  it("is off unless asked for", async () => {
    const { box } = await started();
    expect(inputs(box)).toHaveLength(0);
  });

  it("shows two named range inputs that follow the window", async () => {
    const { chart, box, flush } = await started({}, { slider: true });
    const [start, end] = inputs(box);
    expect([start.attributes["aria-label"], end.attributes["aria-label"]]).toEqual(["Window start", "Window end"]);
    expect(start.type).toBe("range");
    expect([value(start), value(end)]).toEqual([0, 1000]);
    chart.setViewport({ min: 20, max: 60 });
    flush();
    expect(value(start)).toBe(Math.round((20 / 99) * 1000));
    expect(value(end)).toBe(Math.round((60 / 99) * 1000));
  });

  it("moves the window from either input, ending the gesture on release", async () => {
    const { chart, box, flush, log } = await started({}, { slider: true });
    const [start, end] = inputs(box);
    set(start, 250);
    flush();
    expect(chart.getViewport().min).toBeCloseTo(99 * 0.25, 5);
    expect(chart.getViewport().max).toBe(99);
    set(end, 750);
    flush();
    expect(chart.getViewport().max).toBeCloseTo(99 * 0.75, 5);
    expect(log.every((e) => !e.final)).toBe(true);
    start.fire("change");
    flush();
    expect(log.at(-1)?.final).toBe(true);
  });

  it("never lets the window get narrower than the floor when the start passes the end", async () => {
    const { chart, box, flush } = await started({}, { slider: true });
    const [start, end] = inputs(box);
    set(end, 400);
    flush();
    set(start, 900); // past the end
    flush();
    const { min, max } = chart.getViewport();
    expect(max - min).toBeGreaterThanOrEqual(5 - 1e-9); // 5 points of spacing 1
    expect(min).toBeGreaterThanOrEqual(0);
    expect(max).toBeLessThanOrEqual(99);
    void end;
  });

  it("pads the box for the strip and takes the padding off on detach", async () => {
    const { box, detach } = await started({}, { slider: true });
    expect(box.style.paddingBottom).toBe("30px");
    detach();
    expect(box.style.paddingBottom).not.toBe("30px");
  });

  it("follows a reset and is removed on detach", async () => {
    const { chart, box, flush, detach } = await started({}, { slider: true });
    const [start] = inputs(box);
    chart.setViewport({ min: 20, max: 60 });
    flush();
    chart.clearViewport();
    flush();
    expect(value(start)).toBe(0);
    detach();
    expect(inputs(box)).toHaveLength(0);
  });

  it("shows no strip for a chart without points", async () => {
    const { box } = await started({ series: [{ type: "line", y: [] }] }, { slider: true });
    expect(inputs(box).length ? (inputs(box)[0].parent as unknown as { hidden: boolean }).hidden : true).toBe(true);
  });
});
