import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { checkOptions, encodeLabels, encodeOptions, mergeOptions, parseColor, type ChartOptions } from "../src/options.ts";

const fixture = (name: string) =>
  Array.from(readFileSync(new URL(`../../../crates/oviyan-ffi/tests/fixtures/options/${name}.bin`, import.meta.url)));

const line: ChartOptions = { series: [{ type: "line", y: [1, 2] }] };
const bar: ChartOptions = { series: [{ type: "bar", y: [1, 2] }], xAxis: { categories: ["a", "b"] } };

describe("parseColor", () => {
  it("reads #RRGGBB and #RRGGBBAA as unsigned 0xRRGGBBAA", () => {
    expect(parseColor("#2C5282")).toBe(0x2c5282ff);
    expect(parseColor("#ffffff80")).toBe(0xffffff80);
  });
  it.each(["red", "#fff", "#2C5282F", "2C5282", "#2C528G", ""])("rejects %j", (s) => expect(parseColor(s)).toBeNull());
});

describe("options blob matches the Rust fixtures", () => {
  it("empty", () => expect(Array.from(encodeOptions([]))).toEqual(fixture("empty")));
  it("series records, in order", () => {
    const blob = encodeOptions([
      { type: "line", y: [], color: "#2C5282", name: "a" },
      { type: "line", y: [], name: "ஓ" },
    ]);
    expect(Array.from(blob)).toEqual(fixture("series_two"));
  });
  it("the point limit", () => expect(Array.from(encodeOptions([], 20_000_000))).toEqual(fixture("max_points")));
  it("axis records, with alternating default sides", () => {
    const blob = encodeOptions(
      [{ type: "line", y: [], color: "#2C5282", name: "a", yAxis: 1 }],
      undefined,
      [{ unit: "V" }, { unit: "°C", min: -1.5, max: 10 }],
      true,
    );
    expect(Array.from(blob)).toEqual(fixture("y_axes"));
  });
  // 11 bytes of series record, then the axis record's header, then its flags
  it("lets an axis choose its side", () =>
    expect(encodeOptions([{ type: "line", y: [] }], undefined, [{ side: "right" }])[17]).toBe(4));
  it("writes nothing new for axis 0 and uncoloured units", () =>
    expect(encodeOptions([{ type: "line", y: [], yAxis: 0 }], undefined, undefined, false)).toHaveLength(11));
  // byte 6 is the first record's flags
  it("marks a bar series", () => expect(encodeOptions([{ type: "bar", y: [] }])[6]).toBe(2));
});

describe("encodeLabels", () => {
  it("counts UTF-8 bytes, not characters", () => {
    const { joined, offsets } = encodeLabels(["a", "é", "ஒ"]);
    expect(joined).toBe("aéஒ");
    expect(Array.from(offsets)).toEqual([0, 1, 3, 6]);
  });
  // half of a surrogate pair is not text; each label must stay on its own side of the boundary
  it("replaces lone surrogates label by label", () => {
    const [high, low, bad] = [0xd83d, 0xde00, 0xfffd].map((c) => String.fromCharCode(c));
    const { joined, offsets } = encodeLabels([high, low, "😀"]);
    expect(joined).toBe(`${bad}${bad}😀`);
    expect(Array.from(offsets)).toEqual([0, 3, 6, 10]);
  });
  it("no labels", () => expect(Array.from(encodeLabels([]).offsets)).toEqual([0]));
});

describe("checkOptions", () => {
  it("accepts a line and a bar chart", () => {
    expect(checkOptions(line)).toBeNull();
    expect(checkOptions(bar)).toBeNull();
    expect(checkOptions({ ...bar, xAxis: { type: "category", categories: ["a", "b"] } })).toBeNull();
    expect(checkOptions({ ...line, xAxis: { type: "value" }, width: 0, height: 10, mode: "sync" })).toBeNull();
    expect(checkOptions({ series: [line.series[0], { ...line.series[0], name: "b" }] })).toBeNull();
    expect(checkOptions({ ...line, maxPoints: 1 })).toBeNull();
    expect(checkOptions({ ...line, maxPoints: 20_000_000 })).toBeNull();
    // the axis count, the ends and the index range are the engine's rules
    expect(checkOptions({ ...line, yAxis: [{ min: NaN }, {}, {}, {}, {}], colorAxisUnits: false })).toBeNull();
    expect(checkOptions({ series: [{ ...line.series[0], yAxis: 255 }] })).toBeNull();
  });

  const series = (extra: object) => ({ series: [{ ...line.series[0], ...extra }] });
  it.each<[string, unknown, string]>([
    ["no options", undefined, "options"],
    ["no series", {}, "series"],
    ["empty series", { series: [] }, "series"],
    ["a second series without y", { series: [line.series[0], { type: "line" }] }, "series[1].y"],
    ["a name that is not a string", series({ name: 5 }), "series[0].name"],
    ["maxPoints 0", { ...line, maxPoints: 0 }, "maxPoints"],
    ["a fractional maxPoints", { ...line, maxPoints: 1.5 }, "maxPoints"],
    ["maxPoints above the cap", { ...line, maxPoints: 20_000_001 }, "maxPoints"],
    ["maxPoints as text", { ...line, maxPoints: "5" }, "maxPoints"],
    ["an empty yAxis", { ...line, yAxis: [] }, "yAxis"],
    ["yAxis not an array", { ...line, yAxis: {} }, "yAxis"],
    ["a null axis", { ...line, yAxis: [null] }, "yAxis[0]"],
    ["an unknown side", { ...line, yAxis: [{ side: "top" }] }, "yAxis[0].side"],
    ["min as text", { ...line, yAxis: [{ min: "1" }] }, "yAxis[0].min"],
    ["max as text", { ...line, yAxis: [{}, { max: "1" }] }, "yAxis[1].max"],
    ["a unit that is not a string", { ...line, yAxis: [{ unit: 2 }] }, "yAxis[0].unit"],
    ["a negative axis index", series({ yAxis: -1 }), "series[0].yAxis"],
    ["a fractional axis index", series({ yAxis: 1.5 }), "series[0].yAxis"],
    ["an axis index above a byte", series({ yAxis: 256 }), "series[0].yAxis"],
    ["colorAxisUnits as text", { ...line, colorAxisUnits: "yes" }, "colorAxisUnits"],
    ["a bar with yAxis", { ...bar, yAxis: [{}] }, "yAxis"],
    ["a bar with colorAxisUnits", { ...bar, colorAxisUnits: true }, "colorAxisUnits"],
    ["a bar series on an axis", { ...bar, series: [{ ...bar.series[0], yAxis: 0 }] }, "series[0].yAxis"],
    ["null entry", { series: [null] }, "series"],
    ["unknown type", series({ type: "pie" }), "type"],
    ["missing y", series({ y: undefined }), "y"],
    ["x not an array", series({ x: 5 }), "x"],
    ["bad colour", series({ color: "red" }), "color"],
    ["BigInt y", series({ y: new BigInt64Array(2) }), "y"],
    ["bigint inside y", series({ y: [1, 2n] }), "y"],
    ["BigInt x", series({ x: new BigUint64Array(2) }), "x"],
    ["line with category axis", { ...line, xAxis: { type: "category" } }, "xAxis.type"],
    ["line with categories", { ...line, xAxis: { categories: ["a"] } }, "xAxis.categories"],
    ["bar with value axis", { ...bar, xAxis: { type: "value", categories: ["a", "b"] } }, "xAxis.type"],
    ["bar without categories", { series: bar.series }, "xAxis.categories"],
    ["categories not strings", { ...bar, xAxis: { categories: [1, 2] } }, "xAxis.categories"],
    ["negative width", { ...line, width: -1 }, "width"],
    ["infinite height", { ...line, height: Infinity }, "height"],
    ["unknown mode", { ...line, mode: "later" }, "mode"],
  ])("rejects %s", (_name, options, word) => {
    expect(checkOptions(options as ChartOptions)).toContain(word);
  });
});

describe("mergeOptions", () => {
  it("is shallow and never changes the mode", () => {
    const prev: ChartOptions = { ...bar, width: 10, mode: "sync" };
    const next = mergeOptions(prev, { xAxis: { type: "category" }, mode: "async" } as never);
    expect(next).toMatchObject({ width: 10, mode: "sync", series: bar.series });
    expect(next.xAxis).toEqual({ type: "category" });
    expect(prev.xAxis).toEqual(bar.xAxis);
  });
});
