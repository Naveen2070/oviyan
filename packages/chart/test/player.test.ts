import { describe, expect, it } from "vitest";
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
