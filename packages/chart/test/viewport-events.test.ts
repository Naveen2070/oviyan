// The viewport event rules, counted exactly: a manual requestAnimationFrame stub and an ordered
// log. Browser and contract tests assert final windows only (they cannot count frames).
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChartOptions, ViewportEvent } from "../src/options.ts";
import { fakeDom } from "./doubles.ts";

const wasm = () => readFileSync(new URL("../src/wasm/oviyan_ffi_bg.wasm", import.meta.url));

/** Fresh modules, fresh doubles, and a frame queue that only `flush` runs. */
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
  bridge.initFromBytes(wasm());
  const flush = () => {
    const due = [...queue.values()];
    queue.clear();
    due.forEach((f) => f());
  };
  return { dom, flush, pending: () => queue.size, ...chart };
}
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const data = (n = 100): ChartOptions["series"] => [
  { type: "line", x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, (_, i) => (i * 7) % 13) },
];

/** A chart that logs every event, drawn once. */
async function started(extra: Partial<ChartOptions> = {}) {
  const t = await setup();
  const log: ViewportEvent[] = [];
  const box = t.dom.container();
  const chart = t.createChart(box, { series: data(), onViewportChange: (e) => log.push(e), ...extra });
  t.flush();
  return { ...t, chart, box, log };
}

describe("viewport events", () => {
  it("emits nothing on the first draw and starts at the whole data with seq 0", async () => {
    const { chart, log } = await started();
    expect(log).toEqual([]);
    expect(chart.getViewport()).toEqual({ min: 0, max: 99, seq: 0 });
  });

  it("emits one final event after a draw that changed the window", async () => {
    const { chart, flush, log } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    expect(log).toEqual([{ min: 20, max: 60, seq: 1, final: true }]);
  });

  it("gives one event for several requests in one frame", async () => {
    const { chart, flush, log, pending } = await started();
    chart.setViewport({ min: 10, max: 50 });
    chart.setViewport({ min: 30, max: 70 });
    chart.setViewport({ min: 20, max: 60 });
    expect(pending()).toBe(1);
    flush();
    expect(log).toEqual([{ min: 20, max: 60, seq: 1, final: true }]);
  });

  it("does nothing for an equal request: no frame, no event, seq unchanged", async () => {
    const { chart, flush, log, pending } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    chart.setViewport({ min: 60, max: 20 }); // the same request, swapped
    expect(pending()).toBe(0);
    flush();
    expect(log).toHaveLength(1);
    expect(chart.getViewport().seq).toBe(1);
  });

  it("emits nothing when a changed request clamps to the same window", async () => {
    const { chart, flush, log } = await started();
    chart.setViewport({ min: -10, max: 500 }); // the whole data, as before
    flush();
    chart.setViewport({ min: -20, max: 900 });
    flush();
    expect(log).toEqual([]);
    expect(chart.getViewport()).toEqual({ min: 0, max: 99, seq: 0 });
  });

  it("raises seq with each emitted event", async () => {
    const { chart, flush, log } = await started();
    for (const [min, max] of [[10, 50], [20, 60], [30, 70]]) {
      chart.setViewport({ min, max });
      flush();
    }
    expect(log.map((e) => e.seq)).toEqual([1, 2, 3]);
    expect(log.every((e) => e.final)).toBe(true);
  });

  it("returns the new window at once, with the seq of the last event", async () => {
    const { chart, flush } = await started();
    chart.setViewport({ min: 20, max: 60 });
    expect(chart.getViewport()).toEqual({ min: 20, max: 60, seq: 0 });
    flush();
    expect(chart.getViewport()).toEqual({ min: 20, max: 60, seq: 1 });
  });

  it("is not moved by a resize or another rebuild", async () => {
    const { chart, flush, log, dom, box } = await started();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    dom.resize(box, 200, 150);
    flush();
    chart.update({ width: 250 });
    flush();
    expect(log).toHaveLength(1);
  });

  it("keeps the last reported window through an early return", async () => {
    const { chart, flush, log, dom, box } = await started();
    dom.resize(box, 0, 0); // nothing can be drawn
    chart.setViewport({ min: 20, max: 60 });
    flush();
    expect(log).toEqual([]);
    dom.resize(box, 320, 180);
    flush();
    expect(log).toEqual([{ min: 20, max: 60, seq: 1, final: true }]);
  });

  it("reports a request made before the first draw as the first window, silently", async () => {
    const t = await setup();
    const log: ViewportEvent[] = [];
    const box = t.dom.container(0, 0);
    const chart = t.createChart(box, { series: data(), onViewportChange: (e) => log.push(e) });
    chart.setViewport({ min: 20, max: 60 });
    t.flush();
    t.dom.resize(box, 320, 180);
    t.flush();
    expect(log).toEqual([]);
    expect(chart.getViewport()).toEqual({ min: 20, max: 60, seq: 0 });
  });

  it("emits when new data changes the window", async () => {
    const { chart, flush, log } = await started();
    chart.setViewport({ min: 30, max: 60 });
    flush();
    chart.update({ series: data(40) }); // the same width, moved back inside the new data
    flush();
    expect(log.at(-1)).toEqual({ min: 9, max: 39, seq: 2, final: true });
  });

  it("emits when a limit changes the window", async () => {
    const { chart, flush, log } = await started();
    chart.setViewport({ min: 20, max: 80 });
    flush();
    chart.update({ xAxis: { maxRange: 10 } });
    flush();
    expect(log.at(-1)).toMatchObject({ min: 45, max: 55, seq: 2 });
  });

  // the narrowest window is five bar spacings, so these charts need more than a handful of bars
  const many = (n = 40): ChartOptions["series"] => [
    { type: "bar", x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, (_, i) => (i * 7) % 13) },
  ];

  it("zooms and emits for a bar chart like a line chart", async () => {
    const { chart, flush, log } = await started({ series: many(), xAxis: { type: "value" } });
    expect(chart.getViewport()).toMatchObject({ min: -0.5, max: 39.5, seq: 0 });
    chart.setViewport({ min: 10, max: 20 });
    flush();
    expect(log).toEqual([{ min: 10, max: 20, seq: 1, final: true }]);
    expect(chart.getViewport()).toMatchObject({ min: 10, max: 20 });
  });

  it("draws the padded extent exactly as no request does, for bars", async () => {
    const { chart, flush, viewportControl } = await started({ series: many(), xAxis: { type: "value" } });
    const c = viewportControl(chart);
    const whole = c.getView()!;
    expect(chart.getViewport()).toMatchObject({ min: -0.5, max: 39.5 });
    expect(whole.x).toEqual({ min: -0.5, max: 39.5 });
    chart.setViewport({ min: 10, max: 20 });
    flush();
    expect(c.getView()!.x).toEqual({ min: 10, max: 20 });
    expect(c.getView()!.y).toHaveLength(1);
    chart.setViewport({ min: -0.5, max: 39.5 });
    flush();
    expect(c.getView()).toEqual(whole);
    chart.clearViewport();
    flush();
    expect(chart.getViewport()).toMatchObject({ min: -0.5, max: 39.5 });
  });

  it("moves a bar chart and a line chart together in a group", async () => {
    const t = await setup();
    const bars = t.createChart(t.dom.container(), { series: many(), xAxis: { type: "value" }, group: "g" });
    const line = t.createChart(t.dom.container(), { series: data(40), group: "g" });
    t.flush();
    t.viewportControl(bars).change({ min: 10, max: 20 }, "set", true);
    t.flush();
    expect(line.getViewport()).toMatchObject({ min: 10, max: 20 });
    expect(bars.getViewport()).toMatchObject({ min: 10, max: 20 });
  });
});

describe("viewport delivery", () => {
  it("calls the option callback, then subscribers in order, and unsubscribes", async () => {
    const t = await setup();
    const order: string[] = [];
    const chart = t.createChart(t.dom.container(), { series: data(), onViewportChange: () => order.push("option") });
    t.flush();
    const off = chart.subscribe(() => order.push("first"));
    chart.subscribe(() => order.push("second"));
    chart.setViewport({ min: 20, max: 60 });
    t.flush();
    expect(order).toEqual(["option", "first", "second"]);
    off();
    chart.setViewport({ min: 30, max: 70 });
    t.flush();
    expect(order.slice(3)).toEqual(["option", "second"]);
  });

  it("survives a throwing listener: the others and the draw still happen", async () => {
    const t = await setup();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const seen: ViewportEvent[] = [];
    const chart = t.createChart(t.dom.container(), { series: data() });
    t.flush();
    chart.subscribe(() => {
      throw new Error("boom");
    });
    chart.subscribe((e) => seen.push(e));
    chart.setViewport({ min: 20, max: 60 });
    t.flush();
    expect(seen).toHaveLength(1);
    expect(warn).toHaveBeenCalled();
  });

  it("stops everything after destroy", async () => {
    const t = await setup();
    const seen: ViewportEvent[] = [];
    const chart = t.createChart(t.dom.container(), { series: data() });
    t.flush();
    chart.subscribe((e) => seen.push(e));
    chart.setViewport({ min: 20, max: 60 });
    t.flush();
    chart.destroy();
    chart.setViewport({ min: 30, max: 70 });
    chart.clearViewport();
    const off = chart.subscribe((e) => seen.push(e));
    expect(off()).toBeUndefined();
    t.flush();
    expect(seen).toHaveLength(1);
    expect(chart.getViewport()).toEqual({ min: 20, max: 60, seq: 1 });
  });
});

describe("viewport timing", () => {
  it("records oviyan:viewport from the call to the end of the replay, only while timing is on", async () => {
    const t = await setup();
    const chart = t.createChart(t.dom.container(), { series: data() });
    t.flush();
    performance.clearMeasures("oviyan:viewport");
    chart.setViewport({ min: 20, max: 60 });
    t.flush();
    expect(performance.getEntriesByName("oviyan:viewport")).toHaveLength(0);
    t.recordTimings(true);
    chart.setViewport({ min: 30, max: 70 });
    t.flush();
    t.recordTimings(false);
    expect(performance.getEntriesByName("oviyan:viewport")).toHaveLength(1);
    performance.clearMeasures("oviyan:viewport");
  });
});

describe("a gesture's events and the view read-back", () => {
  it("emits a non-final event per frame, then one closing final event with the last seq", async () => {
    const { chart, flush, log, viewportControl } = await started();
    const c = viewportControl(chart);
    c.change({ min: 10, max: 50 }, "set", false);
    flush();
    c.change({ min: 20, max: 60 }, "set", false);
    flush();
    expect(log.map((e) => [e.min, e.seq, e.final])).toEqual([
      [10, 1, false],
      [20, 2, false],
    ]);
    c.end();
    flush();
    expect(log.at(-1)).toEqual({ min: 20, max: 60, seq: 2, final: true });
    expect(log).toHaveLength(3);
  });

  it("closes nothing without a gesture or after a final event", async () => {
    const { chart, flush, log, viewportControl } = await started();
    const c = viewportControl(chart);
    c.end();
    flush();
    chart.setViewport({ min: 20, max: 60 });
    flush();
    c.end();
    flush();
    expect(log).toEqual([{ min: 20, max: 60, seq: 1, final: true }]);
  });

  it("gives one event for several changes in one frame, and a closing event after the last draw", async () => {
    const { chart, flush, log, viewportControl } = await started();
    const c = viewportControl(chart);
    c.change({ min: 10, max: 50 }, "set", false);
    c.change({ min: 20, max: 60 }, "set", false);
    c.end(); // pointer up in the same frame as the last move
    flush();
    expect(log).toEqual([
      { min: 20, max: 60, seq: 1, final: false },
      { min: 20, max: 60, seq: 1, final: true },
    ]);
  });

  it("emits a final event for a change made final", async () => {
    const { chart, flush, log, viewportControl } = await started();
    viewportControl(chart).change({ min: 20, max: 60 }, "set", true);
    flush();
    expect(log).toEqual([{ min: 20, max: 60, seq: 1, final: true }]);
  });

  it("pans without changing the width and stops at the data edges", async () => {
    const { chart, flush, viewportControl } = await started();
    const c = viewportControl(chart);
    c.change({ min: 20, max: 60 }, "set", true);
    flush();
    c.change({ min: 30, max: 70 }, "pan", false);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 30, max: 70 });
    c.change({ min: 80, max: 120 }, "pan", false); // past the right edge
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 59, max: 99 });
    c.change({ min: -50, max: -10 }, "pan", false);
    flush();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 40 });
  });

  it("does not turn a zoom in into a zoom out at the floor", async () => {
    const { chart, flush, viewportControl } = await started();
    const c = viewportControl(chart);
    c.change({ min: 50, max: 55 }, "set", true); // the floor is 5 points: 5 * 99 / 99
    flush();
    const width = chart.getViewport().max - chart.getViewport().min;
    c.change({ min: 51, max: 52 }, "set", true); // asks for less than the floor
    flush();
    const after = chart.getViewport();
    expect(after.max - after.min).toBeLessThanOrEqual(width);
  });

  it("moves every chart of a group, and the partners' events are non-final too", async () => {
    const t = await setup();
    const logs: ViewportEvent[][] = [[], []];
    const charts = logs.map((log) =>
      t.createChart(t.dom.container(), { series: data(), group: "g", onViewportChange: (e) => log.push(e) }),
    );
    t.flush();
    t.viewportControl(charts[0]).change({ min: 20, max: 60 }, "set", false);
    t.flush();
    expect(charts[1].getViewport()).toMatchObject({ min: 20, max: 60 });
    expect(logs.map((l) => l.map((e) => e.final))).toEqual([[false], [false]]);
  });

  it("reads the view of the last build, for lines and for bars", async () => {
    const { chart, flush, viewportControl } = await started();
    const c = viewportControl(chart);
    const view = c.getView();
    expect(view).not.toBeNull();
    expect(view!.plot.width).toBeGreaterThan(0);
    expect(view!.plot.left).toBeGreaterThan(0);
    expect(view!.x).toEqual({ min: 0, max: 99 });
    expect(view!.y).toHaveLength(1);
    c.change({ min: 20, max: 60 }, "set", true);
    flush();
    expect(c.getView()!.x).toEqual({ min: 20, max: 60 });
    chart.update({ series: [{ type: "bar", y: [1, 2] }], xAxis: { categories: ["a", "b"] } });
    flush();
    expect(c.getView()!.x).toEqual({ min: -0.5, max: 1.5 }); // the request is limited to the bars
    expect(c.getView()!.y).toHaveLength(1);
  });

  it("has no view before the first draw", async () => {
    const t = await setup();
    const chart = t.createChart(t.dom.container(), { series: data() });
    expect(t.viewportControl(chart).getView()).toBeNull();
  });

  it("ignores everything after destroy", async () => {
    const { chart, flush, log, viewportControl } = await started();
    const c = viewportControl(chart);
    chart.destroy();
    c.change({ min: 20, max: 60 }, "set", false);
    c.end();
    flush();
    expect(log).toEqual([]);
    expect(c.getView()).toBeNull();
  });
});

describe("the bar warning", () => {
  const bars = (n: number): ChartOptions["series"] => [
    { type: "bar", x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, () => 1) },
  ];
  const warned = (spy: { mock: { calls: unknown[][] } }) => spy.mock.calls.filter((c) => String(c[0]).includes("bars"));

  it("is logged once above 10,000 bars, across redraws, data changes and a kind switch", async () => {
    const spy = vi.spyOn(console, "warn").mockImplementation(() => {});
    const { chart, flush } = await started({ series: bars(10_001), xAxis: { type: "value" } });
    expect(warned(spy)).toHaveLength(1);
    chart.setViewport({ min: 10, max: 20 });
    flush();
    chart.update({ series: bars(10_002) });
    flush();
    chart.update({ series: data() });
    flush();
    chart.update({ series: bars(10_005) });
    flush();
    expect(warned(spy)).toHaveLength(1);
  });

  it("is not logged at 10,000 bars", async () => {
    const spy = vi.spyOn(console, "warn").mockImplementation(() => {});
    await started({ series: bars(10_000), xAxis: { type: "value" } });
    expect(warned(spy)).toHaveLength(0);
  });
});
