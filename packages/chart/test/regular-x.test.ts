import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { Bridge, initFromBytes } from "../src/bridge.ts";
import { checkOptions, encodeOptions, type ChartOptions } from "../src/options.ts";
import { shapeOf } from "../src/viewport.ts";
import { WasmChart } from "../src/wasm/oviyan_ffi.js";

initFromBytes(readFileSync(new URL("../src/wasm/oviyan_ffi_bg.wasm", import.meta.url)));

const line = (x: unknown, y = [1, 2, 3]) => ({ series: [{ type: "line", x, y }] }) as ChartOptions;

describe("declared x spacing", () => {
  it("is accepted on a line, on value and time axes", () => {
    expect(checkOptions(line({ start: 10, step: 2 }))).toBeNull();
    expect(checkOptions({ ...line({ start: 0, step: 1000 }), xAxis: { type: "time" } })).toBeNull();
  });

  it("refuses a bad start or step", () => {
    for (const x of [{ start: 0, step: 0 }, { start: 0, step: -1 }, { start: NaN, step: 1 }, { start: 0, step: Infinity }, { start: 0 }, {}, null]) {
      expect(checkOptions(line(x)), JSON.stringify(x)).toMatch(/series\[0\]\.x/);
    }
  });

  it("is refused on a bar, whose x places it", () => {
    const o = { series: [{ type: "bar", x: { start: 0, step: 1 }, y: [1] }], xAxis: { type: "value" } } as unknown as ChartOptions;
    expect(checkOptions(o)).toMatch(/series\[0\]\.x/);
  });

  it("is read as declared spacing even with a stray length property", () => {
    const x = { start: 10, step: 2, length: 1e9 };
    expect(shapeOf([{ x, y: [1, 2, 3] }], false).extent).toEqual([10, 14]);
  });

  it("gives the extent from the two ends", () => {
    expect(shapeOf([{ x: { start: 10, step: 2 }, y: [1, 2, 3] }], false)).toEqual({ extent: [10, 14], maxN: 3 });
    expect(shapeOf([{ x: { start: 10, step: 2 }, y: [] }], false)).toEqual({ extent: null, maxN: 0 });
  });

  it("goes to the engine as two numbers, and builds", () => {
    const stored = vi.spyOn(WasmChart.prototype, "add_series");
    const regular = vi.spyOn(WasmChart.prototype, "add_series_regular");
    const b = new Bridge(() => 6);
    const blob = encodeOptions([{ type: "line", y: [1, 2, 3] }], undefined, [], false, {});
    for (const n of [3, 1, 0]) {
      expect(b.setData({ series: [{ x: { start: 10, step: 2 }, y: new Float32Array(n).fill(1) }], blob })).toBe(0);
      expect(b.build(400, 300, 1).code, `n=${n}`).toBe(0);
    }
    expect(regular.mock.calls.map((c) => c.slice(0, 2))).toEqual([[10, 2], [10, 2], [10, 2]]);
    expect(stored).not.toHaveBeenCalled();
    b.free();
    vi.restoreAllMocks();
  });
});

describe("extent of an x array", () => {
  it("is the least and greatest finite value, sorted or not", () => {
    const cases: [number[], [number, number] | null][] = [
      [[1, 2, 2, 5], [1, 5]],
      [[5, 1, 9, 3], [1, 9]],
      [[1, NaN, 3], [1, 3]],
      [[NaN, 2, 3], [2, 3]],
      [[1, 2, NaN], [1, 2]],
      [[-Infinity, 2, 3], [2, 3]],
      [[1, 2, Infinity], [1, 2]],
      [[NaN], null],
      [[7], [7, 7]],
      [[], null],
    ];
    for (const [x, extent] of cases) {
      expect(shapeOf([{ x, y: x }], false).extent, String(x)).toEqual(extent);
    }
  });
});
