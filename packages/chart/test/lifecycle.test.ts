// createChart against the real WASM engine (built by `pnpm build:wasm`), with browser doubles.
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ERRORS } from "../src/errors.ts";
import type { ChartOptions, XAxis } from "../src/options.ts";
import { canvasOf, descendants, fakeDom, type Call, type FakeContainer, type FakeElement } from "./doubles.ts";

const wasm = () => readFileSync(new URL("../src/wasm/oviyan_ffi_bg.wasm", import.meta.url));

/** Fresh modules (their own engine instance) and fresh browser doubles. */
async function setup({ init = true } = {}) {
  vi.resetModules();
  const dom = fakeDom();
  const bridge = await import("../src/bridge.ts");
  const chart = await import("../src/chart.ts");
  if (init) bridge.initFromBytes(wasm());
  const onError = vi.fn();
  return { dom, bridge, ...chart, onError };
}
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const line = (extra: Partial<ChartOptions> = {}): ChartOptions => ({
  series: [{ type: "line", x: [0, 1, 2], y: [1, 3, 2] }],
  ...extra,
});
const calls = (box: FakeContainer) => canvasOf(box).calls;
const named = (list: Call[], name: string) => list.filter((c) => c[0] === name);
const draws = (box: FakeContainer) => named(calls(box), "clearRect").length;
const texts = (box: FakeContainer) => named(calls(box), "fillText").map((c) => c[1]);
const strokeStyles = (box: FakeContainer) => named(calls(box), "set strokeStyle").map((c) => c[1]);

describe("drawing", () => {
  it("reports malformed series as an invalid option without throwing", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    for (const series of [[null], [{ type: "line", x: [0, 1], y: [1, 2] }, null], 5]) {
      expect(() => createChart(box, { series, onError } as unknown as ChartOptions)).not.toThrow();
    }
    expect(onError).toHaveBeenCalled();
  });

  it("draws a line chart on one labelled canvas", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    createChart(box, line({ onError }));
    dom.tick();
    expect(box.children).toHaveLength(1);
    expect(canvasOf(box).attributes).toEqual({ role: "img", "aria-label": "line chart" });
    expect(named(calls(box), "stroke").length).toBeGreaterThan(0);
    expect(texts(box).length).toBeGreaterThan(0);
    expect(onError).not.toHaveBeenCalled();
  });

  it("draws a bar chart with non-ASCII categories", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    createChart(box, { series: [{ type: "bar", y: [1, 2, 3] }], xAxis: { categories: ["a", "é", "ஒ"] }, onError });
    dom.tick();
    expect(texts(box)).toEqual(expect.arrayContaining(["a", "é", "ஒ"]));
    expect(canvasOf(box).attributes["aria-label"]).toBe("bar chart");
    expect(onError).not.toHaveBeenCalled();
  });

  it("draws a bar chart on a value axis with numeric x labels", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [{ type: "bar", x: [0, 10, 20, 30], y: [1, 2, 3, 4] }], xAxis: { type: "value" }, onError });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: -5, max: 35 }); // the bar centres, and half a slot either side
    const labels = texts(box).filter((t) => t !== "" && !Number.isNaN(Number(t)));
    expect(labels).toEqual(expect.arrayContaining(["0", "10", "20", "30"]));
    expect(canvasOf(box).attributes["aria-label"]).toBe("bar chart");
    expect(onError).not.toHaveBeenCalled();
  });

  it("reports a value-axis bar chart's x length mismatch from the engine, and counts its x against maxPoints", async () => {
    const { dom, createChart } = await setup();
    const codes: number[] = [];
    const onError = (code: number) => codes.push(code);
    const value = { type: "value" as const };
    createChart(dom.container(), { series: [{ type: "bar", x: [0, 1, 2], y: [1, 2] }], xAxis: value, onError });
    dom.tick();
    createChart(dom.container(), { series: [{ type: "bar", x: [0, 1, 2, 3, 4], y: [1, 2] }], xAxis: value, maxPoints: 3, onError });
    dom.tick();
    createChart(dom.container(), { series: [{ type: "bar", x: [0, 1], y: [1, 2] }], xAxis: value, maxPoints: 3, onError });
    dom.tick();
    expect(codes).toEqual([9, 9]);
  });

  it("switches a bar chart between a category and a value axis without stale labels", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [{ type: "bar", y: [1, 2, 3] }], xAxis: { categories: ["red", "green", "blue"] }, onError });
    dom.tick();
    expect(texts(box)).toEqual(expect.arrayContaining(["red", "green", "blue"]));
    let seen = texts(box).length; // the call log keeps every frame
    chart.update({ series: [{ type: "bar", x: [0, 10, 20], y: [1, 2, 3] }], xAxis: { type: "value" } });
    dom.tick();
    const after = texts(box).slice(seen);
    expect(after).not.toContain("red");
    expect(after).toEqual(expect.arrayContaining(["0", "10", "20"]));
    seen = texts(box).length;
    chart.update({ series: [{ type: "bar", y: [1, 2, 3] }], xAxis: { categories: ["x", "y", "z"] } });
    dom.tick();
    expect(texts(box).slice(seen)).toEqual(expect.arrayContaining(["x", "y", "z"]));
    expect(onError).not.toHaveBeenCalled();
  });

  it("numbers the points when x is omitted", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    createChart(box, { series: [{ type: "line", y: [1, 3, 2] }], onError });
    dom.tick();
    expect(texts(box)).toContain("2.0");
    expect(onError).not.toHaveBeenCalled();
  });

  it("draws several updates once per frame", async () => {
    const { dom, createChart } = await setup();
    const box = dom.container();
    const chart = createChart(box, line());
    dom.tick();
    chart.update({ width: 200 });
    chart.update({ width: 210 });
    chart.update({ width: 220 });
    expect(dom.pendingFrames()).toBe(1);
    dom.tick();
    expect(draws(box)).toBe(2);
    expect(canvasOf(box).width).toBe(220);
  });

  it("changes a line chart into a bar chart", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, line({ onError }));
    dom.tick();
    chart.update({ series: [{ type: "bar", y: [1, 2] }], xAxis: { categories: ["left", "right"] } });
    dom.tick();
    expect(texts(box)).toEqual(expect.arrayContaining(["left", "right"]));
    expect(onError).not.toHaveBeenCalled();
  });

  it("sizes the backing store by the ratio and redraws when it changes", async () => {
    const { dom, createChart } = await setup();
    const box = dom.container(101, 50);
    createChart(box, line());
    dom.tick();
    dom.ratioChanged(1.25);
    dom.tick();
    const canvas = canvasOf(box);
    expect([canvas.width, canvas.height]).toEqual([126, 63]);
    expect(canvas.style).toMatchObject({ width: "100.8px", height: "50.4px" });
    expect(draws(box)).toBe(2);
  });

  it("redraws after web fonts load", async () => {
    const { dom, createChart } = await setup();
    const box = dom.container();
    createChart(box, line());
    dom.tick();
    const measured = vi.spyOn(canvasOf(box).context, "measureText" as never);
    dom.fontsLoaded();
    dom.tick();
    expect(draws(box)).toBe(2);
    expect(measured).toHaveBeenCalled(); // the width cache was cleared
  });

  // clientWidth includes padding; filling it would grow an auto-sized box on every frame
  it("fills the content box, not the padding", async () => {
    const { dom, createChart } = await setup();
    vi.stubGlobal("getComputedStyle", () => ({
      paddingLeft: "10px",
      paddingRight: "6px",
      paddingTop: "4px",
      paddingBottom: "8px",
    }));
    const box = dom.container(320, 180);
    createChart(box, line());
    dom.tick();
    expect([canvasOf(box).width, canvasOf(box).height]).toEqual([304, 168]);
  });

  // e.g. a title inside an auto-height box: its height is title + canvas
  it("stops growing when the box is sized by the chart itself", async () => {
    const { dom, createChart } = await setup();
    const box = dom.container(320, 30);
    Object.defineProperty(box, "clientHeight", {
      get: () => 30 + (parseFloat(canvasOf(box).style.height) || 0),
    });
    createChart(box, line());
    for (let i = 0; i < 5; i++) {
      dom.tick();
      dom.resize(box, 320, 0);
    }
    expect(canvasOf(box).height).toBe(30);
  });

  it("fills the container again when an explicit size is removed", async () => {
    const { dom, createChart } = await setup();
    const box = dom.container(400, 200);
    const chart = createChart(box, line());
    dom.tick();
    chart.update({ width: 200, height: 100 });
    dom.tick();
    expect([canvasOf(box).width, canvasOf(box).height]).toEqual([200, 100]);
    chart.update({ width: undefined, height: undefined });
    dom.tick();
    expect([canvasOf(box).width, canvasOf(box).height]).toEqual([400, 200]);
  });

  // User Timing entries are never evicted, so a live chart must not add them
  it("records timings only when asked", async () => {
    const { dom, createChart, invalidate, recordTimings } = await setup();
    const count = () => performance.getEntriesByName("oviyan:layout").length;
    performance.clearMeasures();
    const chart = createChart(dom.container(), line());
    dom.tick();
    expect(performance.getEntriesByName("oviyan:replay").length + count()).toBe(0);
    recordTimings(true);
    invalidate(chart);
    dom.tick();
    expect([count(), performance.getEntriesByName("oviyan:replay").length]).toEqual([1, 1]);
    performance.clearMeasures();
  });

  it("draws without a ResizeObserver", async () => {
    const { dom, createChart, onError } = await setup();
    vi.stubGlobal("ResizeObserver", undefined);
    const box = dom.container();
    const chart = createChart(box, line({ onError }));
    dom.tick();
    expect(draws(box)).toBe(1);
    expect(onError).not.toHaveBeenCalled();
    chart.destroy();
    expect(box.children).toHaveLength(0);
  });

  it("draws nothing at zero size, then draws once it has one", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container(0, 0);
    createChart(box, line({ onError }));
    dom.tick();
    expect(draws(box)).toBe(0);
    dom.resize(box, 320, 180);
    dom.tick();
    expect(draws(box)).toBe(1);
    expect(onError).not.toHaveBeenCalled();
  });

  it("keeps two charts apart in one engine", async () => {
    const { dom, createChart } = await setup();
    const a = dom.container();
    const b = dom.container();
    createChart(a, line());
    dom.tick();
    const redraw = () => {
      const from = calls(a).length;
      dom.resize(a, 320, 180);
      dom.tick();
      return calls(a).slice(from);
    };
    const before = redraw();
    const y = Float32Array.from({ length: 100_000 }, (_, i) => (i * 37) % 101);
    createChart(b, { series: [{ type: "line", y }] });
    dom.tick();
    expect(before.length).toBeGreaterThan(0);
    expect(redraw()).toEqual(before);
  });
});

describe("several series", () => {
  const ys = (y: number[]) => ({ type: "line" as const, y });

  it("draws each series in its own palette colour", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    createChart(box, { series: [ys([1, 2, 3]), ys([3, 2, 1])], onError });
    dom.tick();
    expect(strokeStyles(box)).toEqual(expect.arrayContaining(["#2c5282ff", "#d9621eff"]));
    expect(canvasOf(box).attributes["aria-label"]).toBe("line chart, 2 series");
    expect(onError).not.toHaveBeenCalled();
  });

  it("refuses data above maxPoints and keeps the last frame", async () => {
    const { dom, bridge, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [ys([1, 2]), ys([3, 4])], maxPoints: 4, onError });
    dom.tick();
    const sent = vi.spyOn(bridge.Bridge.prototype, "setData");
    chart.update({ series: [ys([1, 2]), ys([3, 4, 5])] });
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([10]);
    expect(draws(box)).toBe(1);
    expect(sent).not.toHaveBeenCalled(); // nothing was copied into the engine
  });

  it("applies a raised maxPoints", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [ys([1, 2, 3, 4, 5])], maxPoints: 4, onError });
    dom.tick();
    expect(draws(box)).toBe(0);
    chart.update({ maxPoints: 5 });
    dom.tick();
    expect(draws(box)).toBe(1);
    expect(onError.mock.calls.map((c) => c[0])).toEqual([10]);
  });

  it("reports the engine's first problem when several things are wrong", async () => {
    const { dom, createChart, onError } = await setup();
    dom.ratioChanged(17); // above the cap, and the view is checked before the series
    createChart(dom.container(), { series: Array.from({ length: 33 }, () => ys([1, 2])), onError });
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([1]);
  });

  it.each([5, 1000])("copies nothing when x has %i values for two y", async (n) => {
    const { dom, bridge, createChart, onError } = await setup();
    const sent = vi.spyOn(bridge.Bridge.prototype, "setData");
    const x = Array.from({ length: n }, (_, i) => i);
    createChart(dom.container(), { series: [{ ...ys([1, 2]), x }], maxPoints: 4, onError });
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([9]);
    expect(sent).not.toHaveBeenCalled();
  });

  it("names only what is drawn after a refused update", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [ys([1, 2]), ys([2, 1])], onError });
    dom.tick();
    chart.update({ series: Array.from({ length: 33 }, () => ys([1, 2])) });
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([14]);
    expect(canvasOf(box).attributes["aria-label"]).toBe("line chart, 2 series");
  });

  const y = [1, 2];
  const categories = { categories: ["a", "b"] };
  it.each<[string, ChartOptions, number]>([
    ["33 series", { series: Array.from({ length: 33 }, () => ys(y)) }, 14],
    ["a name of 257 bytes", { series: [{ ...ys(y), name: "n".repeat(257) }] }, 15],
    ["bar series with different x", { series: [{ type: "bar", x: [0, 1], y }, { type: "bar", x: [0, 2], y }], xAxis: { type: "value" } }, 21],
    ["a line of the wrong length on categories", { series: [{ type: "bar", y }, ys([1, 2, 3])], xAxis: categories }, 1002],
    ["a bar of the wrong length on categories", { series: [{ type: "bar", y: [1, 2, 3] }], xAxis: categories }, 1002],
  ])("reports the engine's code for %s", async (_name, options, code) => {
    const { dom, createChart, onError } = await setup();
    createChart(dom.container(), { ...options, onError });
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([code]);
  });
});

describe("several y axes", () => {
  const two: ChartOptions = {
    series: [
      { type: "line", y: [220, 230] },
      { type: "line", y: [1, 2], yAxis: 1 },
    ],
    yAxis: [{ unit: "V" }, { unit: "A" }],
  };
  const one = (extra: object): ChartOptions => ({ series: [{ type: "line", y: [1, 2] }], ...extra });

  it("draws two axes with units", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    createChart(box, { ...two, onError });
    dom.tick();
    expect(texts(box)).toEqual(expect.arrayContaining(["V", "A"]));
    expect(onError).not.toHaveBeenCalled();
  });

  it.each<[string, ChartOptions, number]>([
    ["five axes", one({ yAxis: [{}, {}, {}, {}, {}] }), 18],
    ["an axis index without a list", { series: [{ type: "line", y: [1, 2], yAxis: 1 }] }, 19],
    ["a unit of 33 bytes", one({ yAxis: [{ unit: "u".repeat(33) }] }), 20],
    ["min above max", one({ yAxis: [{ min: 2, max: 1 }] }), 3],
  ])("reports the engine's code for %s", async (_name, options, code) => {
    const { dom, createChart, onError } = await setup();
    createChart(dom.container(), { ...options, onError });
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([code]);
  });

  it("keeps the last picture when yAxis is removed while a series uses it", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { ...two, onError });
    dom.tick();
    chart.update({ yAxis: undefined });
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([19]);
    expect(draws(box)).toBe(1);
    chart.update({ series: [{ type: "line", y: [1, 2] }] });
    dom.tick();
    expect(draws(box)).toBe(2);
  });

  it("warns once when the plot is narrow", async () => {
    const { dom, createChart, onError } = await setup();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const box = dom.container(150, 180);
    createChart(box, { ...two, onError });
    dom.tick();
    expect(warn).toHaveBeenCalledTimes(1);
    expect(warn).toHaveBeenCalledWith(expect.stringMatching(/\d+px wide with 2 y axes/));
    for (const width of [500, 150]) {
      dom.resize(box, width, 180);
      dom.tick();
    }
    expect(draws(box)).toBe(3);
    expect(warn).toHaveBeenCalledTimes(1);
    expect(onError).not.toHaveBeenCalled();
  });

  it("does not call a short chart narrow, and still warns when it becomes narrow", async () => {
    const { dom, createChart } = await setup();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const box = dom.container(800, 30); // too short for any plot
    createChart(box, two);
    dom.tick();
    expect(warn).not.toHaveBeenCalled();
    dom.resize(box, 150, 180);
    dom.tick();
    expect(warn).toHaveBeenCalledTimes(1);
  });

  it("warns when there is no room at all, and never for one axis", async () => {
    const { dom, createChart } = await setup();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    createChart(dom.container(150, 180), one({ yAxis: [{ unit: "V" }] }));
    createChart(dom.container(500, 180), two);
    dom.tick();
    expect(warn).not.toHaveBeenCalled();
    createChart(dom.container(40, 180), two);
    dom.tick();
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("0px wide"));
  });
});

describe("errors", () => {
  it("keeps the last picture on a length mismatch", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, line({ onError }));
    dom.tick();
    const from = calls(box).length;
    chart.update({ series: [{ type: "line", x: [0, 1], y: [1, 2, 3] }] });
    dom.tick();
    expect(onError).toHaveBeenCalledTimes(1);
    expect(onError).toHaveBeenCalledWith(9, expect.stringContaining("LengthMismatch"));
    expect(named(calls(box).slice(from), "clearRect")).toHaveLength(0);
  });

  it("rejects an invalid update as a whole", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const series = [{ type: "line" as const, y: [1, 2], color: "#112233" }];
    const chart = createChart(box, { series, onError });
    dom.tick();
    chart.update({ series: [{ type: "line", y: [1, 2], color: "red" }], width: 100 });
    expect(onError).toHaveBeenCalledWith(1002, expect.stringContaining("color"));
    chart.update({ width: 200 });
    dom.tick();
    expect(canvasOf(box).width).toBe(200);
    expect(strokeStyles(box).at(-1)).toBe("#112233ff");
  });

  it("recovers from invalid first options", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [], onError });
    dom.tick();
    expect(draws(box)).toBe(0);
    expect(onError).toHaveBeenCalledWith(1002, expect.stringContaining("series"));
    chart.update(line());
    dom.tick();
    expect(draws(box)).toBe(1);
  });

  it("warns on the console when there is no onError", async () => {
    const { dom, createChart } = await setup();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    createChart(dom.container(), { series: [] });
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("InvalidOption"));
  });

  it("never lets a throwing onError out of a frame", async () => {
    const { dom, createChart } = await setup();
    const chart = createChart(dom.container(), line({
      onError: () => {
        throw new Error("host bug");
      },
    }));
    chart.update({ series: [{ type: "line", x: [0], y: [1, 2] }] });
    expect(() => dom.tick()).not.toThrow();
  });

  it("reports a throwing measurer once per build and still draws", async () => {
    const { dom, createChart, onError } = await setup();
    dom.onCanvas((c) => {
      (c.context as unknown as { measureText: () => never }).measureText = () => {
        throw new Error("no fonts");
      };
    });
    const box = dom.container();
    createChart(box, line({ onError }));
    dom.tick();
    expect(onError.mock.calls.map((c) => c[0])).toEqual([1000]);
    expect(draws(box)).toBe(1);
  });

  it("marks every chart dead when the engine traps", async () => {
    const { dom, bridge, createChart, onError } = await setup();
    const other = vi.fn();
    const boxes = [dom.container(), dom.container()];
    const [a, b] = [createChart(boxes[0], line({ onError })), createChart(boxes[1], line({ onError: other }))];
    dom.tick();
    vi.spyOn(bridge.Bridge.prototype, "build").mockImplementation(() => {
      throw new WebAssembly.RuntimeError("unreachable");
    });
    a.update({ width: 200 });
    expect(() => dom.tick()).not.toThrow();
    for (const report of [onError, other]) {
      expect(report).toHaveBeenCalledWith(1001, expect.stringContaining("ChartEngineCrashed"));
    }
    b.update({ width: 200 });
    dom.tick();
    expect(boxes.map(draws)).toEqual([1, 1]);
    expect(() => [a.destroy(), b.destroy()]).not.toThrow();
  });
});

describe("lifecycle", () => {
  it("leaves nothing behind when destroyed before the engine is ready", async () => {
    const { dom, bridge, createChart } = await setup({ init: false });
    const loading = bridge.initOviyan({ wasmUrl: wasm() as unknown as URL });
    const box = dom.container();
    const chart = createChart(box, line());
    const canvas = canvasOf(box);
    chart.destroy();
    await loading;
    await chart.ready;
    dom.tick();
    expect(box.children).toHaveLength(0);
    expect(canvas.calls.filter((c) => c[0] === "clearRect")).toHaveLength(0);
  });

  it("draws after a deferred load", async () => {
    const { dom, bridge, createChart } = await setup({ init: false });
    void bridge.initOviyan({ wasmUrl: wasm() as unknown as URL });
    const box = dom.container();
    const chart = createChart(box, line());
    expect(dom.pendingFrames()).toBe(0);
    await chart.ready;
    dom.tick();
    expect(draws(box)).toBe(1);
  });

  it("rejects ready and reports 1001 when the engine cannot load", async () => {
    const { dom, bridge, createChart, onError } = await setup({ init: false });
    bridge.initOviyan({ wasmUrl: new Uint8Array([1, 2, 3]) as unknown as URL }).catch(() => {});
    const chart = createChart(dom.container(), line({ onError }));
    await expect(chart.ready).rejects.toThrow();
    expect(onError).toHaveBeenCalledWith(1001, expect.any(String));
  });

  it("draws a waiting chart when a retried load succeeds", async () => {
    const { dom, bridge, createChart, onError } = await setup({ init: false });
    bridge.initOviyan({ wasmUrl: new Uint8Array([1, 2, 3]) as unknown as URL }).catch(() => {});
    const box = dom.container();
    const chart = createChart(box, line({ onError }));
    await expect(chart.ready).rejects.toThrow();
    await bridge.initOviyan({ wasmUrl: wasm() as unknown as URL });
    dom.tick();
    expect(draws(box)).toBe(1);
  });

  it("reports nothing to a destroyed chart when the load fails", async () => {
    const { dom, bridge, createChart, onError } = await setup({ init: false });
    bridge.initOviyan({ wasmUrl: new Uint8Array([1, 2, 3]) as unknown as URL }).catch(() => {});
    const chart = createChart(dom.container(), line({ onError }));
    chart.destroy();
    await expect(chart.ready).rejects.toThrow();
    expect(onError).not.toHaveBeenCalled();
  });

  it("stops the frame when onError destroys the chart", async () => {
    const { dom, createChart } = await setup();
    dom.onCanvas((c) => {
      (c.context as unknown as { measureText: () => never }).measureText = () => {
        throw new Error("no fonts");
      };
    });
    const box = dom.container();
    const chart = createChart(box, line({ onError: () => chart.destroy() }));
    const canvas = canvasOf(box);
    dom.tick();
    expect(box.children).toHaveLength(0);
    expect(canvas.calls.filter((c) => c[0] === "clearRect")).toHaveLength(0);
  });

  it("treats an empty update as no change", async () => {
    const { dom, createChart, onError } = await setup();
    const chart = createChart(dom.container(), line({ onError }));
    expect(() => chart.update(undefined as never)).not.toThrow();
    expect(onError).not.toHaveBeenCalled();
  });

  it("tells a chart created during a crash only once", async () => {
    const { dom, bridge, createChart } = await setup();
    const late = vi.fn();
    const first = createChart(
      dom.container(),
      line({ onError: () => void createChart(dom.container(), line({ onError: late })) }),
    );
    dom.tick();
    vi.spyOn(bridge.Bridge.prototype, "build").mockImplementation(() => {
      throw new WebAssembly.RuntimeError("unreachable");
    });
    first.update({ width: 200 });
    dom.tick();
    expect(late).toHaveBeenCalledTimes(1);
  });

  it("ignores a second destroy and refuses updates after it", async () => {
    const { dom, createChart } = await setup();
    const chart = createChart(dom.container(), line());
    chart.destroy();
    expect(() => chart.destroy()).not.toThrow();
    expect(() => chart.update({ width: 1 })).toThrow(/destroy/);
  });

  it("needs initOviyan before 'sync' mode", async () => {
    const { dom, createChart } = await setup({ init: false });
    expect(() => createChart(dom.container(), line({ mode: "sync" }))).toThrow(/initOviyan/);
  });

  it("needs a container", async () => {
    const { createChart } = await setup();
    expect(() => createChart(null as unknown as HTMLElement, line())).toThrow(/container/);
  });

  it("resolves to a ready handle in 'async' mode", async () => {
    const { dom, createChart } = await setup();
    const box = dom.container();
    const chart = await createChart(box, line({ mode: "async" }) as ChartOptions & { mode: "async" });
    await chart.ready;
    dom.tick();
    expect(draws(box)).toBe(1);
  });

  it("frees everything over 200 create and destroy cycles", async () => {
    const { dom, bridge, createChart } = await setup();
    const y = Float32Array.from({ length: 50_000 }, (_, i) => i % 97);
    let afterTen = 0;
    for (let i = 1; i <= 200; i++) {
      const box = dom.container();
      const chart = createChart(box, { series: [{ type: "line", y }] });
      dom.tick();
      chart.destroy();
      expect(box.children).toHaveLength(0);
      if (i === 10) afterTen = bridge.memoryBytes();
    }
    expect(afterTen).toBeGreaterThan(0);
    expect(bridge.memoryBytes()).toBe(afterTen);
    expect(dom.listenerCount()).toBe(0);
    expect(dom.pendingFrames()).toBe(0);
  });

  it("can be imported without a window or a document", async () => {
    vi.resetModules();
    await expect(import("../src/index.ts")).resolves.toHaveProperty("createChart");
  });
});

describe("legend", () => {
  const lines = (n: number, extra: Partial<ChartOptions> = {}): ChartOptions => ({
    series: Array.from({ length: n }, () => ({ type: "line" as const, y: [1, 2] })),
    ...extra,
  });
  const canvases = (box: FakeElement) => descendants(box).filter((e) => e.tag === "canvas");
  // the scroll arrows; the entry buttons are `entries`
  const buttons = (box: FakeElement) => descendants(box).filter((e) => e.tag === "button" && e.attributes["aria-label"]?.startsWith("Scroll legend"));
  const entries = (box: FakeElement) => descendants(box).filter((e) => e.tag === "button" && !e.attributes["aria-label"]?.startsWith("Scroll legend"));
  const legendOf = (box: FakeElement) => descendants(box).find((e) => e.attributes["aria-label"] === "legend")!;
  const scrollBox = (box: FakeElement) => legendOf(box).children.find((e) => e.tag === "div")!;
  const legendCanvas = (box: FakeElement) => canvases(legendOf(box))[0];
  const labels = (box: FakeElement) => buttons(box).map((b) => b.attributes["aria-label"]);
  const off = (...arrows: FakeElement[]) => arrows.map((a) => a.attributes["aria-disabled"] === "true");

  async function drawn(options: ChartOptions, width = 320, height = 180) {
    const s = await setup();
    const box = s.dom.container(width, height);
    const chart = s.createChart(box, { onError: s.onError, ...options });
    s.dom.tick();
    return { ...s, box, chart };
  }

  it("shows a legend for two series", async () => {
    const { box, onError } = await drawn(lines(2));
    expect(box.children).toHaveLength(1);
    const wrapper = box.children[0];
    expect(wrapper.style).toMatchObject({ display: "flex", flexDirection: "column", width: "320px", height: "180px" });
    expect(wrapper.children).toEqual([canvasOf(box), legendOf(box)]);
    expect(canvases(box)).toHaveLength(2);
    expect(canvasOf(box).height).toBe(180 - 22);
    expect(legendOf(box).attributes.role).toBe("group");
    expect(named(legendCanvas(box).calls, "fillText").map((c) => c[1])).toEqual(["Series 1", "Series 2"]);
    expect(legendCanvas(box).attributes).toEqual({ role: "img", "aria-label": "Series 1, Series 2", "aria-hidden": "true" });
    expect(entries(box).map((b) => [b.attributes["aria-label"], b.attributes["aria-pressed"], b.attributes["aria-disabled"]])).toEqual([
      ["Series 1", "true", "false"],
      ["Series 2", "true", "false"],
    ]);
    expect([legendCanvas(box).width, legendCanvas(box).height]).toEqual([320, 22]);
    expect([scrollBox(box).style.width, scrollBox(box).style.height]).toEqual(["320px", "22px"]);
    expect(buttons(box)).toHaveLength(0);
    expect(onError).not.toHaveBeenCalled();
  });

  it.each<[string, ChartOptions]>([
    ["one series", lines(1)],
    ["legend false", lines(2, { legend: false })],
  ])("shows no legend for %s", async (_name, options) => {
    const { box } = await drawn(options);
    expect(box.children).toEqual([canvasOf(box)]);
    expect(canvasOf(box).height).toBe(180);
  });

  it("shows a legend for one series when asked, naming units when there are several axes", async () => {
    const { box } = await drawn(lines(1, { legend: true, yAxis: [{ unit: "V" }, {}] }));
    expect(canvases(box)).toHaveLength(2);
    expect(legendCanvas(box).attributes["aria-label"]).toBe("Series 1 (V)");
  });

  it.each(["left", "right"] as const)("places a %s legend", async (position) => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const { box } = await drawn(lines(2, { legend: { position } }));
    const wrapper = box.children[0];
    expect(wrapper.style.flexDirection).toBe("row");
    const order = position === "left" ? [legendOf(box), canvasOf(box)] : [canvasOf(box), legendOf(box)];
    expect(wrapper.children).toEqual(order);
    expect([canvasOf(box).width, canvasOf(box).height]).toEqual([320 - 128, 180]);
    expect(legendOf(box).style).toMatchObject({ width: "128px", height: "180px", flexDirection: "column" });
  });

  it("scrolls with arrows that disable at the ends", async () => {
    const { box } = await drawn(lines(32));
    expect(labels(box)).toEqual(["Scroll legend up", "Scroll legend down"]);
    const [up, down] = buttons(box);
    const view = scrollBox(box);
    expect(legendOf(box).children).toEqual([up, view, down]);
    expect([up.type, up.textContent, down.textContent]).toEqual(["button", "▲", "▼"]);
    expect(view.style).toMatchObject({ overflow: "auto", scrollbarWidth: "none", height: "44px" });
    expect(view.tabIndex).toBe(0);
    expect([...off(up, down), up.style.opacity, down.style.opacity]).toEqual([true, false, "0.3", "1"]);
    down.fire("click");
    expect(view.scrollTop).toBe(44);
    expect(off(up)).toEqual([false]);
    up.fire("click");
    expect(view.scrollTop).toBe(0);
    view.scrollTop = 10_000;
    view.fire("scroll");
    expect(off(up, down)).toEqual([false, true]);
    // a button with the `disabled` attribute loses keyboard focus
    expect([up.disabled, down.disabled]).toEqual([false, false]);
  });

  it("turns the mouse wheel into sideways scrolling on a line", async () => {
    const { box } = await drawn(lines(32, { legend: { layout: "line" } }));
    const view = scrollBox(box);
    const wheel = (deltaY: number, extra: object = {}) => {
      const preventDefault = vi.fn();
      view.fire("wheel", { deltaX: 0, deltaY, deltaMode: 0, ...extra, preventDefault });
      return preventDefault.mock.calls.length;
    };
    expect(wheel(50)).toBe(1);
    expect(view.scrollLeft).toBe(50);
    expect(wheel(2, { deltaMode: 1 })).toBe(1); // lines, as some browsers report them
    expect(view.scrollLeft).toBe(82);
    // left to the browser: its own sideways gestures and zooming
    expect([wheel(5, { deltaX: 40 }), wheel(50, { shiftKey: true }), wheel(50, { ctrlKey: true })]).toEqual([0, 0, 0]);
    expect(view.scrollLeft).toBe(82);
    // at either end the page scrolls instead
    view.scrollLeft = 0;
    expect(wheel(-50)).toBe(0);
    view.scrollLeft = 10_000;
    expect(wheel(50)).toBe(0);
    expect(view.scrollLeft).toBe(10_000);
  });

  it("leaves the wheel alone on a grid", async () => {
    const { box } = await drawn(lines(32));
    const preventDefault = vi.fn();
    scrollBox(box).fire("wheel", { deltaX: 0, deltaY: 50, deltaMode: 0, preventDefault });
    expect(preventDefault).not.toHaveBeenCalled();
    expect(scrollBox(box).scrollLeft).toBe(0);
  });

  it("uses left and right arrows for a line", async () => {
    const { box } = await drawn(lines(32, { legend: { layout: "line" } }));
    expect(labels(box)).toEqual(["Scroll legend left", "Scroll legend right"]);
    expect(legendOf(box).style.flexDirection).toBe("row");
    buttons(box)[1].fire("click");
    expect(scrollBox(box).scrollLeft).toBe(0.8 * (320 - 40));
  });

  it("keeps the scroll position over a data update and resets it for another legend", async () => {
    const { box, chart, dom } = await drawn(lines(32));
    const view = scrollBox(box);
    const redraw = (options: Partial<ChartOptions>) => {
      chart.update(options);
      dom.tick();
      expect(scrollBox(box)).toBe(view);
    };
    view.scrollTop = 30;
    redraw({ series: lines(32).series });
    expect(view.scrollTop).toBe(30);
    redraw({ series: lines(31).series });
    expect(view.scrollTop).toBe(0);
    view.scrollTop = 30;
    redraw({ legend: { layout: "line" } });
    expect(view.scrollTop).toBe(0);
    expect(labels(box)).toEqual(["Scroll legend left", "Scroll legend right"]);
  });

  // an element moved in a real page loses keyboard focus and its scroll position
  it("moves nothing on a redraw", async () => {
    const { box, chart, dom } = await drawn(lines(32, { legend: { position: "left" } }));
    const moves = [box.children[0], legendOf(box)].flatMap((e) => [
      vi.spyOn(e, "appendChild"),
      vi.spyOn(e, "insertBefore"),
    ]);
    chart.update({ series: lines(32).series });
    dom.tick();
    moves.forEach((move) => expect(move).not.toHaveBeenCalled());
  });

  it("drops the arrows when everything fits again", async () => {
    const { box, chart, dom } = await drawn(lines(32));
    chart.update({ series: lines(2).series });
    dom.tick();
    expect(buttons(box)).toHaveLength(0);
    expect(legendOf(box).children).toHaveLength(1);
  });

  describe("entry buttons", () => {
    const pressed = (box: FakeElement) => entries(box).map((b) => b.attributes["aria-pressed"]);

    it("toggles on a click and marks the pressed state", async () => {
      const onHiddenSeriesChange = vi.fn();
      const { box, dom } = await drawn(lines(3, { onHiddenSeriesChange }));
      entries(box)[1].fire("click", {});
      dom.tick();
      expect(onHiddenSeriesChange).toHaveBeenCalledExactlyOnceWith(["#1"]);
      expect(pressed(box)).toEqual(["true", "false", "true"]);
      entries(box)[1].fire("click", {});
      dom.tick();
      expect(pressed(box)).toEqual(["true", "true", "true"]);
    });

    it("solos on a modifier, and not on Ctrl on a Mac", async () => {
      const onHiddenSeriesChange = vi.fn();
      const { box, dom } = await drawn(lines(3, { onHiddenSeriesChange }));
      entries(box)[2].fire("click", { shiftKey: true });
      dom.tick();
      expect(pressed(box)).toEqual(["false", "false", "true"]);
      entries(box)[2].fire("click", { altKey: true });
      dom.tick();
      expect(pressed(box)).toEqual(["true", "true", "true"]);
      entries(box)[0].fire("click", { ctrlKey: true });
      dom.tick();
      expect(pressed(box)).toEqual(["true", "false", "false"]);
      vi.stubGlobal("navigator", { platform: "MacIntel" });
      try {
        entries(box)[1].fire("click", { ctrlKey: true }); // a toggle here: it shows 1 again
        dom.tick();
        expect(pressed(box)).toEqual(["true", "true", "false"]);
      } finally {
        vi.unstubAllGlobals();
      }
    });

    it("marks the last shown entry disabled and keeps it pressed", async () => {
      const { box, dom } = await drawn(lines(2, { defaultHiddenSeries: ["#1"] }));
      expect(entries(box).map((b) => b.attributes["aria-disabled"])).toEqual(["true", "false"]);
      entries(box)[0].fire("click", {});
      dom.tick();
      expect(pressed(box)).toEqual(["true", "false"]);
    });

    it("keeps the same buttons over frames and follows the cells", async () => {
      const { box, chart, dom } = await drawn(lines(3));
      const before = entries(box);
      chart.update({ hiddenSeries: ["#2"] });
      dom.tick();
      expect(entries(box)).toEqual(before);
      expect(entries(box).every((b) => b.style.position === "absolute" && b.style.width !== undefined)).toBe(true);
      chart.update({ series: lines(2).series });
      dom.tick();
      expect(entries(box)).toEqual(before.slice(0, 2));
    });

    it("follows legend.toggle, and shows the canvas to readers when it is off", async () => {
      const off = await drawn(lines(2, { legend: { toggle: false } }));
      expect(entries(off.box)).toHaveLength(0);
      expect(legendCanvas(off.box).attributes["aria-hidden"]).toBeUndefined();
      off.chart.update({ legend: { toggle: true } });
      off.dom.tick();
      expect(entries(off.box)).toHaveLength(2);
      expect(legendCanvas(off.box).attributes["aria-hidden"]).toBe("true");
      off.chart.update({ legend: { toggle: false } });
      off.dom.tick();
      expect(entries(off.box)).toHaveLength(0);
      expect(legendCanvas(off.box).attributes["aria-hidden"]).toBe("false");
    });

    it("has no buttons for one series", async () => {
      const { box } = await drawn(lines(1, { legend: true }));
      expect(entries(box)).toHaveLength(0);
    });

    it("shows markup in a name as text", async () => {
      const name = "<img src=x onerror=alert(1)>";
      const { box } = await drawn({ series: [{ type: "line", id: "a<b", name, y: [1, 2] }, { type: "line", y: [2, 3] }] });
      expect(entries(box)[0].attributes["aria-label"]).toBe(name);
      expect(entries(box)[0].textContent).toBe("");
    });
  });

  it("restores the page when the legend is removed", async () => {
    const { box, chart, dom } = await drawn(lines(32));
    const parts = [scrollBox(box), ...buttons(box), ...entries(box)];
    const listening = () => parts.flatMap((e) => Object.values(e.listeners)).reduce((n, set) => n + set.size, 0);
    expect(listening()).toBe(4 + 2 * 32); // each entry has a click and a keydown listener
    chart.update({ legend: false });
    dom.tick();
    expect(box.children).toEqual([canvasOf(box)]);
    expect(canvasOf(box).height).toBe(180);
    expect(listening()).toBe(0);
    chart.update({ legend: true });
    dom.tick();
    expect(canvases(box)).toHaveLength(2);
    chart.destroy();
    expect(box.children).toHaveLength(0);
  });

  it("disappears in a tiny chart and returns", async () => {
    const { box, dom } = await drawn(lines(2));
    dom.resize(box, 320, 30);
    dom.tick();
    expect(box.children).toEqual([canvasOf(box)]);
    expect(canvasOf(box).height).toBe(30);
    dom.resize(box, 320, 180);
    dom.tick();
    expect(box.children).toHaveLength(1);
    expect(canvases(box)).toHaveLength(2);
    expect(canvasOf(box).height).toBe(158);
  });

  it("scales the legend canvas by the pixel ratio", async () => {
    const { box, dom } = await drawn(lines(2));
    dom.ratioChanged(2);
    dom.tick();
    const canvas = legendCanvas(box);
    expect([canvas.width, canvas.height, canvas.style.width, canvas.style.height]).toEqual([640, 44, "320px", "22px"]);
  });

  it("keeps a long line legend within the canvas limit", async () => {
    const options = lines(32, { legend: { layout: "line" } });
    options.series.forEach((s, i) => (s.name = `${"sensor ".repeat(8)}${i}`));
    const { box, dom } = await drawn(options);
    dom.ratioChanged(8); // 6780 px of items would need 54240
    dom.tick();
    const canvas = legendCanvas(box);
    expect(canvas.width).toBe(32767);
    expect(parseFloat(canvas.style.width)).toBeCloseTo(6780, 0);
    expect(parseFloat(canvas.style.height)).toBeCloseTo(22, 0);
    const scale = named(canvas.calls, "setTransform").at(-1)![1] as number;
    expect(scale).toBeCloseTo(32767 / 6780, 3);
  });

  it("keeps a swipe at the legend's end from moving the page", async () => {
    const column = await drawn(lines(32));
    const style = scrollBox(column.box).style;
    expect(style).toMatchObject({ overscrollBehaviorX: "auto", overscrollBehaviorY: "contain" });
    column.chart.update({ series: lines(2).series });
    column.dom.tick();
    // nothing to scroll, so the page must still move
    expect(style).toMatchObject({ overscrollBehaviorX: "auto", overscrollBehaviorY: "auto" });
    const line = await drawn(lines(32, { legend: { layout: "line" } }));
    expect(scrollBox(line.box).style).toMatchObject({ overscrollBehaviorX: "contain", overscrollBehaviorY: "auto" });
  });

  it("reads the items from the engine only when the data changes", async () => {
    const s = await setup();
    const { WasmChart } = await import("../src/wasm/oviyan_ffi.js");
    const read = vi.spyOn(WasmChart.prototype, "legend_names");
    const box = s.dom.container();
    const chart = s.createChart(box, lines(2));
    s.dom.tick();
    s.dom.resize(box, 300, 180);
    s.dom.tick();
    expect(read).toHaveBeenCalledTimes(1);
    expect(chart.getLegendItems()).toHaveLength(2);
    chart.update({ series: [{ type: "line", name: "b", y: [1, 2] }] });
    s.dom.tick();
    expect(read).toHaveBeenCalledTimes(2);
    expect(chart.getLegendItems().map((i) => i.name)).toEqual(["b"]);
  });

  it("returns the items of the drawn chart", async () => {
    const s = await setup();
    const box = s.dom.container();
    const options = lines(2, { yAxis: [{ unit: "V" }, { unit: "A" }], legend: false });
    options.series[1] = { ...options.series[1], name: "b", yAxis: 1 };
    const chart = s.createChart(box, options);
    expect(chart.getLegendItems()).toEqual([]);
    s.dom.tick();
    const want = [
      { id: "#0", name: "Series 1", color: "#2c5282ff", unit: "V", axis: 0, visible: true, kind: "line" },
      { id: "#1", name: "b", color: "#d9621eff", unit: "A", axis: 1, visible: true, kind: "line" },
    ];
    const items = chart.getLegendItems();
    expect(items).toEqual(want);
    items[0].name = "changed";
    items.pop();
    expect(chart.getLegendItems()).toEqual(want);
    chart.update({ series: [{ type: "bar", y: [1] }], yAxis: undefined, legend: undefined, xAxis: { categories: ["a"] } });
    s.dom.tick();
    // one item per series, also for a lone bar series, which has no legend box (the hover layer names it by this)
    expect(chart.getLegendItems()).toEqual([{ id: "#0", name: "Series 1", color: "#2c5282ff", unit: "", axis: 0, visible: true, kind: "bar" }]);
    chart.update({ series: [{ type: "line", y: [1] }], xAxis: undefined });
    s.dom.tick();
    expect(chart.getLegendItems()).toHaveLength(1);
    chart.destroy();
    expect(chart.getLegendItems()).toEqual([]);
  });

  it("warns for a narrow plot beside a side legend", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    await drawn(lines(2, { legend: { position: "right" } }), 150);
    expect(warn.mock.calls).toEqual([[expect.stringMatching(/\d+px wide with a right legend\./)]]);
  });

  it("names both causes of a narrow plot", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    await drawn(lines(2, { legend: { position: "left" }, yAxis: [{}, {}] }), 150);
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("with 2 y axes and a left legend"));
  });
});

describe("time axis", () => {
  const DAY = [Date.UTC(2026, 0, 1), Date.UTC(2026, 0, 2)];
  const IST = 19_800_000;
  const timed = (xAxis: XAxis, extra: Partial<ChartOptions> = {}): ChartOptions => ({
    series: [{ type: "line", x: DAY, y: [0, 1] }],
    xAxis,
    ...extra,
  });

  async function drawnTime(xAxis: XAxis) {
    const s = await setup();
    const box = s.dom.container(640, 360);
    const chart = s.createChart(box, timed(xAxis, { onError: s.onError }));
    s.dom.tick();
    return { ...s, box, chart };
  }

  it("draws English labels in UTC by default", async () => {
    const { box, onError } = await drawnTime({ type: "time" });
    expect(texts(box)).toEqual(expect.arrayContaining(["2026", "03:00", "12:00", "Fri 2"]));
    expect(onError).not.toHaveBeenCalled();
  });

  it("moves the labels to the zone the offset describes", async () => {
    const { box, onError } = await drawnTime({ type: "time", offset: () => IST });
    expect(texts(box)).toEqual(expect.arrayContaining(["06:00", "12:00", "Fri 2"]));
    expect(texts(box)).not.toContain("2026");
    expect(onError).not.toHaveBeenCalled();
  });

  it("draws a host label for each tick and tells the formatter the tier", async () => {
    const seen = new Set<string>();
    const { box } = await drawnTime({
      type: "time",
      formatTick: (_ms, tier) => (seen.add(tier), `<${tier}>`),
    });
    expect([...seen].sort()).toEqual(["day", "hour", "year"]);
    expect(texts(box)).toEqual(expect.arrayContaining(["<year>", "<hour>", "<day>"]));
  });

  it("falls back to English labels and reports once when the formatter throws", async () => {
    const { box, onError } = await drawnTime({
      type: "time",
      formatTick: () => {
        throw 0;
      },
    });
    expect(texts(box)).toEqual(expect.arrayContaining(["2026", "03:00", "Fri 2"]));
    expect(onError.mock.calls.map((c) => c[0])).toEqual([1000]);
    expect(onError.mock.calls[0][1]).toContain("tick labels");
  });

  it.each<[string, (ms: number) => string]>([
    ["an empty string", () => ""],
    ["a long string", () => "x".repeat(10_000)],
    ["a number", () => 5 as unknown as string],
  ])("uses the English label when the formatter returns %s", async (_name, formatTick) => {
    const { box, onError } = await drawnTime({ type: "time", formatTick });
    expect(texts(box)).toEqual(expect.arrayContaining(["2026", "03:00", "Fri 2"]));
    expect(onError).not.toHaveBeenCalled();
  });

  it.each<[string, () => number]>([
    ["NaN", () => NaN],
    ["a text", () => "1" as unknown as number],
    ["infinity", () => Infinity],
  ])("reads an offset of %s as UTC or the 26 hour limit and still draws", async (name, offset) => {
    const { box, onError } = await drawnTime({ type: "time", offset });
    expect(texts(box).length).toBeGreaterThan(0);
    expect(onError).not.toHaveBeenCalled();
    if (name !== "infinity") expect(texts(box)).toContain("Fri 2");
  });

  it("reports once when the offset throws and draws as UTC", async () => {
    const { box, onError } = await drawnTime({
      type: "time",
      offset: () => {
        throw new Error("no zone");
      },
    });
    expect(texts(box)).toEqual(expect.arrayContaining(["2026", "Fri 2"]));
    expect(onError.mock.calls.map((c) => c[0])).toEqual([1000]);
    expect(onError.mock.calls[0][1]).toContain("time offset");
  });

  it("swaps a changed callback without copying the data again", async () => {
    const s = await setup();
    const copies = vi.spyOn(s.bridge.Bridge.prototype, "setData");
    const box = s.dom.container(640, 360);
    const chart = s.createChart(box, timed({ type: "time" }, { onError: s.onError }));
    s.dom.tick();
    chart.update({ xAxis: { type: "time", offset: () => IST } });
    s.dom.tick();
    expect(copies).toHaveBeenCalledTimes(1);
    expect(texts(box).slice(-12)).toContain("06:00");
    // a change that is more than a callback copies again
    chart.update({ xAxis: { type: "value" } });
    s.dom.tick();
    expect(copies).toHaveBeenCalledTimes(2);
  });

  it("draws in the zone a name gives", async () => {
    const kolkata = await drawnTime({ type: "time", tz: "Asia/Kolkata" });
    expect(texts(kolkata.box)).toEqual(expect.arrayContaining(["06:00", "12:00", "Fri 2"]));
    expect(texts(kolkata.box)).not.toContain("2026"); // UTC would draw the year tick
    expect(kolkata.onError).not.toHaveBeenCalled();
    // New York is 5 h behind UTC in January: the window opens at 19:00 local
    const ny = await drawnTime({ type: "time", tz: "America/New_York" });
    expect(texts(ny.box)).toEqual(expect.arrayContaining(["21:00", "18:00"]));
    expect(texts(ny.box)).not.toContain("Fri 2");
    expect(ny.onError).not.toHaveBeenCalled();
  });

  it("swaps a changed zone without copying the data again", async () => {
    const s = await setup();
    const copies = vi.spyOn(s.bridge.Bridge.prototype, "setData");
    const box = s.dom.container(640, 360);
    const chart = s.createChart(box, timed({ type: "time" }, { onError: s.onError }));
    s.dom.tick();
    const first = texts(box).length;
    chart.update({ xAxis: { type: "time", tz: "Asia/Kolkata" } });
    s.dom.tick();
    expect(copies).toHaveBeenCalledTimes(1);
    const zoned = texts(box).slice(first);
    expect(zoned).toContain("06:00");
    expect(zoned).not.toContain("2026");
    // dropping the zone returns to UTC, still without a copy
    chart.update({ xAxis: { type: "time" } });
    s.dom.tick();
    expect(copies).toHaveBeenCalledTimes(1);
    expect(texts(box).slice(first + zoned.length)).toContain("2026");
    expect(s.onError).not.toHaveBeenCalled();
  });

  it("redraws when the offset changes", async () => {
    const { dom, box, chart } = await drawnTime({ type: "time" });
    const before = texts(box).length;
    chart.update({ xAxis: { type: "time", offset: () => IST } });
    dom.tick();
    const after = texts(box).slice(before);
    expect(after).toEqual(expect.arrayContaining(["06:00"]));
    expect(after).not.toContain("2026");
  });
});

describe("viewport", () => {
  /** The text of the last draw only: the double keeps every call. */
  const drawn = (box: FakeContainer) => {
    const list = calls(box);
    const from = list.map((c) => c[0]).lastIndexOf("clearRect");
    return named(list.slice(from), "fillText").map((c) => c[1]).join();
  };
  const wide = (n = 100) => ({
    series: [
      { type: "line" as const, x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, (_, i) => (i * 7) % 13) },
    ],
  });

  it("is 0 to 1 before the first draw, then the whole data", async () => {
    const { dom, createChart } = await setup();
    const chart = createChart(dom.container(), line());
    expect(chart.getViewport()).toEqual({ min: 0, max: 1, seq: 0 });
    dom.tick();
    expect(chart.getViewport()).toEqual({ min: 0, max: 2, seq: 0 });
  });

  it("sends the window to the engine, and clearViewport sends it back", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { ...wide(), onError });
    dom.tick();
    const whole = drawn(box);
    chart.setViewport({ min: 40, max: 60 });
    dom.tick();
    expect(drawn(box)).not.toBe(whole);
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
    chart.clearViewport();
    dom.tick();
    expect(drawn(box)).toBe(whole);
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    expect(onError).not.toHaveBeenCalled();
  });

  it("reports an invalid request (1002, naming the cause) and keeps the previous one", async () => {
    const { dom, createChart, onError } = await setup();
    const chart = createChart(dom.container(), { ...wide(), onError });
    dom.tick();
    chart.setViewport({ min: 40, max: 60 });
    chart.setViewport({ min: NaN, max: 60 });
    expect(onError).toHaveBeenCalledTimes(1);
    expect(onError).toHaveBeenCalledWith(1002, expect.stringContaining("viewport.min must be a finite number"));
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
  });

  it("starts from defaultViewport, and from it again when viewport is invalid (one 1002)", async () => {
    const { dom, createChart, onError } = await setup();
    const chart = createChart(dom.container(), {
      ...wide(),
      defaultViewport: { min: 10, max: 30 },
      viewport: { min: Infinity, max: 1 },
      onError,
    });
    dom.tick();
    dom.tick();
    expect(onError).toHaveBeenCalledTimes(1);
    expect(onError.mock.calls[0][0]).toBe(1002);
    expect(chart.getViewport()).toMatchObject({ min: 10, max: 30 });
  });

  it("applies a valid first viewport and ignores an invalid defaultViewport", async () => {
    const { dom, createChart, onError } = await setup();
    const chart = createChart(dom.container(), {
      ...wide(),
      viewport: { min: 40, max: 60 },
      defaultViewport: { min: 0, max: Number.NaN },
      onError,
    });
    dom.tick();
    expect(onError).toHaveBeenCalledWith(1002, expect.stringContaining("defaultViewport.max"));
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
  });

  it("queues a request made before the engine is ready and applies it at the first draw", async () => {
    const { dom, bridge, createChart } = await setup({ init: false });
    const chart = createChart(dom.container(), wide());
    chart.setViewport({ min: 40, max: 60 });
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
    bridge.initFromBytes(wasm());
    dom.tick();
    expect(chart.getViewport()).toEqual({ min: 40, max: 60, seq: 0 });
  });

  it("keeps the request on update({ viewport: undefined }) and on an unrelated update", async () => {
    const { dom, createChart } = await setup();
    const chart = createChart(dom.container(), wide());
    chart.setViewport({ min: 40, max: 60 });
    chart.update({ viewport: undefined, width: 250 });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
  });

  it("takes viewport and defaultViewport from update, and applies the rest of an update with a bad one", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { ...wide(), onError });
    dom.tick();
    chart.update({ viewport: { min: 40, max: 60 } });
    chart.update({ viewport: { min: 5, max: Number.POSITIVE_INFINITY } as never, width: 200, defaultViewport: { min: 1, max: 9 } });
    dom.tick();
    expect(onError).toHaveBeenCalledTimes(1);
    expect(canvasOf(box).width).toBe(200);
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
  });

  it("clears a standalone request when the x axis type changes, and keeps it for other xAxis changes", async () => {
    const { dom, createChart, onError } = await setup();
    const chart = createChart(dom.container(), { ...wide(), onError });
    chart.setViewport({ min: 40, max: 60 });
    dom.tick();
    chart.update({ xAxis: { minRange: 2 } });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
    chart.update({ xAxis: { type: "time" } });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99 });
    expect(onError).not.toHaveBeenCalled();
  });

  it("does not move the window when only y changes", async () => {
    const { dom, createChart } = await setup();
    const chart = createChart(dom.container(), wide());
    chart.setViewport({ min: 40, max: 60 });
    dom.tick();
    chart.update({ yAxis: [{ min: 0, max: 20 }] });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
  });

  it("never copies data for a viewport change", async () => {
    const { dom, bridge, createChart } = await setup();
    const chart = createChart(dom.container(), wide());
    dom.tick();
    const setData = vi.spyOn(bridge.Bridge.prototype, "setData");
    chart.setViewport({ min: 40, max: 60 });
    dom.tick();
    chart.update({ viewport: { min: 10, max: 30 } });
    dom.tick();
    chart.clearViewport();
    dom.tick();
    expect(setData).not.toHaveBeenCalled();
  });

  it("sends the window before the build on a new engine after a kind switch", async () => {
    const { dom, bridge, createChart } = await setup();
    const chart = createChart(dom.container(), wide());
    chart.setViewport({ min: 40, max: 60 });
    dom.tick();
    chart.update({ series: [{ type: "bar", y: [1, 2] }], xAxis: { categories: ["a", "b"] } });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: -0.5, max: 1.5 }); // the request is limited to the bars
    const set = vi.spyOn(bridge.Bridge.prototype, "setViewport");
    const build = vi.spyOn(bridge.Bridge.prototype, "build");
    chart.update({ series: wide().series, xAxis: {} });
    dom.tick();
    expect(set).toHaveBeenCalledWith(40, 60);
    expect(set.mock.invocationCallOrder[0]).toBeLessThan(build.mock.invocationCallOrder[0]);
    expect(chart.getViewport()).toMatchObject({ min: 40, max: 60 });
  });

  it("sends the request of a bar chart to the engine and draws its window", async () => {
    const { dom, bridge, createChart, onError } = await setup();
    const box = dom.container();
    const n = 40;
    const bar = { series: [{ type: "bar" as const, x: Array.from({ length: n }, (_, i) => i), y: Array.from({ length: n }, (_, i) => i % 9) }], xAxis: { type: "value" as const }, onError };
    const chart = createChart(box, bar);
    dom.tick();
    const before = drawn(box);
    const set = vi.spyOn(bridge.Bridge.prototype, "setViewport");
    chart.setViewport({ min: 10, max: 20 });
    dom.tick();
    expect(drawn(box)).not.toBe(before);
    expect(set).toHaveBeenCalledWith(10, 20);
    expect(chart.getViewport()).toMatchObject({ min: 10, max: 20 });
    expect(onError).not.toHaveBeenCalled();
  });
});

describe("mixed charts", () => {
  const cats = { categories: ["a", "b", "c"] };
  const mixed = (extra: Partial<ChartOptions> = {}): ChartOptions => ({
    series: [
      { type: "bar", y: [1, 2, 3] },
      { type: "line", y: [3, 1, 2] },
    ],
    xAxis: cats,
    ...extra,
  });

  it("draws bars and a line on one chart", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    createChart(box, mixed({ onError }));
    dom.tick();
    expect(onError).not.toHaveBeenCalled();
    expect(texts(box)).toEqual(expect.arrayContaining(["a", "b", "c"]));
    expect(named(calls(box), "stroke").length).toBeGreaterThan(0);
  });

  it("one bridge is kept when the first series type changes", async () => {
    const { dom, bridge, createChart, onError } = await setup();
    const free = vi.spyOn(bridge.Bridge.prototype, "free");
    const sent = vi.spyOn(bridge.Bridge.prototype, "setData");
    const box = dom.container();
    const chart = createChart(box, line({ onError }));
    dom.tick();
    chart.update({ series: [{ type: "bar", y: [1, 2, 3] }, { type: "line", y: [3, 1, 2] }], xAxis: cats });
    dom.tick();
    chart.update({ series: [{ type: "line", y: [3, 1, 2] }, { type: "bar", y: [1, 2, 3] }] });
    dom.tick();
    expect(onError).not.toHaveBeenCalled();
    expect(sent).toHaveBeenCalledTimes(3);
    expect(new Set(sent.mock.contexts).size).toBe(1);
    expect(free).not.toHaveBeenCalled();
  });

  it("the bar-count warning counts bars over all bar series once", async () => {
    const spy = vi.spyOn(console, "warn").mockImplementation(() => {});
    const { dom, createChart } = await setup();
    const x = Array.from({ length: 6000 }, (_, i) => i);
    const y = Array.from({ length: 6000 }, () => 1);
    const bars = (): ChartOptions["series"] => [
      { type: "bar", x, y },
      { type: "bar", x, y },
    ];
    const warned = () => spy.mock.calls.filter((c) => String(c[0]).includes("bars"));
    const chart = createChart(dom.container(), { series: bars(), xAxis: { type: "value" } });
    dom.tick();
    expect(warned()).toHaveLength(1);
    expect(String(warned()[0][0])).toContain("12000 bars");
    chart.update({ series: bars() });
    dom.tick();
    expect(warned()).toHaveLength(1);
  });

  it("aria-label names the series types of a mixed chart", async () => {
    const { dom, createChart } = await setup();
    const box = dom.container();
    createChart(box, mixed());
    dom.tick();
    expect(canvasOf(box).attributes["aria-label"]).toBe("bar and line chart, 2 series");
  });

  it("an evenly spaced line array is read once and sent as start and step", async () => {
    const { dom, bridge, createChart, onError } = await setup();
    const sent = vi.spyOn(bridge.Bridge.prototype, "setData");
    const chart = createChart(dom.container(), { series: [{ type: "line", x: Float64Array.of(10, 12, 14), y: [1, 2, 3] }], onError });
    dom.tick();
    expect(sent.mock.calls[0][0].series[0]!.x).toEqual({ start: 10, step: 2 });
    expect(chart.getViewport()).toMatchObject({ min: 10, max: 14 });
    expect(onError).not.toHaveBeenCalled();
  });

  it("a category chart sends no x for any series", async () => {
    const { dom, bridge, createChart, onError } = await setup();
    const sent = vi.spyOn(bridge.Bridge.prototype, "setData");
    createChart(dom.container(), mixed({ onError }));
    dom.tick();
    const data = sent.mock.calls[0][0];
    expect(data.series.map((s) => (s.x as Float64Array).length)).toEqual([0, 0]);
    expect(data.series.map((s) => s.y.length)).toEqual([3, 3]);
    expect(data.labels?.joined).toBe("abc");
    expect(onError).not.toHaveBeenCalled();
  });

  it("always sends the labels, an empty list clearing the last ones", async () => {
    const { dom, createChart, onError } = await setup();
    const { WasmChart } = await import("../src/wasm/oviyan_ffi.js");
    const labels = vi.spyOn(WasmChart.prototype, "set_labels");
    const box = dom.container();
    const chart = createChart(box, mixed({ onError }));
    dom.tick();
    chart.update({ series: [{ type: "line", x: [0, 1, 2], y: [1, 3, 2] }], xAxis: { type: "value" } });
    dom.tick();
    expect(labels).toHaveBeenCalledTimes(2);
    expect(labels.mock.calls[1]).toEqual(["", new Uint32Array([0])]);
    expect(onError).not.toHaveBeenCalled();
  });

  it("the legend item carries the series kind", async () => {
    const { dom, createChart, onError } = await setup();
    const chart = createChart(dom.container(), mixed({ onError }));
    dom.tick();
    expect(chart.getLegendItems().map((i) => i.kind)).toEqual(["bar", "line"]);
    expect(onError).not.toHaveBeenCalled();
  });
});

describe("hover access", () => {
  const first = { type: "line" as const, x: [0, 1, 2], y: [1, 3, 2] };

  it("speaks wasm API 15", async () => {
    const { bridge } = await setup();
    expect(bridge.WASM_API_VERSION).toBe(15);
  });

  it("hitTest has no hit before a build", async () => {
    const { bridge } = await setup();
    const b = new bridge.Bridge(() => 5);
    const r = b.hitTest(10, 10, 0);
    expect(r.nearest).toBe(-1);
    expect(r.hits).toHaveLength(0);
    expect(r.overlay).toBeNull();
    b.free();
  });

  it("an overlay copy survives the next build", async () => {
    const { bridge } = await setup();
    const { encodeOptions } = await import("../src/options.ts");
    const b = new bridge.Bridge(() => 5);
    const data = { series: [{ x: Float64Array.from(first.x), y: Float32Array.from(first.y) }], blob: encodeOptions([first]) };
    expect(b.setData(data)).toBe(0);
    const built = b.build(300, 200, 1);
    const p = built.view!.plot;
    const r = b.hitTest(p.left + p.width / 2, p.top + p.height / 2, 0);
    expect(r.overlay).not.toBeNull();
    expect(r.hits.length % 10).toBe(0);
    const copy = r.overlay!.slice();
    b.build(100, 100, 1);
    b.hitTest(-50, -50, 0);
    expect(r.overlay).toEqual(copy);
    b.free();
  });

  it("describe reports axis, categories and one entry per series after a draw", async () => {
    const { dom, createChart, viewportControl } = await setup();
    const chart = createChart(dom.container(), {
      series: [{ type: "bar", y: [1, 2], name: "a", color: "#ff0000" }, { type: "line", y: [2, 1], yAxis: 1 }],
      xAxis: { categories: ["p", "q"] },
      yAxis: [{}, { unit: "kg" }],
    });
    const control = viewportControl(chart);
    expect(control.describe().series).toEqual([]);
    dom.tick();
    const d = control.describe();
    expect(d.axis).toBe("category");
    expect(d.categories).toEqual(["p", "q"]);
    expect(d.series).toEqual([
      { name: "a", color: 0xff0000ff, kind: "bar", unit: undefined },
      { name: "Series 2", color: expect.any(Number), kind: "line", unit: "kg" },
    ]);
    expect(control.hitTest(10, 10, 0)).not.toBeNull();
    chart.destroy();
    expect(control.hitTest(10, 10, 0)).toBeNull();
  });

  it("describe reports a time axis with its zone", async () => {
    const { dom, createChart, viewportControl } = await setup();
    const chart = createChart(dom.container(), { series: [first], xAxis: { type: "time", tz: "Asia/Kolkata" } });
    dom.tick();
    const d = viewportControl(chart).describe();
    expect([d.axis, d.tz, d.categories]).toEqual(["time", "Asia/Kolkata", []]);
  });

  it("an update of tooltip or onHover alone does not redraw", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, line({ onError }));
    dom.tick();
    const before = draws(box);
    chart.update({ tooltip: { mode: "solo" }, onHover: () => {} });
    expect(dom.pendingFrames()).toBe(0);
    dom.tick();
    expect(draws(box)).toBe(before);
    expect(onError).not.toHaveBeenCalled();
  });
});

describe("hidden mask through the bridge", () => {
  /** A bridge with `n` line series (and a bottom legend) already holding its data. */
  async function withSeries(n: number) {
    const s = await setup();
    const { encodeOptions } = await import("../src/options.ts");
    const series = Array.from({ length: n }, () => ({ type: "line" as const, y: [1, 2] }));
    const sent = series.map(() => ({ x: new Float64Array([0, 1]), y: new Float32Array([1, 2]) }));
    const b = new s.bridge.Bridge(() => 6);
    expect(b.setData({ series: sent, blob: encodeOptions(series, undefined, [], false, {}) })).toBe(0);
    return { ...s, b };
  }

  it("hides the series of the set bits and reads the legend cells", async () => {
    const { b } = await withSeries(3);
    const first = b.build(400, 300, 1);
    expect(first.items.map((i) => i.visible)).toEqual([true, true, true]);
    expect(first.legend?.rects).toHaveLength(3);
    for (const r of first.legend!.rects) expect(r.width > 0 && r.height > 0).toBe(true);
    b.setHidden(0b010);
    const next = b.build(400, 300, 1);
    expect(next.items.map((i) => i.visible)).toEqual([true, false, true]);
    expect(next.legend?.rects).toEqual(first.legend?.rects);
  });

  it("treats bit 31 as unsigned", async () => {
    const { b } = await withSeries(32);
    b.setHidden(1 << 31);
    const items = b.build(400, 300, 1).items;
    expect(items.map((i, k) => (i.visible ? -1 : k)).filter((k) => k >= 0)).toEqual([31]);
  });

  it("calls the engine only when the mask changes, and never re-uploads data", async () => {
    const { b } = await withSeries(2);
    const { WasmChart } = await import("../src/wasm/oviyan_ffi.js");
    const hide = vi.spyOn(WasmChart.prototype, "set_hidden");
    const add = vi.spyOn(WasmChart.prototype, "add_series");
    const clear = vi.spyOn(WasmChart.prototype, "clear_series");
    const names = vi.spyOn(WasmChart.prototype, "legend_names");
    b.build(400, 300, 1);
    b.setHidden(0);
    b.build(400, 300, 1);
    expect(hide).not.toHaveBeenCalled();
    expect(names).toHaveBeenCalledTimes(1); // the cache survives an unchanged mask
    b.setHidden(0b01);
    b.setHidden(0b01);
    expect(hide).toHaveBeenCalledTimes(1);
    b.build(400, 300, 1);
    expect(names).toHaveBeenCalledTimes(2); // cleared by the change
    b.setHidden(0b10);
    b.build(400, 300, 1);
    expect([add.mock.calls.length, clear.mock.calls.length]).toEqual([0, 0]);
  });
});

describe("evenly spaced x through the bridge", () => {
  /** Sends one series with this x and y, and tells which engine call took it. */
  async function route(x: number[], yLen = x.length) {
    const s = await setup();
    const { encodeOptions } = await import("../src/options.ts");
    const { WasmChart } = await import("../src/wasm/oviyan_ffi.js");
    const stored = vi.spyOn(WasmChart.prototype, "add_series");
    const regular = vi.spyOn(WasmChart.prototype, "add_series_regular");
    const b = new s.bridge.Bridge(() => 6);
    const series = [{ type: "line" as const, y: new Array(yLen).fill(1) }];
    const sent = [{ x: Float64Array.from(x), y: new Float32Array(yLen).fill(1) }];
    expect(b.setData({ series: sent, blob: encodeOptions(series, undefined, [], false, {}) })).toBe(0);
    const out = { regular: regular.mock.calls.map((c) => c.slice(0, 2)), stored: stored.mock.calls.length };
    b.free();
    vi.restoreAllMocks();
    return out;
  }

  it("sends only x0, the step and y for an exact run", async () => {
    expect(await route([10, 12, 14, 16])).toEqual({ regular: [[10, 2]], stored: 0 });
    expect(await route([0.1, 0.2, 0.30000000000000004])).toEqual({ regular: [[0.1, 0.1]], stored: 0 });
  });

  it("keeps the array for anything else", async () => {
    for (const x of [[0, 1, 2, 4], [0, 0, 0], [3, 2, 1], [7], [], [0, 1, NaN], [0, Infinity]]) {
      expect(await route(x), String(x)).toEqual({ regular: [], stored: 1 });
    }
    // 0.1 + 2 * 0.1 is not 0.3, so a run the engine could not reproduce stays stored
    expect(await route([0.1, 0.2, 0.3])).toEqual({ regular: [], stored: 1 });
    // x shorter than y: the engine pairs them up to the shorter
    expect(await route([0, 1, 2], 5)).toEqual({ regular: [], stored: 1 });
  });
});

describe("hidden series state", () => {
  const ids = (n: number, extra: Partial<ChartOptions> = {}): ChartOptions => ({
    series: Array.from({ length: n }, (_, i) => ({ type: "line" as const, id: `s${i}`, y: [1 + i, 2 + i] })),
    ...extra,
  });

  /** A drawn chart whose events are collected; `toggle(i, solo)` is the legend's gesture. */
  async function open(options: ChartOptions, width = 320, height = 180) {
    const s = await setup();
    const box = s.dom.container(width, height);
    const events: string[][] = [];
    const chart = s.createChart(box, { onError: s.onError, onHiddenSeriesChange: (k) => events.push(k), ...options });
    s.dom.tick();
    const control = s.viewportControl(chart);
    const toggle = (i: number, solo = false) => {
      control.toggleSeries(i, solo);
      s.dom.tick();
    };
    const shown = () => chart.getLegendItems().map((i) => i.visible);
    return { ...s, box, chart, control, events, toggle, shown };
  }

  it("hides and shows a series by gesture and reports each real change once", async () => {
    const t = await open(ids(3));
    expect(t.events).toEqual([]); // never on mount
    expect(t.shown()).toEqual([true, true, true]);
    expect(t.chart.getLegendItems().map((i) => i.id)).toEqual(["s0", "s1", "s2"]);
    t.toggle(1);
    expect(t.shown()).toEqual([true, false, true]);
    expect(t.events).toEqual([["s1"]]);
    t.toggle(1);
    expect(t.shown()).toEqual([true, true, true]);
    expect(t.events).toEqual([["s1"], []]);
    expect(t.onError).not.toHaveBeenCalled();
  });

  it("keys a series without an id by its index", async () => {
    const t = await open({ series: [{ type: "line", y: [1, 2] }, { type: "line", y: [2, 1] }, { type: "line", y: [3, 3] }] });
    expect(t.chart.getLegendItems().map((i) => i.id)).toEqual(["#0", "#1", "#2"]);
    t.toggle(2);
    expect(t.events).toEqual([["#2"]]);
  });

  it("refuses to hide the last visible series, without an event", async () => {
    const t = await open(ids(2, { defaultHiddenSeries: ["s1"] }));
    expect(t.shown()).toEqual([true, false]);
    t.toggle(0);
    expect(t.shown()).toEqual([true, false]);
    expect(t.events).toEqual([]);
  });

  it("solos a series and shows all again on a second solo; the payload drops unknown keys", async () => {
    const t = await open(ids(3, { defaultHiddenSeries: ["gone"] }));
    t.toggle(2, true);
    expect(t.shown()).toEqual([false, false, true]);
    expect(t.events).toEqual([["s0", "s1"]]);
    t.toggle(2, true);
    expect(t.shown()).toEqual([true, true, true]);
    expect(t.events[1]).toEqual([]);
  });

  it("keeps keys that match no series when a gesture toggles another", async () => {
    const t = await open(ids(3, { defaultHiddenSeries: ["gone"] }));
    t.toggle(0);
    expect(t.events).toEqual([["gone", "s0"]]);
  });

  it("starts from defaultHiddenSeries, which only the first accepted options set", async () => {
    const t = await open(ids(3, { defaultHiddenSeries: ["s1"] }));
    expect(t.shown()).toEqual([true, false, true]);
    t.chart.update({ defaultHiddenSeries: ["s2"] });
    t.dom.tick();
    expect(t.shown()).toEqual([true, false, true]);
  });

  it("takes defaultHiddenSeries from the first accepted options after a rejected first call", async () => {
    const s = await setup();
    const box = s.dom.container(320, 180);
    const bad = ids(2, { defaultHiddenSeries: ["s0"] });
    bad.series[1] = { ...bad.series[1], id: "s0" }; // duplicate id
    const chart = s.createChart(box, { onError: s.onError, ...bad });
    s.dom.tick();
    expect(s.onError).toHaveBeenCalled();
    chart.update({ series: ids(2).series, defaultHiddenSeries: ["s1"] });
    s.dom.tick();
    expect(chart.getLegendItems().map((i) => i.visible)).toEqual([true, false]);
  });

  it("changes nothing in controlled mode until the host passes the new set", async () => {
    const t = await open(ids(3, { hiddenSeries: [] }));
    t.toggle(1);
    expect(t.events).toEqual([["s1"]]);
    expect(t.shown()).toEqual([true, true, true]); // the host has not echoed it: a veto
    t.chart.update({ hiddenSeries: t.events[0] });
    t.dom.tick();
    expect(t.shown()).toEqual([true, false, true]);
    expect(t.events).toHaveLength(1); // no event for a host change
  });

  it("lets hiddenSeries win over defaultHiddenSeries", async () => {
    const t = await open(ids(3, { hiddenSeries: ["s2"], defaultHiddenSeries: ["s0"] }));
    expect(t.shown()).toEqual([true, true, false]);
  });

  describe("the x window stays when a series is hidden", () => {
    const x = [0, 10, 25, 40];
    const line = (id: string, ys: number[], at = x) => ({ type: "line" as const, id, x: at, y: ys });
    const bar = (id: string, ys: number[], at = x) => ({ type: "bar" as const, id, x: at, y: ys });
    const cases: [string, ChartOptions][] = [
      ["category bars", { series: [bar("a", [1, 2, 3, 4]), bar("b", [4, 3, 2, 1])], xAxis: { type: "category", categories: ["p", "q", "r", "s"] } }],
      ["value-axis bars", { series: [bar("a", [1, 2, 3, 4]), bar("b", [4, 3, 2, 1])], xAxis: { type: "value" } }],
      ["time lines", { series: [line("a", [1, 2, 3, 4]), line("b", [4, 3, 2, 1], [5, 15, 30, 45])], xAxis: { type: "time" } }],
      ["a mixed chart", { series: [line("a", [1, 2, 3, 4]), bar("b", [4, 3, 2, 1])], xAxis: { type: "value" } }],
    ];
    for (const [name, options] of cases) {
      it(name, async () => {
        const t = await open(options);
        const all = t.chart.getViewport();
        const pin = vi.spyOn(t.bridge.Bridge.prototype, "setViewport");
        const clear = vi.spyOn(t.bridge.Bridge.prototype, "clearViewport");
        t.toggle(1);
        expect(t.shown()).toEqual([true, false]);
        // the engine is told the window drawn with everything shown, or it would narrow x to what is left
        expect(pin).toHaveBeenLastCalledWith(all.min, all.max);
        expect(clear).not.toHaveBeenCalled();
        const { min, max } = t.chart.getViewport();
        expect([min, max]).toEqual([all.min, all.max]);
        t.toggle(1); // nothing hidden and no request: the engine draws all the data again
        expect(clear).toHaveBeenCalled();
      });
    }
  });

  it("returns to its own set, from the last host value, when hiddenSeries goes undefined", async () => {
    const t = await open(ids(3, { hiddenSeries: ["s1"] }));
    t.chart.update({ hiddenSeries: undefined });
    t.dom.tick();
    expect(t.shown()).toEqual([true, false, true]);
    t.toggle(0);
    expect(t.shown()).toEqual([false, false, true]);
    expect(t.events).toEqual([["s1", "s0"]]); // a new key goes last
  });

  it("applies a host set that hides every series (the rule restricts the viewer only)", async () => {
    const t = await open(ids(2, { hiddenSeries: ["s0", "s1"] }));
    expect(t.shown()).toEqual([false, false]);
    expect(t.onError).not.toHaveBeenCalled();
  });

  it("ignores unknown keys and keeps the set across new series data", async () => {
    const t = await open(ids(3, { hiddenSeries: ["gone", "s1"] }));
    expect(t.shown()).toEqual([true, false, true]);
    t.chart.update({ series: ids(3).series.map((s) => ({ ...s, y: [5, 6] })) });
    t.dom.tick();
    expect(t.shown()).toEqual([true, false, true]);
  });

  it("follows an id when the series are reordered or one is removed (and an index otherwise)", async () => {
    const t = await open(ids(3, { defaultHiddenSeries: ["s1"] }));
    const [a, b, c] = ids(3).series;
    t.chart.update({ series: [c, b, a] });
    t.dom.tick();
    expect(t.shown()).toEqual([true, false, true]);
    t.chart.update({ series: [a, b] });
    t.dom.tick();
    expect(t.shown()).toEqual([true, false]);
    t.chart.update({ series: [b, a] });
    t.dom.tick();
    expect(t.shown()).toEqual([false, true]);
    // without ids the state follows the position
    const bare = (n: number) => Array.from({ length: n }, () => ({ type: "line" as const, y: [1, 2] }));
    const u = await open({ series: bare(3), defaultHiddenSeries: ["#1"] });
    u.chart.update({ series: bare(2) });
    u.dom.tick();
    expect(u.shown()).toEqual([true, false]);
  });

  it("fresh getLegendItems after a toggle; a throwing listener is caught", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const s = await setup();
    const box = s.dom.container(320, 180);
    const chart = s.createChart(box, {
      onError: s.onError,
      onHiddenSeriesChange: () => {
        throw new Error("listener");
      },
      ...ids(2),
    });
    s.dom.tick();
    s.viewportControl(chart).toggleSeries(1, false);
    s.dom.tick();
    expect(chart.getLegendItems().map((i) => i.visible)).toEqual([true, false]);
    expect(warn).toHaveBeenCalled();
    expect(s.onError).not.toHaveBeenCalled();
  });

  it("ignores the mask on a chart with one series", async () => {
    const t = await open(ids(1, { hiddenSeries: ["s0"] }));
    expect(t.shown()).toEqual([true]);
    t.toggle(0);
    expect(t.events).toEqual([]);
  });

  it("redraws on a hiddenSeries change without sending data; a callback-only change does nothing", async () => {
    const t = await open(ids(3));
    const { WasmChart } = await import("../src/wasm/oviyan_ffi.js");
    const set = vi.spyOn(t.bridge.Bridge.prototype, "setData");
    const add = vi.spyOn(WasmChart.prototype, "add_series");
    const before = draws(t.box);
    t.chart.update({ hiddenSeries: ["s0"] });
    t.dom.tick();
    expect(draws(t.box)).toBe(before + 1);
    t.chart.update({ legend: { toggle: false } });
    t.dom.tick();
    expect(draws(t.box)).toBe(before + 2);
    const redrawn = draws(t.box);
    t.chart.update({ onHiddenSeriesChange: () => {} });
    t.dom.tick();
    expect(draws(t.box)).toBe(redrawn); // not even a redraw
    expect([set.mock.calls.length, add.mock.calls.length]).toEqual([0, 0]);
    // a legend change that reaches the blob still sends the data
    t.chart.update({ legend: { position: "right" } });
    t.dom.tick();
    expect(set).toHaveBeenCalled();
  });

  it("a second click retries a failed un-hide; onError fires once per failing mask", async () => {
    const n = 300_000;
    const bars = (hidden?: string[]): ChartOptions => ({
      series: ["a", "b"].map((id) => ({ type: "bar" as const, id, x: Float64Array.from({ length: n }, (_, i) => i), y: new Float32Array(n).fill(1) })),
      xAxis: { type: "value" as const },
      hiddenSeries: hidden,
      defaultHiddenSeries: hidden ? undefined : ["b"],
    });
    const t = await open(bars());
    expect(t.shown()).toEqual([true, false]);
    expect(t.onError).not.toHaveBeenCalled();
    const build = vi.spyOn(t.bridge.Bridge.prototype, "build");
    const first = draws(t.box);
    t.toggle(1); // both shown: 600,000 bars, over the cap
    expect(t.onError).toHaveBeenCalledTimes(1);
    expect(t.onError.mock.calls[0][0]).toBe(ERRORS.TooManyItems);
    expect(t.events).toEqual([[]]);
    expect(draws(t.box)).toBe(first); // the last good canvas stays
    expect(t.shown()).toEqual([true, false]); // and so does the state it shows
    t.dom.resize(t.box, 300, 180);
    t.dom.tick();
    expect(t.onError).toHaveBeenCalledTimes(1);
    const before = build.mock.calls.length;
    t.toggle(1); // the retry: no event (the set is unchanged), a new build, the same failing mask
    expect(build.mock.calls.length).toBeGreaterThan(before);
    expect(t.events).toEqual([[]]);
    expect(t.onError).toHaveBeenCalledTimes(1);
    // smaller data lets the same set build
    t.chart.update({ series: bars().series.map((s) => ({ ...s, x: [0, 1], y: [1, 1] })) });
    t.dom.tick();
    expect(t.shown()).toEqual([true, true]);
  });
});

describe("candlestick", () => {
  const candle = (extra: object = {}) =>
    ({ type: "candlestick", name: "p", x: [0, 1, 2], open: [2, 4, 3.5], high: [5, 6, 7], low: [1, 3, 3], y: [4, 3.5, 6], ...extra }) as ChartOptions["series"][number];
  const fills = (box: FakeContainer) => named(calls(box), "set fillStyle").map((c) => c[1]);

  it("draws rising and falling candles and names the kind", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [candle()], onError });
    dom.tick();
    expect(onError).not.toHaveBeenCalled();
    expect(fills(box)).toEqual(expect.arrayContaining(["#0a9e86ff", "#c4262eff"]));
    expect(chart.getLegendItems()[0]).toMatchObject({ kind: "candlestick", color: "#0a9e86ff" });
    expect(canvasOf(box).attributes["aria-label"]).toBe("candlestick chart");
  });

  it("reports unequal lengths, refuses long arrays before copying them, and will not mix with bars", async () => {
    const { dom, createChart, onError } = await setup();
    const draw = (options: ChartOptions) => {
      createChart(dom.container(), { ...options, onError });
      dom.tick();
      return onError.mock.calls.at(-1)?.[0];
    };
    expect(draw({ series: [candle({ high: [5, 6] })] })).toBe(ERRORS.LengthMismatch);
    expect(draw({ series: [candle({ open: new Array(10).fill(1) })], maxPoints: 5 })).toBe(ERRORS.LengthMismatch);
    expect(draw({ series: [candle(), { type: "bar", x: [0, 1, 2], y: [1, 2, 3] }], xAxis: { type: "value" } })).toBe(ERRORS.CandlestickMix);
  });
});

describe("heatmap", () => {
  const heat = (extra: object = {}) =>
    ({ type: "heatmap", name: "load", columns: 2, y: [1, 2, 3, 4], ...extra }) as ChartOptions["series"][number];
  const fills = (box: FakeContainer) => named(calls(box), "set fillStyle").map((c) => c[1]);

  it("draws cells and a colour key, and offers nothing to zoom", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [heat({ rows: ["Mon", "Tue"] })], xAxis: { categories: ["am", "pm"] }, onError });
    dom.tick();
    expect(onError).not.toHaveBeenCalled();
    expect(fills(box)).toEqual(expect.arrayContaining(["#eff3ffff", "#08519cff"]));
    expect(texts(box)).toEqual(expect.arrayContaining(["Mon", "Tue", "am", "pm", "1.0", "4.0"]));
    expect(box.children).toHaveLength(1); // no legend box
    expect(chart.getLegendItems()[0]).toMatchObject({ kind: "heatmap", color: "#08519cff" });
    expect(canvasOf(box).attributes["aria-label"]).toBe("heatmap chart");
  });

  const long = (): ChartOptions => ({ series: [{ type: "line", y: Array.from({ length: 101 }, (_, i) => i % 7) }] });

  it("ignores the viewport, and leaves none behind for the next chart", async () => {
    const { dom, createChart, onError } = await setup();
    const log: unknown[] = [];
    const chart = createChart(dom.container(), { series: [heat()], viewport: { min: 30, max: 60 }, onViewportChange: (e) => log.push(e), onError });
    dom.tick();
    const before = chart.getViewport();
    expect(before).toMatchObject({ min: 0, max: 1 });
    chart.setViewport({ min: 20, max: 40 });
    dom.tick();
    chart.clearViewport();
    dom.tick();
    expect(chart.getViewport()).toEqual(before);
    chart.update(long());
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 30, max: 60 }); // the one the host asked for at the start
    expect(log).toEqual([]);
    expect(onError).not.toHaveBeenCalled();
  });

  it("keeps a line chart's window over a visit to a heatmap, with no events", async () => {
    const { dom, createChart } = await setup();
    const log: unknown[] = [];
    const chart = createChart(dom.container(), { ...long(), onViewportChange: (e) => log.push(e) });
    dom.tick();
    chart.setViewport({ min: 20, max: 40 });
    dom.tick();
    log.length = 0;
    chart.update({ series: [heat()] });
    dom.tick();
    chart.setViewport({ min: 50, max: 60 });
    dom.tick();
    chart.update(long());
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 20, max: 40 });
    expect(log).toEqual([]);
  });

  it("is left out of a group", async () => {
    const { dom, createChart } = await setup();
    const log: unknown[] = [];
    const box = dom.container();
    createChart(box, { series: [heat()], group: "g", onViewportChange: (e) => log.push(e) });
    const chart = createChart(dom.container(), { ...long(), group: "g" });
    dom.tick();
    const drawn = calls(box).length;
    chart.setViewport({ min: 20, max: 40 });
    dom.tick();
    expect(calls(box)).toHaveLength(drawn);
    expect(log).toEqual([]);
  });

  it("goes to a line chart and back", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [heat()], onError });
    dom.tick();
    chart.update(line());
    dom.tick();
    chart.update({ series: [heat({ colorScale: { type: "diverging", center: 2 } })], xAxis: {} });
    dom.tick();
    expect(onError).not.toHaveBeenCalled();
    expect(fills(box)).toContain("#b2182bff");
    expect(chart.getLegendItems()).toHaveLength(1);
  });
});

describe("pie", () => {
  const pie = (extra: object = {}) =>
    ({ type: "pie", names: ["a", "b", "c"], y: [5, 3, 2], ...extra }) as ChartOptions["series"][number];
  const fills = (box: FakeContainer) => named(calls(box), "set fillStyle").map((c) => c[1]);
  const arcs = (box: FakeContainer) => named(calls(box), "arc").length;

  it("draws slices and a legend, with slice names as ids and nothing to zoom", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const log: unknown[] = [];
    const chart = createChart(box, { series: [pie({ innerRadius: 0.5 })], group: "g", onViewportChange: (e) => log.push(e), onError });
    dom.tick();
    expect(onError).not.toHaveBeenCalled();
    expect(arcs(box)).toBeGreaterThan(0);
    expect(fills(box)).toEqual(expect.arrayContaining(["#2c5282ff", "#d9621eff", "#0a9e86ff"]));
    expect(chart.getLegendItems().map((i) => [i.id, i.kind, i.visible])).toEqual([["a", "pie", true], ["b", "pie", true], ["c", "pie", true]]);
    expect(canvasOf(box).attributes["aria-label"]).toBe("pie chart");
    chart.setViewport({ min: 1, max: 2 });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 1 });
    expect(log).toEqual([]);
  });

  it("toggles and solos slices by name, and keeps the last one", async () => {
    const { dom, createChart, viewportControl } = await setup();
    const events: string[][] = [];
    const chart = createChart(dom.container(), { series: [pie()], onHiddenSeriesChange: (k) => events.push(k) });
    dom.tick();
    const toggle = (i: number, solo = false) => {
      viewportControl(chart).toggleSeries(i, solo);
      dom.tick();
      return chart.getLegendItems().map((item) => item.visible);
    };
    expect(toggle(0)).toEqual([false, true, true]);
    expect(toggle(1)).toEqual([false, false, true]);
    expect(toggle(2)).toEqual([false, false, true]); // the last visible slice stays
    expect(toggle(1, true)).toEqual([false, true, false]);
    expect(toggle(1, true)).toEqual([true, true, true]);
    expect(events).toEqual([["a"], ["a", "b"], ["a", "c"], []]);
  });

  it("hides the names the host gives, ignoring unknown ones", async () => {
    const { dom, createChart, onError } = await setup();
    const chart = createChart(dom.container(), { series: [pie()], hiddenSeries: ["b", "zz"], onError });
    dom.tick();
    expect(chart.getLegendItems().map((i) => i.visible)).toEqual([true, false, true]);
    chart.update({ hiddenSeries: [] });
    dom.tick();
    expect(chart.getLegendItems().map((i) => i.visible)).toEqual([true, true, true]);
    expect(onError).not.toHaveBeenCalled();
  });

  it("goes to a line chart and back", async () => {
    const { dom, createChart, onError } = await setup();
    const box = dom.container();
    const chart = createChart(box, { series: [pie()], onError });
    dom.tick();
    chart.update(line());
    dom.tick();
    expect(chart.getLegendItems().map((i) => i.id)).toEqual(["#0"]);
    chart.update({ series: [pie({ names: ["<&\"", "b", "c"] })] });
    dom.tick();
    expect(chart.getLegendItems()[0]!.name).toBe("<&\"");
    expect(onError).not.toHaveBeenCalled();
  });
});
