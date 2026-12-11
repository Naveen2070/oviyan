// mountChart: what every framework wrapper relies on. Real engine, browser doubles.
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ComponentOptions } from "../src/mount.ts";
import { canvasOf, descendants, fakeDom, type FakeContainer } from "./doubles.ts";

const wasm = () => readFileSync(new URL("../src/wasm/oviyan_ffi_bg.wasm", import.meta.url));

async function setup() {
  vi.resetModules();
  const dom = fakeDom();
  const bridge = await import("../src/bridge.ts");
  const { mountChart } = await import("../src/mount.ts");
  bridge.initFromBytes(wasm());
  const copies = vi.spyOn(bridge.Bridge.prototype, "setData");
  return { dom, mountChart, copies };
}
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const series: ComponentOptions["series"] = [{ type: "line", y: [1, 3, 2] }];
const draws = (box: FakeContainer) => canvasOf(box).calls.filter((c) => c[0] === "clearRect").length;

describe("mountChart", () => {
  it("mounts and draws", async () => {
    const { dom, mountChart } = await setup();
    const box = dom.container();
    mountChart(box, { series });
    dom.tick();
    expect(box.children).toHaveLength(1);
    expect(draws(box)).toBe(1);
  });

  it("does nothing when the same references are set again", async () => {
    const { dom, mountChart, copies } = await setup();
    const xAxis = {};
    const chart = mountChart(dom.container(), { series, xAxis, width: 100 });
    dom.tick();
    chart.set({ series, xAxis, width: 100, onError: () => {} });
    expect(dom.pendingFrames()).toBe(0);
    expect(copies).toHaveBeenCalledTimes(1);
  });

  it("redraws a new size without copying data", async () => {
    const { dom, mountChart, copies } = await setup();
    const box = dom.container();
    const chart = mountChart(box, { series });
    dom.tick();
    chart.set({ series, width: 100 });
    dom.tick();
    expect(canvasOf(box).width).toBe(100);
    expect(copies).toHaveBeenCalledTimes(1);
  });

  it("copies a new series once", async () => {
    const { dom, mountChart, copies } = await setup();
    const chart = mountChart(dom.container(), { series });
    dom.tick();
    chart.set({ series: [...series] });
    dom.tick();
    expect(copies).toHaveBeenCalledTimes(2);
  });

  // a component often builds the object anew on each render, and an update copies all the data
  it("compares legend by its values", async () => {
    const { dom, mountChart, copies } = await setup();
    const box = dom.container();
    const chart = mountChart(box, { series, legend: { position: "bottom" } });
    dom.tick();
    chart.set({ series, legend: { position: "bottom" } });
    expect(dom.pendingFrames()).toBe(0);
    expect(canvasOf(box).height).toBe(158);
    chart.set({ series, legend: { position: "left" } });
    dom.tick();
    expect([canvasOf(box).width, copies.mock.calls.length]).toEqual([192, 2]);
    chart.set({ series, legend: { position: "left", width: 100 } });
    dom.tick();
    expect(canvasOf(box).width).toBe(220);
    chart.set({ series, legend: false });
    dom.tick();
    expect([canvasOf(box).height, copies.mock.calls.length]).toEqual([180, 4]);
  });

  it("resets a size that is removed", async () => {
    const { dom, mountChart } = await setup();
    const box = dom.container(320, 180);
    const chart = mountChart(box, { series, width: 100 });
    dom.tick();
    chart.set({ series });
    dom.tick();
    expect(canvasOf(box).width).toBe(320);
  });

  it("loses nothing from a rejected set", async () => {
    const { dom, mountChart } = await setup();
    const onError = vi.fn();
    const box = dom.container();
    const chart = mountChart(box, { series, onError });
    dom.tick();
    chart.set({ series: [{ ...series[0], color: "red" }], width: 100, onError });
    expect(onError).toHaveBeenCalledWith(1002, expect.stringContaining("color"));
    chart.set({ series: [{ ...series[0], color: "#112233" }], width: 100, onError });
    dom.tick();
    expect(canvasOf(box).width).toBe(100);
  });

  it("recovers from invalid first options", async () => {
    const { dom, mountChart } = await setup();
    const box = dom.container();
    const chart = mountChart(box, { series: [], width: 100, onError: () => {} });
    dom.tick();
    expect(draws(box)).toBe(0);
    chart.set({ series, width: 100 });
    dom.tick();
    expect(canvasOf(box).width).toBe(100);
  });

  it("calls only the newest error handler", async () => {
    const { dom, mountChart } = await setup();
    const [first, second] = [vi.fn(), vi.fn()];
    const chart = mountChart(dom.container(), { series, onError: first });
    dom.tick();
    chart.set({ series: [{ type: "line", x: [0], y: [1, 2] }], onError: second });
    dom.tick();
    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledWith(9, expect.any(String));
  });

  it("warns on the console without a handler", async () => {
    const { dom, mountChart } = await setup();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    mountChart(dom.container(), { series: [] });
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("InvalidOption"));
  });

  // a component dropped into a page with no height set anywhere
  it("gives a box without a height a default one, and says so once", async () => {
    const { dom, mountChart } = await setup();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const box = dom.container(320, 0);
    const onError = vi.fn();
    mountChart(box, { series, onError });
    for (let i = 0; i < 3; i++) {
      dom.tick();
      dom.resize(box, 320, 0);
    }
    expect([canvasOf(box).width, canvasOf(box).height]).toEqual([320, 300]);
    expect(warn.mock.calls).toEqual([[expect.stringContaining("has no height")]]);
    expect(onError).not.toHaveBeenCalled();
  });

  it("follows a height the box gets later", async () => {
    const { dom, mountChart } = await setup();
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const box = dom.container(320, 0);
    mountChart(box, { series });
    dom.tick();
    dom.resize(box, 320, 120);
    dom.tick();
    expect(canvasOf(box).height).toBe(120);
  });

  it("stays blank and quiet in a hidden box", async () => {
    const { dom, mountChart } = await setup();
    const warn = vi.spyOn(console, "warn");
    const box = dom.container(0, 0);
    mountChart(box, { series });
    dom.tick();
    expect(draws(box)).toBe(0);
    expect(warn).not.toHaveBeenCalled();
  });

  it("uses no default when a height is given", async () => {
    const { dom, mountChart } = await setup();
    const warn = vi.spyOn(console, "warn");
    const box = dom.container(320, 0);
    mountChart(box, { series, height: 50 });
    dom.tick();
    expect(canvasOf(box).height).toBe(50);
    expect(warn).not.toHaveBeenCalled();
  });

  it("keeps the newer options when onError sets them during an update", async () => {
    const { dom, mountChart, copies } = await setup();
    const fixed: ComponentOptions["series"] = [{ type: "line", y: [4, 5] }];
    const chart = mountChart(dom.container(), { series, onError: () => {} });
    dom.tick();
    const onError = () => chart.set({ series: fixed, onError });
    chart.set({ series: [{ type: "line", y: [1], color: "red" }], onError });
    dom.tick();
    chart.set({ series: fixed, onError });
    expect(dom.pendingFrames()).toBe(0);
    expect(copies).toHaveBeenCalledTimes(2);
  });

  it("removes the canvas on destroy and ignores later sets", async () => {
    const { dom, mountChart } = await setup();
    const box = dom.container();
    const chart = mountChart(box, { series });
    chart.destroy();
    expect(box.children).toHaveLength(0);
    expect(() => chart.set({ series: [...series] })).not.toThrow();
    expect(() => chart.destroy()).not.toThrow();
  });
});

describe("mountChart viewport", () => {
  const wide: ComponentOptions["series"] = [
    { type: "line", x: Array.from({ length: 100 }, (_, i) => i), y: Array.from({ length: 100 }, (_, i) => i % 9) },
  ];

  it("applies a viewport by value: a new object with equal numbers does nothing", async () => {
    const { dom, mountChart } = await setup();
    const chart = mountChart(dom.container(), { series: wide, viewport: { min: 40, max: 60 } });
    dom.tick();
    chart.setViewport({ min: 10, max: 30 }); // the host moved the window through the handle
    dom.tick();
    chart.set({ series: wide, viewport: { min: 40, max: 60 } }); // equal to what the props said before
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 10, max: 30 });
    chart.set({ series: wide, viewport: { min: 50, max: 70 } });
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 50, max: 70 });
  });

  it("passes group on, so charts that share an id follow one window", async () => {
    const { dom, mountChart } = await setup();
    const [one, two] = [dom.container(), dom.container()].map((box) => mountChart(box, { series: wide, group: "dash" }));
    dom.tick();
    one.setViewport({ min: 10, max: 30 });
    dom.tick();
    expect(two.getViewport()).toMatchObject({ min: 10, max: 30 });
    two.set({ series: wide }); // the group prop went away: it leaves with its window
    one.setViewport({ min: 50, max: 70 });
    dom.tick();
    expect(two.getViewport()).toMatchObject({ min: 10, max: 30 });
  });

  it("loads the input entry only for an interactive chart, and follows the option", async () => {
    const { dom, mountChart } = await setup();
    const plain = dom.container();
    mountChart(plain, { series: wide });
    dom.tick();
    await new Promise((r) => setTimeout(r, 20));
    expect(canvasOf(plain).tabIndex).not.toBe(0);
    const box = dom.container();
    const chart = mountChart(box, { series: wide, interactive: true });
    dom.tick();
    await vi.waitFor(() => expect(canvasOf(box).tabIndex).toBe(0));
    chart.set({ series: wide, interactive: false });
    expect(canvasOf(box).tabIndex).not.toBe(0);
    chart.set({ series: wide, interactive: true, slider: true });
    await vi.waitFor(() => expect(canvasOf(box).tabIndex).toBe(0));
    chart.destroy();
  });

  it("does not attach when destroyed before the input entry arrives", async () => {
    const { dom, mountChart } = await setup();
    const box = dom.container();
    const chart = mountChart(box, { series: wide, interactive: true });
    const canvas = canvasOf(box); // the chart takes it out of the box on destroy
    chart.destroy();
    await new Promise((r) => setTimeout(r, 20));
    expect(canvas.tabIndex).not.toBe(0);
  });

  it("compares defaultViewport by value too", async () => {
    const { dom, mountChart } = await setup();
    const chart = mountChart(dom.container(), { series: wide, defaultViewport: { min: 40, max: 60 } });
    dom.tick();
    const frames = dom.pendingFrames();
    chart.set({ series: wide, defaultViewport: { min: 40, max: 60 } });
    expect(dom.pendingFrames()).toBe(frames);
  });

  it("attaches onViewportChange once and calls the latest callback", async () => {
    const { dom, mountChart } = await setup();
    const first = vi.fn();
    const second = vi.fn();
    const chart = mountChart(dom.container(), { series: wide, onViewportChange: first });
    dom.tick();
    chart.set({ series: wide, onViewportChange: second }); // only the callback changed: no update
    expect(dom.pendingFrames()).toBe(0);
    chart.setViewport({ min: 20, max: 60 });
    dom.tick();
    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledWith({ min: 20, max: 60, seq: 1, final: true });
  });

  it("forwards the handle calls, and does nothing after destroy", async () => {
    const { dom, mountChart } = await setup();
    const chart = mountChart(dom.container(), { series: wide });
    dom.tick();
    const seen: number[] = [];
    const off = chart.subscribe((e) => seen.push(e.seq));
    chart.setViewport({ min: 20, max: 60 });
    dom.tick();
    expect(chart.getViewport()).toEqual({ min: 20, max: 60, seq: 1 });
    chart.clearViewport();
    dom.tick();
    expect(chart.getViewport()).toMatchObject({ min: 0, max: 99, seq: 2 });
    off();
    chart.setViewport({ min: 30, max: 70 });
    dom.tick();
    expect(seen).toEqual([1, 2]);
    chart.destroy();
    chart.setViewport({ min: 1, max: 2 });
    expect(chart.getViewport()).toMatchObject({ min: 30, max: 70 });
    expect(chart.subscribe(() => seen.push(0))()).toBeUndefined();
  });
  // the hover entry is wrapped so attach and detach calls can be counted
  async function hovered() {
    const t = await setup();
    const calls = { attach: 0, detach: 0 };
    vi.doMock("../src/hover/index.ts", async (orig) => {
      const real = await orig<typeof import("../src/hover/index.ts")>();
      return {
        attachHover: (...args: Parameters<typeof real.attachHover>) => {
          calls.attach++;
          const off = real.attachHover(...args);
          return () => (calls.detach++, off());
        },
      };
    });
    return { ...t, calls };
  }

  it("an inline tooltip object across set() calls does not re-attach and does not call chart.update", async () => {
    const { dom, mountChart, copies, calls } = await hovered();
    const chart = mountChart(dom.container(), { series: wide, tooltip: {} });
    dom.tick();
    await vi.waitFor(() => expect(calls.attach).toBe(1));
    chart.set({ series: wide, tooltip: {}, onHover: () => {} });
    chart.set({ series: wide, tooltip: { mode: "grouped" } });
    expect(dom.pendingFrames()).toBe(0);
    expect(copies).toHaveBeenCalledTimes(1);
    await new Promise((r) => setTimeout(r, 20));
    expect(calls).toEqual({ attach: 1, detach: 0 });
    chart.destroy();
    expect(calls.detach).toBe(1);
  });

  it("changing tooltip.mode re-attaches, and turning the tooltip off detaches", async () => {
    const { dom, mountChart, calls } = await hovered();
    const chart = mountChart(dom.container(), { series: wide, tooltip: {} });
    dom.tick();
    await vi.waitFor(() => expect(calls.attach).toBe(1));
    chart.set({ series: wide, tooltip: { mode: "solo" } });
    await vi.waitFor(() => expect(calls).toEqual({ attach: 2, detach: 1 }));
    chart.set({ series: wide, tooltip: false });
    expect(calls.detach).toBe(2);
    await new Promise((r) => setTimeout(r, 20));
    expect(calls.attach).toBe(2);
    chart.destroy();
  });

  it("does not load or attach the hover entry without a tooltip, or when destroyed first", async () => {
    const { dom, mountChart, calls } = await hovered();
    mountChart(dom.container(), { series: wide });
    mountChart(dom.container(), { series: wide, tooltip: {} }).destroy();
    await new Promise((r) => setTimeout(r, 20));
    expect(calls.attach).toBe(0);
  });

  it("attaches once when set() is called during the import", async () => {
    const { dom, mountChart, calls } = await hovered();
    const chart = mountChart(dom.container(), { series: wide, tooltip: {} });
    chart.set({ series: wide, tooltip: {} });
    await vi.waitFor(() => expect(calls.attach).toBe(1));
    await new Promise((r) => setTimeout(r, 20));
    expect(calls.attach).toBe(1);
    chart.destroy();
  });

  // a lazy entry whose import fails (chunk or network), until `ctl.fail` is cleared
  async function failing(entry: "hover" | "interact", exportName: string) {
    const t = await setup();
    const ctl = { fail: true, attach: 0 };
    vi.doMock(`../src/${entry}/index.ts`, async (orig) => {
      const real = await orig<Record<string, (...a: never[]) => unknown>>();
      return {
        get [exportName]() {
          if (ctl.fail) throw new Error("chunk failed");
          ctl.attach++;
          return real[exportName];
        },
      };
    });
    return { ...t, ctl, warn: vi.spyOn(console, "warn").mockImplementation(() => {}) };
  }

  it("a failed hover import warns once, does not throw, and a later set() retries", async () => {
    const { dom, mountChart, ctl, warn } = await failing("hover", "attachHover");
    const chart = mountChart(dom.container(), { series: wide, tooltip: {} });
    await vi.waitFor(() => expect(warn).toHaveBeenCalledTimes(1));
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("oviyan"), expect.anything());
    ctl.fail = false;
    chart.set({ series: wide, tooltip: {} });
    await vi.waitFor(() => expect(ctl.attach).toBe(1));
    expect(warn).toHaveBeenCalledTimes(1);
    chart.destroy();
  });

  it("a failed input import warns once, does not throw, and a later set() retries", async () => {
    const { dom, mountChart, ctl, warn } = await failing("interact", "attachInteraction");
    const chart = mountChart(dom.container(), { series: wide, interactive: true });
    await vi.waitFor(() => expect(warn).toHaveBeenCalledTimes(1));
    ctl.fail = false;
    chart.set({ series: wide, interactive: true });
    await vi.waitFor(() => expect(ctl.attach).toBe(1));
    expect(warn).toHaveBeenCalledTimes(1);
    chart.destroy();
  });

  describe("hidden series", () => {
    const two: ComponentOptions["series"] = [
      { type: "line", id: "a", y: [1, 3, 2] },
      { type: "line", id: "b", y: [2, 1, 3] },
    ];

    it("compares the sets as arrays in any order, so an inline array is no change", async () => {
      const { dom, mountChart, copies } = await setup();
      const chart = mountChart(dom.container(), { series: two, hiddenSeries: ["a"], defaultHiddenSeries: ["a", "b"] });
      dom.tick();
      chart.set({ series: two, hiddenSeries: ["a"], defaultHiddenSeries: ["b", "a"] });
      expect(dom.pendingFrames()).toBe(0);
      chart.set({ series: two, hiddenSeries: ["a", "b"], defaultHiddenSeries: ["b", "a"] }); // a real change
      expect(dom.pendingFrames()).toBe(1);
      dom.tick();
      expect(copies).toHaveBeenCalledTimes(1);
    });

    it("sees legend.toggle as a change of the legend", async () => {
      const { dom, mountChart } = await setup();
      const chart = mountChart(dom.container(), { series: two, legend: { toggle: false } });
      dom.tick();
      chart.set({ series: two, legend: { toggle: false } });
      expect(dom.pendingFrames()).toBe(0);
      chart.set({ series: two, legend: { toggle: true } });
      expect(dom.pendingFrames()).toBe(1);
    });

    it("attaches the listener once and reads the latest one", async () => {
      const { dom, mountChart } = await setup();
      const first = vi.fn();
      const second = vi.fn();
      const box = dom.container();
      const chart = mountChart(box, { series: two, onHiddenSeriesChange: first });
      dom.tick();
      chart.set({ series: two, onHiddenSeriesChange: second });
      expect(dom.pendingFrames()).toBe(0); // a new callback is no update
      const entry = descendants(box).find((e) => e.tag === "button" && e.attributes["aria-label"] === "Series 2")!;
      entry.fire("click", {});
      expect(first).not.toHaveBeenCalled();
      expect(second).toHaveBeenCalledExactlyOnceWith(["b"]);
      chart.destroy();
    });
  });

  it("keeps a pinned tooltip through a re-render with a new, equal tooltip object", async () => {
    const { dom, mountChart, calls } = await hovered();
    const box = dom.container();
    const onHover = vi.fn();
    const chart = mountChart(box, { series: wide, tooltip: {}, onHover });
    dom.tick();
    await vi.waitFor(() => expect(calls.attach).toBe(1));
    const canvas = canvasOf(box);
    canvas.rect = box.rect = { left: 100, top: 50, width: 320, height: 180 };
    vi.spyOn(performance, "now").mockReturnValue(1000);
    const tap = { type: "", pointerId: 1, pointerType: "touch", isPrimary: true, clientX: 260, clientY: 120, button: 0 };
    canvas.fire("pointerdown", { ...tap, type: "pointerdown" });
    canvas.fire("pointerup", { ...tap, type: "pointerup" });
    dom.tick();
    const tip = () => descendants(box).find((e) => e.className === "oviyan-tooltip")!;
    expect(tip().style.display).toBe("");
    chart.set({ series: wide, tooltip: {}, onHover });
    dom.tick();
    expect(tip().style.display).toBe("");
    expect(onHover).not.toHaveBeenCalledWith(null);
    expect(calls).toEqual({ attach: 1, detach: 0 });
    chart.destroy();
  });
});
