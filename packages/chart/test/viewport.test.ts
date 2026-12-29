import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { barSlot, clamp, parseRequest, shapeOf, type Limits, type Request, type Shape } from "../src/viewport.ts";

const value: Limits = { time: false };
const time: Limits = { time: true };
const shape = (e0: number, e1: number, maxN = 10): Shape => ({ extent: [e0, e1], maxN });
const width = (r: Request) => r.max - r.min;

describe("no request", () => {
  it("is the whole extent, and maxRange does not limit it", () => {
    expect(clamp(null, "set", { ...value, maxRange: 2 }, shape(3, 9))).toEqual({ min: 3, max: 9 });
  });
  it("is 0 to 1 without a finite x", () => {
    expect(clamp(null, "set", value, { extent: null, maxN: 0 })).toEqual({ min: 0, max: 1 });
  });
  it("widens an extent with equal ends like the core", () => {
    const d = Math.max(5 * 1e-6, 0.5);
    expect(clamp(null, "set", value, shape(5, 5, 1))).toEqual({ min: 5 - d, max: 5 + d });
    const big = 1e9;
    expect(clamp(null, "set", value, shape(big, big, 1)).max).toBeGreaterThan(big + 999);
  });
});

describe("a request without a usable extent", () => {
  const none: Shape = { extent: null, maxN: 0 };
  it("is limited to maxRange around its centre", () => {
    expect(clamp({ min: 0, max: 10 }, "set", { ...value, maxRange: 4 }, none)).toEqual({ min: 3, max: 7 });
  });
  it("is raised to the minimum, and the minimum wins over the maximum", () => {
    expect(clamp({ min: 5, max: 5 }, "set", { ...value, minRange: 2, maxRange: 1 }, none)).toEqual({ min: 4, max: 6 });
  });
  it("is at least one second on a time axis, and a zero span is one unit", () => {
    expect(width(clamp({ min: 5000, max: 5000 }, "set", time, none))).toBe(1000);
    expect(width(clamp({ min: 5, max: 5 }, "set", value, none))).toBe(1);
  });
  it("does the same for an extent with equal ends", () => {
    expect(clamp({ min: 5, max: 6 }, "set", value, shape(2, 2, 1))).toEqual({ min: 5, max: 6 });
  });
});

describe("parseRequest", () => {
  it("swaps reversed input", () => {
    expect(parseRequest({ min: 9, max: 3 })).toEqual({ min: 3, max: 9 });
  });
  it.each([
    ["NaN", { min: NaN, max: 1 }, "viewport.min"],
    ["Infinity", { min: 0, max: Infinity }, "viewport.max"],
    ["beyond 1e17", { min: 0, max: 1e18 }, "viewport.max"],
    ["a string", { min: "0", max: 1 }, "viewport.min"],
    ["null", null, "viewport must be an object"],
    ["a number", 5, "viewport must be an object"],
  ])("rejects %s with a message that names the cause", (_name, v, text) => {
    const out = parseRequest(v);
    expect(typeof out).toBe("string");
    expect(out as string).toContain(text);
  });
  it("names the option it checks", () => {
    expect(parseRequest(null, "defaultViewport")).toContain("defaultViewport");
  });
});

describe("the floor and the width", () => {
  it("keeps about five points: x = 0..9, request [4, 5]", () => {
    const out = clamp({ min: 4, max: 5 }, "set", value, shape(0, 9, 10));
    expect(width(out)).toBe(5);
    expect(out.min).toBeGreaterThanOrEqual(0);
    expect(out.max).toBeLessThanOrEqual(9);
  });
  it("has no floor with fewer than two points", () => {
    expect(width(clamp({ min: 0.5, max: 0.6 }, "set", value, shape(0, 9, 1)))).toBeCloseTo(0.1);
  });
  it("never turns a zoom in into a zoom out", () => {
    // the floor is 5, but the chart is already 3 wide: a narrower request gets at most 3
    const out = clamp({ min: 4, max: 5 }, "set", value, shape(0, 9, 10), { min: 4, max: 7 });
    expect(width(out)).toBeLessThanOrEqual(3);
  });
  it("widens a request narrower than the floor when there is no current window", () => {
    expect(width(clamp({ min: 4, max: 4 }, "set", value, shape(0, 9, 10)))).toBe(5);
  });
  it("lets the minimum win over maxRange", () => {
    const out = clamp({ min: 0, max: 9 }, "set", { ...value, minRange: 4, maxRange: 2 }, shape(0, 100, 101));
    expect(width(out)).toBe(5); // floor 5 beats minRange 4 beats maxRange 2
  });
  it("uses one second on a time axis", () => {
    const out = clamp({ min: 5_000, max: 5_100 }, "set", time, shape(0, 1e6, 3));
    expect(width(out)).toBeGreaterThanOrEqual(1000);
  });
  it("shows the whole extent when the data is narrower than the minimum", () => {
    expect(clamp({ min: 0.1, max: 0.2 }, "set", { ...value, minRange: 5 }, shape(0, 2, 10))).toEqual({ min: 0, max: 2 });
  });
  it("still zooms an extent narrower than one unit on a value axis", () => {
    const out = clamp({ min: 0.2, max: 0.3 }, "set", value, shape(0, 0.5, 100));
    expect(width(out)).toBeLessThan(0.5);
  });
});

describe("position", () => {
  it("shifts at an edge and never shrinks", () => {
    expect(clamp({ min: -5, max: 1 }, "set", value, shape(0, 100, 101))).toEqual({ min: 0, max: 6 });
    expect(clamp({ min: 98, max: 110 }, "set", value, shape(0, 100, 101))).toEqual({ min: 88, max: 100 });
  });
  it("returns the whole extent for a request at least as wide as it", () => {
    expect(clamp({ min: -10, max: 200 }, "set", value, shape(0, 100, 101))).toEqual({ min: 0, max: 100 });
  });
  it("limits to maxRange then positions", () => {
    expect(clamp({ min: 0, max: 100 }, "set", { ...value, maxRange: 20 }, shape(0, 100, 101))).toEqual({ min: 40, max: 60 });
  });
});

describe("pan", () => {
  it("keeps the current width and moves the centre", () => {
    const out = clamp({ min: 30, max: 40 }, "pan", value, shape(0, 100, 101), { min: 20, max: 30 });
    expect(width(out)).toBe(10);
    expect(out).toEqual({ min: 30, max: 40 });
  });
  it("keeps the width at an edge", () => {
    expect(clamp({ min: 95, max: 105 }, "pan", value, shape(0, 100, 101), { min: 80, max: 90 })).toEqual({ min: 90, max: 100 });
  });
  it("is a set without a current window", () => {
    expect(clamp({ min: 10, max: 30 }, "pan", value, shape(0, 100, 101))).toEqual(
      clamp({ min: 10, max: 30 }, "set", value, shape(0, 100, 101)),
    );
  });
  it("returns the whole extent when the width exceeds a shrunken extent", () => {
    expect(clamp({ min: 0, max: 10 }, "pan", value, shape(0, 5, 6), { min: 0, max: 10 })).toEqual({ min: 0, max: 5 });
  });
});

describe("shapeOf", () => {
  const bar = (x: number[] | undefined, y: number[]) => ({ type: "bar" as const, x, y });
  it("reads an omitted x as 0 to n-1 and takes the union of series", () => {
    expect(shapeOf([{ y: [1, 2, 3] }, { x: [10, 20], y: [1, 2] }], false)).toEqual({ extent: [0, 20], maxN: 3 });
  });
  it("skips non-finite x", () => {
    expect(shapeOf([{ x: [NaN, 4, Infinity, 9], y: [1, 2, 3, 4] }], false).extent).toEqual([4, 9]);
  });
  it("is the index extent, a half slot out, for a category chart, whatever x says", () => {
    expect(shapeOf([{ x: [100, 200], y: [1, 2, 3, 4] }], true)).toEqual({ extent: [-0.5, 3.5], maxN: 4 });
    expect(shapeOf([bar(undefined, [1, 2, 3, 4])], true)).toEqual({ extent: [-0.5, 3.5], maxN: 4 });
  });
  it("is the x extent for a bar chart on a value axis, a half slot out", () => {
    expect(shapeOf([bar([100, 200, 500], [1, 2, 3])], false)).toEqual({ extent: [50, 550], maxN: 3 });
  });
  it("pads a value axis by half its closest gap", () => {
    expect(shapeOf([bar([0, 1, 4, 5, 9], [1, 2, 3, 4, 5])], false).extent).toEqual([-0.5, 9.5]);
    expect(shapeOf([bar([10, 10.5, 12], [1, 2, 3])], false).extent).toEqual([9.75, 12.25]);
  });
  it("gives one bar a slot of 1, and ignores repeated and non-finite x when finding the slot", () => {
    expect(shapeOf([bar([3], [1])], false).extent).toEqual([2.5, 3.5]);
    expect(shapeOf([bar([0, 0, NaN, 2], [1, 2, 3, 4])], false).extent).toEqual([-1, 3]);
  });
  it("extent pads only the bar extent", () => {
    const line = { type: "line" as const, x: [-10, 10], y: [1, 2] };
    expect(shapeOf([bar([0, 1, 2, 3, 4], [1, 2, 3, 4, 5]), line], false).extent).toEqual([-10, 10]);
    expect(shapeOf([bar([0, 1, 2, 3, 4], [1, 2, 3, 4, 5])], false).extent).toEqual([-0.5, 4.5]);
    const narrow = { type: "line" as const, x: [1, 3], y: [1, 2] };
    expect(shapeOf([bar([0, 2, 4], [1, 2, 3]), narrow], false).extent).toEqual([-1, 5]);
  });
  it("slot comes from the shared bar x, not series[0]", () => {
    const line = { type: "line" as const, x: [0, 0.25, 100], y: [1, 2, 3] };
    expect(barSlot([line, bar([0, 10, 20], [1, 2, 3])], false)).toBe(10);
    expect(shapeOf([line, bar([0, 10, 20], [1, 2, 3])], false).extent).toEqual([-5, 100]);
    expect(barSlot([line], false)).toBe(1); // no bars: no slot of its own
    expect(barSlot([bar([0, 10, 20], [1, 2, 3])], true)).toBe(1);
  });
  it("has no extent without points", () => {
    expect(shapeOf([], false)).toEqual({ extent: null, maxN: 0 });
    expect(shapeOf([{ y: [] }], false).extent).toBeNull();
  });
  it("shapeOf matches the shared vectors", () => {
    const vectors = JSON.parse(readFileSync(new URL("./fixtures/mixed-extent.json", import.meta.url), "utf8")) as {
      name: string;
      xAxis: string;
      series: { type: "line" | "bar"; x?: number[]; y: number[] }[];
      slot: number;
      extent: [number, number];
    }[];
    expect(vectors.length).toBeGreaterThanOrEqual(5);
    for (const v of vectors) {
      const byIndex = v.xAxis === "category";
      expect(barSlot(v.series, byIndex), `${v.name}: slot`).toBe(v.slot);
      expect(shapeOf(v.series, byIndex).extent, `${v.name}: extent`).toEqual(v.extent);
    }
  });
});

/** mulberry32: a seeded generator, so a failure repeats. */
function random(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

describe("properties", () => {
  const rnd = random(20261203);
  const pick = (lo: number, hi: number) => lo + (hi - lo) * rnd();
  const EPS = 1e-9;

  it("holds for 5,000 random inputs", () => {
    for (let k = 0; k < 5000; k++) {
      const usable = rnd() > 0.1;
      const e0 = pick(-1e6, 1e6);
      const e1 = usable ? e0 + Math.abs(pick(0, 1e6)) * (rnd() > 0.2 ? 1 : 1e-6) + 1e-9 : e0;
      const s: Shape = rnd() > 0.05 ? { extent: [e0, e1], maxN: Math.floor(pick(0, 2000)) } : { extent: null, maxN: 0 };
      const limits: Limits = {
        time: rnd() > 0.7,
        minRange: rnd() > 0.7 ? pick(1e-6, 1e5) : undefined,
        maxRange: rnd() > 0.7 ? pick(1e-6, 1e6) : undefined,
      };
      const a = pick(-2e6, 2e6);
      const request: Request | null = rnd() > 0.1 ? { min: a, max: a + (rnd() > 0.2 ? Math.abs(pick(0, 1e6)) : 0) } : null;
      const current: Request | undefined = rnd() > 0.5 ? { min: e0, max: e0 + Math.abs(pick(0, 1e6)) } : undefined;
      const op = rnd() > 0.5 ? "pan" : "set";
      const out = clamp(request, op, limits, s, current);

      expect(Number.isFinite(out.min) && Number.isFinite(out.max), "finite").toBe(true);
      expect(out.min <= out.max, "ordered").toBe(true);
      if (!request) {
        const whole = s.extent && s.extent[1] > s.extent[0] ? { min: s.extent[0], max: s.extent[1] } : undefined;
        if (whole) expect(out).toEqual(whole);
        continue;
      }
      if (!s.extent || s.extent[1] <= s.extent[0]) continue;
      const [x0, x1] = s.extent;
      expect(out.min, "inside").toBeGreaterThanOrEqual(x0 - EPS);
      expect(out.max, "inside").toBeLessThanOrEqual(x1 + EPS);
      if (op === "pan" && current) {
        const w = current.max - current.min;
        expect(width(out) <= w + EPS || width(out) >= x1 - x0 - EPS, "pan keeps its width").toBe(true);
        if (w < x1 - x0) expect(width(out)).toBeCloseTo(w, 6);
      } else if (current && request.max - request.min < current.max - current.min) {
        // a zoom in never widens, except to show a whole extent narrower than the minimum
        const whole = out.min === x0 && out.max === x1;
        expect(whole || width(out) <= current.max - current.min + EPS, "a zoom in never widens").toBe(true);
      }
    }
  });

  it("starts the next opposite move from the used window, past each edge", () => {
    const s = shape(0, 100, 101);
    let cur = clamp({ min: 40, max: 60 }, "set", value, s);
    // pan far past the right edge, then back by one width: it moves from the edge, not from the request
    cur = clamp({ min: cur.min + 500, max: cur.max + 500 }, "pan", value, s, cur);
    expect(cur).toEqual({ min: 80, max: 100 });
    cur = clamp({ min: cur.min - 20, max: cur.max - 20 }, "pan", value, s, cur);
    expect(cur).toEqual({ min: 60, max: 80 });
    // zoom out past the extent, then in: starts from the whole extent
    cur = clamp({ min: -500, max: 500 }, "set", value, s, cur);
    expect(cur).toEqual({ min: 0, max: 100 });
    cur = clamp({ min: 25, max: 75 }, "set", value, s, cur);
    expect(width(cur)).toBe(50);
  });
});

describe("candlestick extent", () => {
  const of = (x: number[] | undefined, byIndex = false) =>
    shapeOf([{ type: "candlestick", x, y: (x ?? [0, 0, 0]).map(() => 0) }], byIndex).extent;

  it("pads each end by half the median step", () => {
    expect(of([0, 0.1, 1.1, 2.1, 3.1])).toEqual([-0.5, 3.6]);
    expect(of([10, 30, 50])).toEqual([0, 60]);
    expect(of([7])).toEqual([6.5, 7.5]);
    expect(of(undefined, true)).toEqual([-0.5, 2.5]);
  });

  it("reads a declared regular x", () => {
    expect(shapeOf([{ type: "candlestick", x: { start: 0, step: 10 }, y: [1, 2, 3] }], false).extent).toEqual([-5, 25]);
  });
});
