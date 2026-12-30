import { afterEach, describe, expect, it, vi } from "vitest";
import { draw } from "../src/player.ts";
import type { Op } from "../src/reader.ts";
import { fakeContext, type Call } from "./doubles.ts";

const header = {
  version: 0, nOps: 0, nFloats: 0, nInts: 0, textBytes: 0,
  flags: 0, epoch: 0, width: 320, height: 180, dpr: 1,
};
function run(ops: Op[], dpr = 1): Call[] {
  const { ctx, calls } = fakeContext();
  draw(ctx, { header, ops }, dpr, "Inter");
  return calls;
}
const names = (calls: Call[]) => calls.map((c) => c[0]);
const written = (calls: Call[], prop: string) => calls.filter((c) => c[0] === `set ${prop}`).map((c) => c[1]);
const count = (calls: Call[], name: string) => names(calls).filter((n) => n === name).length;
const poly = (points: number[], flags = 0, width = 1.5): Op => ({
  k: "polyline", width, rgba: 0x2c5282ff, dash: 0, flags, points: new Float32Array(points),
});

describe("player", () => {
  it("sets the ratio transform and clears the whole canvas", () => {
    const calls = run([], 2);
    expect(calls).toContainEqual(["clearRect", 0, 0, 320, 180]);
    expect(calls.filter((c) => c[0] === "setTransform").at(-1)).toEqual(["setTransform", 2, 0, 0, 2, 0, 0]);
  });

  it("draws no path for a polyline with fewer than two points", () => {
    const n = names(run([poly([]), poly([1, 2])]));
    expect(n).not.toContain("beginPath");
    expect(n).not.toContain("stroke");
  });

  it("strokes nothing at zero width", () => {
    const line: Op = { k: "line", x0: 0, y0: 0, x1: 1, y1: 1, width: 0, rgba: 255, dash: 0 };
    expect(names(run([line, poly([0, 0, 1, 1], 0, 0)]))).not.toContain("stroke");
  });

  it("uses round joins, and round caps only when flagged", () => {
    expect(written(run([poly([0, 0, 1, 1])]), "lineJoin")).toContain("round");
    expect(written(run([poly([0, 0, 1, 1])]), "lineCap")).toEqual(["butt"]);
    expect(written(run([poly([0, 0, 1, 1], 1)]), "lineCap")).toEqual(["round"]);
  });

  it("writes colours as #rrggbbaa", () => {
    expect(written(run([poly([0, 0, 1, 1])]), "strokeStyle")).toEqual(["#2c5282ff"]);
    const fill: Op = { k: "fillRect", x: 0, y: 0, w: 1, h: 1, radius: 0, rgba: 0xff };
    expect(written(run([fill]), "fillStyle")).toEqual(["#000000ff"]);
  });

  it("maps text flags, falling back for out-of-range values", () => {
    const text = (flags: number): Op => ({ k: "text", x: 5, y: 6, size: 12, rgba: 255, font: 0, flags, text: "hi" });
    const calls = run([text(3 | (2 << 2) | (3 << 4))]);
    expect(written(calls, "textAlign")).toEqual(["left"]);
    expect(written(calls, "textBaseline")).toEqual(["alphabetic"]);
    expect(written(calls, "direction")).toEqual(["inherit"]);
    expect(written(calls, "font")).toEqual(["12px Inter"]);
    expect(calls).toContainEqual(["fillText", "hi", 5, 6]);
    const other = run([text(2 | (3 << 2) | (2 << 4))]);
    expect(written(other, "textAlign")).toEqual(["right"]);
    expect(written(other, "textBaseline")).toEqual(["bottom"]);
    expect(written(other, "direction")).toEqual(["rtl"]);
  });

  it("leaves no saved state after an unclosed clip or a stray restore", () => {
    const clip: Op = { k: "clip", x: 0, y: 0, w: 1, h: 1 };
    for (const ops of [[clip, clip], [{ k: "restore" } as Op, clip, { k: "restore" } as Op, { k: "restore" } as Op]]) {
      const calls = run(ops);
      expect(count(calls, "restore")).toBe(count(calls, "save"));
    }
  });

  it("rounds corners only for a positive radius", () => {
    const rect = (radius: number): Op => ({ k: "fillRect", x: 1, y: 2, w: 3, h: 4, radius, rgba: 255 });
    expect(run([rect(4)])).toContainEqual(["roundRect", 1, 2, 3, 4, 4]);
    expect(run([rect(0)])).toContainEqual(["fillRect", 1, 2, 3, 4]);
  });

  it("fills a polygon as one closed path, and nothing under three points", () => {
    const polygon = (points: number[]): Op => ({ k: "polygon", rgba: 0x2c52823f, points: new Float32Array(points) });
    const calls = run([polygon([1, 2, 3, 4, 3, 9])]);
    const path = calls.filter((c) => ["beginPath", "moveTo", "lineTo", "closePath", "fill"].includes(c[0]));
    expect(path).toEqual([["beginPath"], ["moveTo", 1, 2], ["lineTo", 3, 4], ["lineTo", 3, 9], ["closePath"], ["fill"]]);
    expect(written(calls, "fillStyle")).toEqual(["#2c52823f"]);
    expect(names(run([polygon([1, 2, 3, 4])]))).not.toContain("fill");
  });

  it("fills square batches one rectangle at a time", () => {
    const batch: Op = { k: "rectBatch", radius: 0, rects: new Float32Array([1, 2, 6, 6, 9, 2, 6, 6, 20, 2, 6, 6]), rgba: new Uint32Array([255, 255, 0xff0000ff]) };
    const calls = run([batch]);
    expect(calls.filter((c) => c[0] === "fillRect")).toEqual([["fillRect", 1, 2, 6, 6], ["fillRect", 9, 2, 6, 6], ["fillRect", 20, 2, 6, 6]]);
    expect(written(calls, "fillStyle")).toEqual(["#000000ff", "#ff0000ff"]);
    expect(names(calls)).not.toContain("fill");
  });

  it("fills a batch with one path a colour", () => {
    const batch: Op = { k: "rectBatch", radius: 3, rects: new Float32Array([1, 2, 6, 6, 9, 2, 6, 6, 20, 2, 6, 6]), rgba: new Uint32Array([255, 255, 0xff0000ff]) };
    const calls = run([batch]);
    expect(count(calls, "roundRect")).toBe(3);
    expect(count(calls, "fill")).toBe(2);
    expect(written(calls, "fillStyle")).toEqual(["#000000ff", "#ff0000ff"]);
  });
});

describe("a large batch of solid rectangles", () => {
  afterEach(() => vi.unstubAllGlobals());

  /** An OffscreenCanvas that keeps what was put into it. */
  function offscreen() {
    const made: { width: number; height: number; pixels?: Uint8ClampedArray }[] = [];
    vi.stubGlobal(
      "OffscreenCanvas",
      class {
        pixels?: Uint8ClampedArray;
        constructor(
          public width: number,
          public height: number,
        ) {
          made.push(this);
        }
        getContext() {
          return {
            createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(4 * w * h) }),
            putImageData: (image: { data: Uint8ClampedArray }) => (this.pixels = image.data),
          };
        }
      },
    );
    return made;
  }
  /** `n` rectangles of 1 x 2 CSS px in a row from (10, 20), each of the next colour of `colours`. */
  const batch = (n: number, colours: number[], shift = 0): Op => ({
    k: "rectBatch",
    radius: 0,
    rects: Float32Array.from({ length: 4 * n }, (_, i) => [10 + Math.floor(i / 4) + shift, 20, 1, 2][i % 4]!),
    rgba: Uint32Array.from({ length: n }, (_, i) => colours[i % colours.length]!),
  });

  it("is drawn as one image, pixel for device pixel", () => {
    const made = offscreen();
    const calls = run([batch(5000, [0x102030ff, 0x405060ff])], 2);
    expect(count(calls, "fillRect")).toBe(0);
    expect(made).toHaveLength(1);
    const [image] = made;
    expect([image!.width, image!.height]).toEqual([10_000, 4]);
    expect([...image!.pixels!.slice(0, 12)]).toEqual([16, 32, 48, 255, 16, 32, 48, 255, 64, 80, 96, 255]);
    expect([...image!.pixels!.slice(-4)]).toEqual([64, 80, 96, 255]); // the last row too
    expect(calls.find((c) => c[0] === "drawImage")?.slice(2)).toEqual([10, 20, 5000, 2]);
    expect(written(calls, "imageSmoothingEnabled")).toEqual([false]);
    expect(count(calls, "save")).toBe(count(calls, "restore"));
  });

  it("is filled one by one when an image could not show it the same", () => {
    const made = offscreen();
    for (const op of [batch(100, [0xff]), batch(5000, [0x10203080]), batch(5000, [0xff], 0.5)]) {
      const calls = run([op]);
      expect(count(calls, "drawImage")).toBe(0);
      expect(count(calls, "fillRect")).toBeGreaterThan(0);
    }
    expect(made).toHaveLength(0);
  });

  it("is filled one by one without an OffscreenCanvas", () => {
    expect(count(run([batch(5000, [0xff])]), "fillRect")).toBe(5000);
  });
});

describe("an arc", () => {
  const path = (inner: number, outer: number, start: number, end: number) => {
    const { ctx, calls } = fakeContext();
    const header = { version: 0, nOps: 1, nFloats: 6, nInts: 1, textBytes: 0, flags: 0, epoch: 0, width: 10, height: 10, dpr: 1 };
    draw(ctx, { header, ops: [{ k: "arc", cx: 5, cy: 6, inner, outer, start, end, rgba: 0x2c5282ff }] }, 1, "serif");
    return calls.filter((c) => ["beginPath", "arc", "lineTo", "closePath", "fill"].includes(c[0]));
  };

  it("fills a ring slice: the outer arc, then the inner one back", () => {
    expect(path(1, 4, 0, 2)).toEqual([["beginPath"], ["arc", 5, 6, 4, 0, 2], ["arc", 5, 6, 1, 2, 0, true], ["closePath"], ["fill"]]);
  });

  it("closes a pie slice at the centre, and draws nothing when empty", () => {
    expect(path(0, 4, 0, 2)).toEqual([["beginPath"], ["arc", 5, 6, 4, 0, 2], ["lineTo", 5, 6], ["closePath"], ["fill"]]);
    expect(path(0, 0, 0, 2)).toEqual([]);
    expect(path(0, 4, 2, 2)).toEqual([]);
  });
});
