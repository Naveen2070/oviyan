import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  barXMismatch,
  checkOptions,
  encodeLabels,
  encodeOptions,
  mergeOptions,
  parseColor,
  resolveLegend,
  type ChartOptions,
  type Legend,
} from "../src/options.ts";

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
  const legendBlob = (legend?: Legend) => encodeOptions([], undefined, undefined, undefined, legend);
  it("legend record matches the Rust fixture", () => {
    expect(Array.from(legendBlob({ layout: "line" }))).toEqual(fixture("legend"));
    expect(legendBlob()).toHaveLength(0);
  });
  // 6 bytes of header, then position, layout and the size
  it("legend size by position", () => {
    const read = (legend: Legend) => {
      const blob = legendBlob(legend);
      return [blob[6], blob[7], new DataView(blob.buffer).getFloat32(8, true)];
    };
    expect(read({ height: 90 })).toEqual([0, 0, 90]);
    expect(read({ position: "left", width: 100 })).toEqual([1, 0, 100]);
    expect(read({ position: "right" })).toEqual([2, 0, 0]);
    // past the range of an f32 it would arrive as infinity, which means "default"
    expect(read({ height: 1e39 })).toEqual([0, 0, 1e6]);
    expect(read({ position: "left", width: 1e300 })).toEqual([1, 0, 1e6]);
  });
});

describe("resolveLegend", () => {
  const two = [line.series[0], line.series[0]];
  it("shows a legend for two line series, or when asked", () => {
    expect(resolveLegend(line)).toBeUndefined();
    expect(resolveLegend({ series: two })).toEqual({});
    expect(resolveLegend({ ...line, legend: true })).toEqual({});
    expect(resolveLegend({ ...line, legend: { position: "left" } })).toEqual({ position: "left" });
    expect(resolveLegend({ series: two, legend: false })).toBeUndefined();
    expect(resolveLegend(bar)).toBeUndefined();
  });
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
    expect(checkOptions({ series: [{ type: "bar", x: [0, 1, 4], y: [1, 2, 3] }], xAxis: { type: "value" } })).toBeNull();
    expect(checkOptions({ series: [{ type: "bar", x: [1, 2], y: [1, 2] }], xAxis: { categories: ["a", "b"] } })).toBeNull(); // x is ignored
    expect(checkOptions({ ...line, xAxis: { type: "value" }, width: 0, height: 10, mode: "sync" })).toBeNull();
    expect(checkOptions({ series: [line.series[0], { ...line.series[0], name: "b" }] })).toBeNull();
    expect(checkOptions({ ...line, maxPoints: 1 })).toBeNull();
    expect(checkOptions({ ...line, maxPoints: 20_000_000 })).toBeNull();
    // the axis count, the ends and the index range are the engine's rules
    expect(checkOptions({ ...line, yAxis: [{ min: NaN }, {}, {}, {}, {}], colorAxisUnits: false })).toBeNull();
    expect(checkOptions({ series: [{ ...line.series[0], yAxis: 255 }] })).toBeNull();
    expect(checkOptions({ ...line, legend: true })).toBeNull();
    expect(checkOptions({ ...line, legend: false })).toBeNull();
    expect(checkOptions({ ...line, legend: { position: "left", width: 100 } })).toBeNull();
    expect(checkOptions({ ...line, legend: { layout: "grid", height: 80 } })).toBeNull();
    expect(checkOptions({ ...bar, legend: false })).toBeNull();
  });

  it("a label width is encoded before the unit, and 0 is not written", () => {
    const view = (bytes: Uint8Array) => new DataView(bytes.buffer);
    const wide = encodeOptions([line.series[0]], undefined, [{ unit: "V", labelWidth: 48.5 }]);
    const axis = wide.length - 20; // the axis record (6 + 13 + the unit) is last
    expect(view(wide).getUint16(axis, true)).toBe(4);
    expect(view(wide).getUint8(axis + 6) & 8).toBe(8);
    expect(view(wide).getFloat32(axis + 6 + 9, true)).toBe(48.5);
    expect(new TextDecoder().decode(wide.subarray(wide.length - 1))).toBe("V");
    const none = encodeOptions([line.series[0]], undefined, [{ unit: "V", labelWidth: 0 }]);
    expect(none).toEqual(encodeOptions([line.series[0]], undefined, [{ unit: "V" }]));
    expect(wide.length - none.length).toBe(4);
  });

  it("a chart may mix bar and line series", () => {
    const mixed: ChartOptions = {
      series: [{ type: "bar", x: [0, 1, 2], y: [1, 2, 3] }, { type: "line", x: [0, 2], y: [1, 2] }],
      xAxis: { type: "value" },
    };
    expect(checkOptions(mixed)).toBeNull();
    expect(checkOptions({ ...mixed, series: mixed.series.slice().reverse() })).toBeNull();
    const cats: ChartOptions = {
      series: [{ type: "bar", y: [1, 2] }, { type: "line", y: [2, 1] }],
      xAxis: { categories: ["a", "b"] },
    };
    expect(checkOptions(cats)).toBeNull();
  });

  it("categories are allowed with line series only", () => {
    const o: ChartOptions = { series: [{ type: "line", y: [1, 2] }, { type: "line", y: [2, 1] }], xAxis: { categories: ["a", "b"] } };
    expect(checkOptions(o)).toBeNull();
    expect(checkOptions({ ...o, xAxis: { type: "category", categories: ["a", "b"] } })).toBeNull();
  });

  it("bar series with a legend, y axes and a time axis are accepted", () => {
    expect(checkOptions({ ...bar, legend: true, yAxis: [{}, { unit: "u" }], colorAxisUnits: true })).toBeNull();
    expect(checkOptions({ series: [{ ...bar.series[0], yAxis: 1 }], xAxis: bar.xAxis, yAxis: [{}, {}] })).toBeNull();
    expect(checkOptions({ series: [{ type: "bar", x: [0, 1000], y: [1, 2] }], xAxis: { type: "time" } })).toBeNull();
  });

  it("bar series with different x values are rejected by checkOptions with code 21", () => {
    const o: ChartOptions = {
      series: [{ type: "bar", x: [0, 1, 2], y: [1, 2, 3] }, { type: "bar", x: [0, 1, 3], y: [1, 2, 3] }],
      xAxis: { type: "value" },
    };
    expect(checkOptions(o)).toContain("share one x");
    expect(barXMismatch(o)).toBe(checkOptions(o)); // the chart reports this message as code 21
    expect(barXMismatch({ ...o, xAxis: bar.xAxis })).toBeNull(); // a category axis has no x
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
    ["a negative label width", { ...line, yAxis: [{ labelWidth: -1 }] }, "yAxis[0].labelWidth"],
    ["a label width above 1000", { ...line, yAxis: [{ labelWidth: 1001 }] }, "yAxis[0].labelWidth"],
    ["a label width of NaN", { ...line, yAxis: [{ labelWidth: NaN }] }, "yAxis[0].labelWidth"],
    ["a negative axis index", series({ yAxis: -1 }), "series[0].yAxis"],
    ["a fractional axis index", series({ yAxis: 1.5 }), "series[0].yAxis"],
    ["an axis index above a byte", series({ yAxis: 256 }), "series[0].yAxis"],
    ["colorAxisUnits as text", { ...line, colorAxisUnits: "yes" }, "colorAxisUnits"],
    ["legend as a number", { ...line, legend: 1 }, "legend"],
    ["a null legend", { ...line, legend: null }, "legend"],
    ["a legend on top", { ...line, legend: { position: "top" } }, "legend.position"],
    ["an unknown legend layout", { ...line, legend: { layout: "x" } }, "legend.layout"],
    ["a layout on a side legend", { ...line, legend: { position: "left", layout: "grid" } }, "legend.layout"],
    ["a height on a side legend", { ...line, legend: { position: "right", height: 50 } }, "legend.height"],
    ["a height on a line legend", { ...line, legend: { layout: "line", height: 50 } }, "legend.height"],
    ["a width on a bottom legend", { ...line, legend: { width: 50 } }, "legend.width"],
    ["a legend height of 0", { ...line, legend: { height: 0 } }, "legend.height"],
    ["a NaN legend height", { ...line, legend: { height: NaN } }, "legend.height"],
    ["a legend width as text", { ...line, legend: { position: "left", width: "5" } }, "legend.width"],
    ["null entry", { series: [null] }, "series"],
    ["unknown type", series({ type: "radar" }), "type"],
    ["missing y", series({ y: undefined }), "y"],
    ["x not an array", series({ x: 5 }), "x"],
    ["bad colour", series({ color: "red" }), "color"],
    ["BigInt y", series({ y: new BigInt64Array(2) }), "y"],
    ["bigint inside y", series({ y: [1, 2n] }), "y"],
    ["BigInt x", series({ x: new BigUint64Array(2) }), "x"],
    ["line with a category axis and no categories", { ...line, xAxis: { type: "category" } }, "xAxis.categories"],
    ["a line shorter than the categories", { ...line, xAxis: { categories: ["a", "b", "c"] } }, "series[0] has 2 values but there are 3 categories"],
    ["a line longer than the categories", { ...line, xAxis: { categories: ["a"] } }, "series[0] has 2 values but there are 1 categories"],
    ["bar series with different x values", { series: [{ type: "bar", x: [0, 1], y: [1, 2] }, { type: "bar", x: [0, 2], y: [1, 2] }], xAxis: { type: "value" } }, "share one x"],
    ["a bar without x on a time axis", { series: [{ type: "bar", y: [1, 2] }, { type: "line", x: [0, 1], y: [1, 2] }], xAxis: { type: "time" } }, "series[0].x is required with a time axis"],
    ["bar with value axis and categories", { ...bar, xAxis: { type: "value", categories: ["a", "b"] } }, "xAxis.categories applies to a category axis only"],
    ["bar with value axis and no x", { series: bar.series, xAxis: { type: "value" } }, "series[0].x is required with a value axis"],
    ["bar value x unsorted", { series: [{ type: "bar", x: [2, 1], y: [1, 2] }], xAxis: { type: "value" } }, "series[0].x must be finite"],
    ["bar value x not finite", { series: [{ type: "bar", x: [1, NaN], y: [1, 2] }], xAxis: { type: "value" } }, "series[0].x must be finite"],
    ["bar value x not numbers", { series: [{ type: "bar", x: 5, y: [1, 2] }], xAxis: { type: "value" } }, "series[0].x must be an array"],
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

describe("time axis options", () => {
  const timeLine = (xAxis: object): unknown => ({ series: [{ type: "line", x: [0, 1], y: [1, 2] }], xAxis });
  const noX = { ...line, xAxis: { type: "time" } };
  it("accepts a time axis on a line, with its callbacks", () => {
    expect(checkOptions(timeLine({ type: "time" }) as ChartOptions)).toBeNull();
    expect(
      checkOptions(timeLine({ type: "time", offset: () => 0, formatTick: () => "x" }) as ChartOptions),
    ).toBeNull();
  });
  it.each<[string, unknown, string]>([
    ["a category axis without categories", timeLine({ type: "category" }), "xAxis.categories"],
    ["an offset that is not a function", timeLine({ type: "time", offset: 5 }), "xAxis.offset"],
    ["a formatter that is not a function", timeLine({ type: "time", formatTick: "x" }), "xAxis.formatTick"],
    ["a formatter without a time axis", timeLine({ formatTick: () => "x" }), "xAxis.formatTick"],
    ["an offset on a value axis", timeLine({ type: "value", offset: () => 0 }), "xAxis.offset"],
    ["a time axis with a series that has no x", noX, "series[0].x"],
  ])("refuses %s", (_name, options, part) => {
    expect(checkOptions(options as ChartOptions)).toContain(part);
  });

  it("accepts a zone name and 'local' on a time axis", () => {
    for (const tz of ["Asia/Kolkata", "local"]) {
      expect(checkOptions(timeLine({ type: "time", tz }) as ChartOptions)).toBeNull();
    }
  });
  it.each<[string, unknown, string]>([
    ["a zone that is not a string", timeLine({ type: "time", tz: 5 }), "xAxis.tz must be a string"],
    ["an unknown zone", timeLine({ type: "time", tz: "Mars/Olympus" }), "xAxis.tz is not a known time zone: Mars/Olympus"],
    ["a zone on a value axis", timeLine({ type: "value", tz: "UTC" }), "xAxis.tz applies to a time axis only"],
    ["a zone on bars", { ...bar, xAxis: { type: "category", categories: ["a"], tz: "UTC" } }, "xAxis.tz applies to a time axis only"],
    ["a zone with an offset", timeLine({ type: "time", tz: "UTC", offset: () => 0 }), "xAxis.tz and xAxis.offset cannot both be set"],
  ])("refuses %s", (_name, options, message) => {
    expect(checkOptions(options as ChartOptions)).toBe(message);
  });

  const blob = (time?: boolean) => encodeOptions([], undefined, undefined, undefined, undefined, time);
  it("writes the time axis record last, and nothing for a linear axis", () => {
    expect(Array.from(blob(true))).toEqual([7, 0, 1, 0, 0, 0, 1]);
    expect(Array.from(blob(false))).toEqual(Array.from(encodeOptions([])));
    expect(Array.from(blob())).toEqual(fixture("empty"));
    const full = encodeOptions([{ type: "line", y: [], name: "a" }], 5, [{}], true, { position: "left" }, true);
    expect(Array.from(full.slice(-7))).toEqual([7, 0, 1, 0, 0, 0, 1]);
  });
});

describe("x axis limits and the viewport options", () => {
  const withAxis = (xAxis: object) => ({ ...line, xAxis }) as ChartOptions;
  it("accepts valid limits", () => {
    expect(checkOptions(withAxis({ minRange: 1, maxRange: 10 }))).toBeNull();
    expect(checkOptions(withAxis({ minRange: 5, maxRange: 5 }))).toBeNull();
  });
  it.each([
    ["zero", { minRange: 0 }, "xAxis.minRange must be a finite number above 0"],
    ["negative", { maxRange: -1 }, "xAxis.maxRange must be a finite number above 0"],
    ["NaN", { minRange: NaN }, "xAxis.minRange"],
    ["infinite", { maxRange: Infinity }, "xAxis.maxRange"],
    ["a string", { minRange: "1" }, "xAxis.minRange"],
    ["reversed", { minRange: 9, maxRange: 2 }, "xAxis.minRange must not be above xAxis.maxRange"],
  ])("rejects a limit that is %s", (_name, xAxis, text) => {
    expect(checkOptions(withAxis(xAxis))).toContain(text);
  });
  it("accepts the input options and rejects a bad one, naming it", () => {
  expect(checkOptions({ ...line, interactive: true, drag: "zoom", slider: false })).toBeNull();
  expect(checkOptions({ ...line, interactive: undefined, drag: "pan" })).toBeNull();
  for (const [key, value] of [["interactive", 1], ["slider", "yes"], ["drag", "box"], ["drag", true]] as const) {
    expect(checkOptions({ ...line, [key]: value } as unknown as ChartOptions)).toContain(key);
  }
});

it("accepts a group id and rejects a bad one", () => {
    expect(checkOptions({ ...line, group: "dash" })).toBeNull();
    expect(checkOptions({ ...line, group: undefined })).toBeNull();
    for (const group of ["", 5, null, "x".repeat(257)]) {
      expect(checkOptions({ ...line, group } as unknown as ChartOptions)).toContain("group must be");
    }
  });
  it("leaves viewport and defaultViewport to the viewport check", () => {
    for (const viewport of [{ min: 1, max: 2 }, { min: NaN, max: 1 }, null, "x"]) {
      expect(checkOptions({ ...line, viewport, defaultViewport: viewport } as unknown as ChartOptions)).toBeNull();
    }
  });
});

describe("tooltip options", () => {
  const bad = (extra: object) => checkOptions({ ...line, ...extra } as ChartOptions);
  it("rejects a tooltip that is not an object or false", () => {
    for (const tooltip of [true, 5, "x", null]) expect(bad({ tooltip })).toContain("tooltip");
  });
  it("rejects an unknown tooltip mode", () => expect(bad({ tooltip: { mode: "all" } })).toContain("tooltip.mode"));
  it("rejects a non-function formatX", () => {
    for (const key of ["formatX", "formatY", "render"]) expect(bad({ tooltip: { [key]: 1 } })).toContain(`tooltip.${key}`);
    expect(bad({ onHover: 1 })).toContain("onHover");
  });
  it("accepts tooltip: {}", () => {
    expect(bad({ tooltip: {} })).toBeNull();
    expect(bad({ tooltip: false })).toBeNull();
    expect(bad({ tooltip: { mode: "solo", formatX: () => "", formatY: () => "", render: () => {} }, onHover: () => {} })).toBeNull();
  });
});

describe("hidden series options", () => {
  const two = (extra: Partial<ChartOptions> = {}): ChartOptions => ({
    series: [
      { type: "line", y: [1, 2] },
      { type: "line", y: [2, 1] },
    ],
    ...extra,
  });
  const withIds = (...ids: (string | undefined)[]): ChartOptions => ({
    series: ids.map((id) => ({ type: "line" as const, id, y: [1, 2] })),
  });

  it("accepts ids, hidden sets, the callback and legend.toggle", () => {
    expect(checkOptions(withIds("a", "b"))).toBeNull();
    expect(checkOptions(withIds("a", undefined, "c"))).toBeNull();
    expect(checkOptions(two({ hiddenSeries: ["a", "#7", "unknown"], defaultHiddenSeries: [] }))).toBeNull();
    expect(checkOptions(two({ onHiddenSeriesChange: () => {} }))).toBeNull();
    expect(checkOptions(two({ legend: { toggle: false } }))).toBeNull();
  });

  it("checks an id only when it is given", () => {
    expect(checkOptions(two())).toBeNull();
  });

  it.each([
    ["empty", ""],
    ["a number", 5 as unknown as string],
    ["starting with #", "#1"],
    ["too long", "x".repeat(257)],
  ])("refuses an id that is %s", (_, id) => {
    expect(checkOptions(withIds("ok", id))).toMatch(/series\[1\]\.id/);
  });

  it("counts an id in UTF-16 code units", () => {
    expect(checkOptions(withIds("a".repeat(256)))).toBeNull();
    // 128 characters outside the BMP are 256 units; 129 are 258
    expect(checkOptions(withIds("\u{1F600}".repeat(128)))).toBeNull();
    expect(checkOptions(withIds("\u{1F600}".repeat(129)))).toMatch(/\.id/);
  });

  it("refuses duplicate explicit ids", () => {
    expect(checkOptions(withIds("a", "b", "a"))).toMatch(/series\[2\]\.id/);
  });

  it.each(["hiddenSeries", "defaultHiddenSeries"] as const)("refuses a bad %s", (key) => {
    for (const bad of ["a", [1], [null], { 0: "a" }, ["x".repeat(257)]]) {
      expect(checkOptions(two({ [key]: bad as unknown as string[] }))).toMatch(new RegExp(key));
    }
    // no cap on how many keys: keys that match nothing are ignored
    expect(checkOptions(two({ [key]: Array.from({ length: 100 }, (_, i) => `k${i}`) }))).toBeNull();
  });

  it("refuses a callback that is not a function and a toggle that is not a boolean", () => {
    expect(checkOptions(two({ onHiddenSeriesChange: 5 as unknown as () => void }))).toMatch(/onHiddenSeriesChange/);
    expect(checkOptions(two({ legend: { toggle: "yes" as unknown as boolean } }))).toMatch(/legend\.toggle/);
  });
});

describe("area series", () => {
  const area: ChartOptions = { series: [{ type: "area", y: [1, 2] }] };

  it("is accepted, with x declared as start and step like a line", () => {
    expect(checkOptions(area)).toBeNull();
    expect(checkOptions({ series: [{ type: "area", x: { start: 0, step: 1 }, y: [1, 2] }] })).toBeNull();
    expect(checkOptions({ series: [{ type: "area", x: [0, 1], y: [1, 2] }] })).toBeNull();
  });

  it("is named when the type is wrong", () => {
    const wrong = { series: [{ type: "radar", y: [1] }] } as unknown as ChartOptions;
    expect(checkOptions(wrong)).toBe("series[0].type must be 'line', 'area', 'bar', 'scatter', 'candlestick', 'heatmap' or 'pie'");
  });

  it("sets flag 8", () => {
    expect(Array.from(encodeOptions(area.series))).toEqual([2, 0, 5, 0, 0, 0, 8, 0, 0, 0, 0]);
  });
});

describe("scatter series", () => {
  const scatter: ChartOptions = { series: [{ type: "scatter", x: [2, 1], y: [1, 2] }] };

  it("is accepted, with x in any order or declared as start and step", () => {
    expect(checkOptions(scatter)).toBeNull();
    expect(checkOptions({ series: [{ type: "scatter", x: { start: 0, step: 1 }, y: [1, 2] }] })).toBeNull();
  });

  it("sets flag 16", () => {
    expect(Array.from(encodeOptions(scatter.series))).toEqual([2, 0, 5, 0, 0, 0, 16, 0, 0, 0, 0]);
  });
});

describe("candlestick", () => {
  const candle = { type: "candlestick", open: [2], high: [5], low: [1], y: [4] } as const;
  const series = (extra: object = {}) => [{ ...candle, ...extra }] as unknown as ChartOptions["series"];

  it("writes the falling colour after the axis byte, before the name", () => {
    const down = [0xff, 0x2e, 0x26, 0xc4]; // the default #c4262eff, little-endian
    const head = (length: number) => [2, 0, length, 0, 0, 0];
    expect(Array.from(encodeOptions(series({ name: "p" })))).toEqual([...head(10), 32, 0, 0, 0, 0, ...down, 112]);
    const full = series({ name: "p", color: "#010203", downColor: "#040506", style: "ohlc", yAxis: 1 });
    expect(Array.from(encodeOptions(full))).toEqual([...head(11), 1 | 4 | 32 | 64, 0xff, 3, 2, 1, 1, 0xff, 6, 5, 4, 112]);
  });

  it("needs open, high and low; style and downColor are checked when given", () => {
    expect(checkOptions({ series: series() })).toBeNull();
    expect(checkOptions({ series: series({ x: { start: 0, step: 1 }, style: "candle", downColor: "#000000" }) })).toBeNull();
    for (const key of ["open", "high", "low"]) {
      expect(checkOptions({ series: series({ [key]: undefined }) })).toContain("series[0]." + key);
    }
    expect(checkOptions({ series: series({ style: "bars" }) })).toContain(".style");
    expect(checkOptions({ series: series({ downColor: "red" }) })).toContain(".downColor");
  });
});

describe("heatmap", () => {
  const heat = (extra: object = {}) =>
    [{ type: "heatmap", columns: 2, y: [1, 2, 3, 4], ...extra }] as unknown as ChartOptions["series"];
  const check = (extra: object = {}, more: object = {}) => checkOptions({ series: heat(extra), ...more } as ChartOptions);

  it("writes flag 128 with no colour or axis", () => {
    const blob = encodeOptions(heat({ name: "p", color: "#010203", yAxis: 1 }));
    expect(Array.from(blob)).toEqual([2, 0, 6, 0, 0, 0, 128, 0, 0, 0, 0, 112]);
  });

  it("shows the colour key unless legend is false", () => {
    expect(resolveLegend({ series: heat() })).toEqual({});
    expect(resolveLegend({ series: heat(), legend: true })).toEqual({});
    expect(resolveLegend({ series: heat(), legend: false })).toBeUndefined();
  });

  it("accepts numbered and named axes and both scales", () => {
    expect(check()).toBeNull();
    expect(check({ x: { start: 5, step: 2 }, rows: { start: 0, step: 3 } })).toBeNull();
    expect(check({ rows: ["a", "b"], colorScale: { type: "diverging", min: -1, max: 1, center: 0 } })).toBeNull();
    expect(check({}, { xAxis: { categories: ["x", "y"] } })).toBeNull();
    expect(check({ x: { start: 0, step: 3_600_000 } }, { xAxis: { type: "time" } })).toBeNull();
  });

  it.each([
    [{ columns: undefined }, ".columns"],
    [{ columns: 0 }, ".columns"],
    [{ columns: 1.5 }, ".columns"],
    [{ columns: 3 }, ".columns"],
    [{ rows: ["a"] }, ".rows"],
    [{ rows: [1, 2] }, ".rows"],
    [{ rows: { start: 0, step: 0 } }, ".rows"],
    [{ rows: { start: NaN, step: 1 } }, ".rows"],
    [{ x: [0, 1] }, ".x"],
    [{ x: { start: 0, step: -1 } }, ".x"],
    [{ colorScale: { type: "log" } }, ".colorScale"],
    [{ colorScale: { min: NaN } }, ".colorScale"],
    [{ colorScale: { min: 2, max: 1 } }, ".colorScale"],
    [{ colorScale: { center: Infinity } }, ".colorScale"],
  ])("rejects %j", (extra, at) => expect(check(extra)).toContain("series[0]" + at));

  it("stands alone, with one name per column and not both kinds of x", () => {
    expect(checkOptions({ series: [...heat(), { type: "line", y: [1] }] })).toContain("heatmap");
    expect(check({}, { xAxis: { categories: ["x"] } })).toContain("categories");
    expect(check({ x: { start: 0, step: 1 } }, { xAxis: { categories: ["x", "y"] } })).toContain("categories");
    const many = Array.from({ length: 513 }, String);
    expect(check({ columns: 513, y: new Array(513).fill(1) }, { xAxis: { categories: many } })).toContain("512");
    expect(check({ columns: 1, y: new Array(513).fill(1), rows: many })).toContain("512");
  });
});

describe("pie", () => {
  const pie = (extra: object = {}) =>
    [{ type: "pie", names: ["a", "b"], y: [3, 1], ...extra }] as unknown as ChartOptions["series"];
  const check = (extra: object = {}, more: object = {}) => checkOptions({ series: pie(extra), ...more } as ChartOptions);

  it("writes flag 130 with no colour or axis", () => {
    const blob = encodeOptions(pie({ name: "p", color: "#010203", yAxis: 1 }));
    expect(Array.from(blob)).toEqual([2, 0, 6, 0, 0, 0, 130, 0, 0, 0, 0, 112]);
  });

  it("has a legend also for one slice, unless legend is false", () => {
    expect(resolveLegend({ series: pie({ names: ["a"], y: [1] }) })).toEqual({});
    expect(resolveLegend({ series: pie(), legend: { position: "left" } })).toEqual({ position: "left" });
    expect(resolveLegend({ series: pie(), legend: false })).toBeUndefined();
  });

  it("accepts names, a hole, and ignores what only axes use", () => {
    expect(check()).toBeNull();
    expect(check({ innerRadius: 0.9, color: "red", yAxis: 9, open: "x" }, { yAxis: [], colorAxisUnits: "yes" })).toBeNull();
    expect(checkOptions({ series: pie({ names: [], y: [] }) })).toBeNull();
  });

  it.each([
    [{ names: undefined }, ".names"],
    [{ names: ["a"] }, ".names"],
    [{ names: ["a", "a"] }, ".names"],
    [{ names: ["a", 2] }, ".names"],
    [{ names: ["a", "é".repeat(129)] }, ".names"],
    [{ innerRadius: -0.1 }, ".innerRadius"],
    [{ innerRadius: 0.91 }, ".innerRadius"],
    [{ innerRadius: NaN }, ".innerRadius"],
    [{ x: [0, 1] }, ".x"],
    [{ y: "12" }, ".y"],
  ])("rejects %j", (extra, at) => expect(check(extra)).toContain("series[0]" + at));

  it("rejects more than 512 names, a second series and x axis settings", () => {
    const names = Array.from({ length: 513 }, String);
    expect(check({ names, y: names.map(() => 1) })).toContain(".names");
    expect(checkOptions({ series: [...pie(), { type: "line", y: [1] }] })).toContain("pie");
    expect(check({}, { xAxis: { categories: ["a", "b"] } })).toContain("xAxis");
    expect(check({}, { xAxis: { type: "value" } })).toContain("xAxis");
  });
});
