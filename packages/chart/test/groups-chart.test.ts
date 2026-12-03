// Charts in one group, with the real wasm and the fake page. A manual requestAnimationFrame stub
// lets a test see which charts redraw in the same frame; the registry itself is in groups.test.ts.
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChartOptions, ViewportEvent } from "../src/options.ts";
import { canvasOf, fakeDom, type FakeContainer } from "./doubles.ts";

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

const line = (n = 100, scale = 1): ChartOptions["series"] => [
  { type: "line", x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, (_, i) => ((i * 7) % 13) * scale) },
];
const day = 86_400_000;
const time = (n = 100): ChartOptions["series"] => [
  { type: "line", x: Array.from({ length: n }, (_, i) => Date.UTC(2026, 0, 1) + i * day), y: Array.from({ length: n }, (_, i) => i % 9) },
];
const clears = (box: FakeContainer) => canvasOf(box).calls.filter(([name]) => name === "clearRect").length;

/** Fresh modules and `n` charts of the same group, drawn once. */
async function linked(n = 2, options: (i: number) => Partial<ChartOptions> = () => ({})) {
  const t = await setup();
  const boxes = Array.from({ length: n }, () => t.dom.container());
  const log: ViewportEvent[][] = boxes.map(() => []);
  const charts = boxes.map((box, i) =>
    t.createChart(box, { series: line(), group: "g", onViewportChange: (e) => log[i].push(e), ...options(i) }),
  );
  t.flush();
  return { ...t, boxes, charts, log };
}

describe("a group of charts", () => {
  it("shows every member the window set on one, and leaves other groups alone", async () => {
    const { charts, flush, createChart, dom } = await linked(3);
    const other = createChart(dom.container(), { series: line(), group: "elsewhere" });
    flush();
    charts[0].setViewport({ min: 20, max: 60 });
    flush();
    for (const c of charts) expect(c.getViewport()).toMatchObject({ min: 20, max: 60 });
    expect(other.getViewport()).toMatchObject({ min: 0, max: 99 });
  });

  it("redraws every member in the same frame", async () => {
    const { charts, boxes, flush, pending } = await linked(3);
    const before = boxes.map(clears);
    charts[1].setViewport({ min: 20, max: 60 });
    expect(pending()).toBe(3); // one queued redraw per member, all run by the next frame
    flush();
    boxes.forEach((box, i) => expect(clears(box)).toBe(before[i] + 1));
  });

  it("lets each member fit its own y to the shared window", async () => {
    const { charts, boxes, flush } = await linked(2, (i) => ({ series: line(100, i ? 100 : 1) }));
    charts[0].setViewport({ min: 20, max: 60 });
    flush();
    const labels = (box: FakeContainer) =>
      canvasOf(box)
        .calls.filter(([name]) => name === "fillText")
        .map(([, text]) => String(text));
    expect(labels(boxes[0])).not.toEqual(labels(boxes[1]));
  });

  it("gives a late joiner the group's window, and a first member seeds it", async () => {
    const { charts, createChart, dom, flush } = await linked(1, () => ({ viewport: { min: 10, max: 30 } }));
    expect(charts[0].getViewport()).toMatchObject({ min: 10, max: 30 });
    const late = createChart(dom.container(), { series: line(), group: "g", viewport: { min: 50, max: 70 } });
    flush();
    expect(late.getViewport()).toMatchObject({ min: 10, max: 30 }); // the group has a window: adopt it
    const seeded = createChart(dom.container(), { series: line(), group: "new", defaultViewport: { min: 5, max: 15 } });
    const next = createChart(dom.container(), { series: line(), group: "new" });
    flush();
    expect([seeded, next].map((c) => c.getViewport().min)).toEqual([5, 5]);
  });

  it("keeps its last window when a chart leaves, and stops following", async () => {
    const { charts, flush } = await linked(2);
    charts[0].setViewport({ min: 20, max: 60 });
    flush();
    charts[1].update({ group: undefined });
    flush();
    charts[0].setViewport({ min: 30, max: 70 });
    flush();
    expect(charts[1].getViewport()).toMatchObject({ min: 20, max: 60 });
    expect(charts[0].getViewport()).toMatchObject({ min: 30, max: 70 });
  });

  it("clears every member when one is cleared", async () => {
    const { charts, flush } = await linked(2);
    charts[0].setViewport({ min: 20, max: 60 });
    flush();
    charts[1].clearViewport();
    flush();
    for (const c of charts) expect(c.getViewport()).toMatchObject({ min: 0, max: 99 });
  });

  it("deletes the group with its last member", async () => {
    const { charts, debugViewport } = await linked(2);
    expect(debugViewport(charts[0]).groups).toBe(1);
    charts[0].destroy();
    expect(debugViewport(charts[1]).groups).toBe(1);
    charts[1].destroy();
    expect(debugViewport(charts[1]).groups).toBe(0);
  });

  it("reports once and draws alone when a time chart meets a non-time group", async () => {
    const errors: number[] = [];
    const { charts, createChart, dom, flush } = await linked(1);
    const odd = createChart(dom.container(), {
      series: time(),
      xAxis: { type: "time" },
      group: "g",
      viewport: { min: Date.UTC(2026, 0, 10), max: Date.UTC(2026, 0, 20) },
      onError: (code) => errors.push(code),
    });
    flush();
    expect(errors).toEqual([1002]);
    odd.setViewport({ min: Date.UTC(2026, 0, 5), max: Date.UTC(2026, 0, 15) });
    flush();
    expect(odd.getViewport().min).toBe(Date.UTC(2026, 0, 5)); // its own window
    expect(charts[0].getViewport()).toMatchObject({ min: 0, max: 99 }); // the group did not move
    expect(errors).toEqual([1002]);
  });

  it("checks the join again when a grouped chart changes its axis type", async () => {
    const errors: number[] = [];
    const { charts, flush } = await linked(2, (i) => (i ? { onError: (code) => errors.push(code) } : {}));
    charts[0].setViewport({ min: 20, max: 60 });
    flush();
    charts[1].update({ series: time(), xAxis: { type: "time" } });
    flush();
    expect(errors).toEqual([1002]);
    charts[0].setViewport({ min: 30, max: 70 });
    flush();
    expect(charts[1].getViewport().min).toBe(Date.UTC(2026, 0, 1)); // no request of its own: the whole data
  });

  it("emits to each member whose window changed, and `seq` never resets on a join or leave", async () => {
    const { charts, flush, log, createChart, dom } = await linked(2);
    charts[0].setViewport({ min: 20, max: 60 });
    flush();
    expect(log.map((l) => l.map((e) => e.seq))).toEqual([[1], [1]]);
    charts[0].setViewport({ min: 20, max: 60 }); // equal: nothing
    flush();
    charts[1].update({ group: undefined });
    charts[1].update({ group: "g" });
    flush();
    expect(log[1].map((e) => e.seq)).toEqual([1]); // it adopted the same window: unchanged, no event
    createChart(dom.container(), { series: line(), group: "g" }).destroy();
    charts[0].setViewport({ min: 30, max: 70 });
    flush();
    expect(log.map((l) => l.map((e) => e.seq))).toEqual([[1, 2], [1, 2]]);
  });
});

describe("the content size read", () => {
  it("is read once per frame, and again after a resize, a size option or a font change", async () => {
    const t = await setup();
    const reads = vi.fn(() => ({}));
    vi.stubGlobal("getComputedStyle", reads);
    const box = t.dom.container();
    const chart = t.createChart(box, { series: line() });
    t.flush();
    const perFrame = () => {
      reads.mockClear();
      chart.setViewport({ min: 1 + Math.random() * 10, max: 50 + Math.random() * 10 });
      t.flush();
      return reads.mock.calls.length;
    };
    expect(perFrame()).toBe(1); // the read after the draw only
    t.dom.resize(box, 300, 180);
    expect(perFrame()).toBe(2);
    chart.update({ width: 250 });
    expect(perFrame()).toBe(2);
    t.dom.fontsLoaded();
    expect(perFrame()).toBe(2);
    t.dom.ratioChanged(2);
    expect(perFrame()).toBe(2);
    expect(perFrame()).toBe(1);
  });
});

describe("a draw that fails", () => {
  it("is reported once until a draw succeeds", async () => {
    const t = await setup();
    let fail = true;
    t.dom.onCanvas((c) => {
      const real = c.context;
      c.context = new Proxy(real, {
        get: (target, key) =>
          key === "clearRect" && fail
            ? () => {
                throw new Error("boom");
              }
            : (target as never)[key],
      });
    });
    const errors: number[] = [];
    const chart = t.createChart(t.dom.container(), { series: line(), onError: (code) => errors.push(code) });
    t.flush();
    expect(errors).toHaveLength(1);
    chart.setViewport({ min: 10, max: 50 });
    t.flush();
    expect(errors).toHaveLength(1);
    fail = false;
    chart.setViewport({ min: 20, max: 60 });
    t.flush();
    fail = true;
    chart.setViewport({ min: 30, max: 70 });
    t.flush();
    expect(errors).toHaveLength(2);
  });
});
