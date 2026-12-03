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

  it("emits nothing for a bar chart", async () => {
    const { chart, flush, log } = await started({ series: [{ type: "bar", y: [1, 2, 3] }], xAxis: { categories: ["a", "b", "c"] } });
    chart.setViewport({ min: 0.5, max: 1.5 });
    flush();
    expect(log).toEqual([]);
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 2, seq: 0 });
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
