// The browser SVG writer must produce the same bytes as the Rust one (crates/oviyan-export).
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { decode } from "../src/reader.ts";
import { compose, num, writeSvg } from "../src/svg/write.ts";
import { goldenBytes } from "./goldens.ts";

const want = (name: string) => readFileSync(new URL(`../../../crates/oviyan-export/tests/golden/${name}.svg`, import.meta.url), "utf8").replaceAll("\r\n", "\n");

describe("svg export", () => {
  it.each(["line_basic", "bar_basic", "mixed_basic", "legend_grid", "synthetic", "area_basic", "scatter_basic", "candlestick_basic", "heatmap_basic"])("%s equals the Rust golden", (name) => {
    const list = decode(goldenBytes(name));
    const { width, height } = list.header;
    expect(writeSvg([{ list, x: 0, y: 0 }], width, height, "sans-serif", "oviyan")).toBe(want(name));
  });

  it("rounds ties to even, as Rust does", () => {
    expect([0.125, 0.375, -0.125, 2.5, -0.001, 100].map(num)).toEqual(["0.12", "0.38", "-0.12", "2.5", "0", "100"]);
  });

  it("puts the legend beside or under the chart and clips it", () => {
    const list = decode(goldenBytes("line_basic"));
    const box = {
      width: 80,
      height: 40,
      viewWidth: 80,
      viewHeight: 30,
      contentWidth: 80,
      contentHeight: 90,
    };
    const at = (position?: "bottom" | "left" | "right") =>
      compose({
        list,
        legend: list,
        box,
        position,
        width: 400,
        height: 300,
        font: "serif",
      });
    const spots = (p: ReturnType<typeof at>) => p.map(({ x, y }) => [x, y]);
    expect(spots(at())).toEqual([
      [0, 0],
      [0, list.header.height],
    ]);
    expect(spots(at("left"))).toEqual([
      [80, 0],
      [0, 0],
    ]);
    expect(spots(at("right"))).toEqual([
      [0, 0],
      [list.header.width, 0],
    ]);
    expect(at()[1].clip).toEqual([80, 30]);
    expect(compose({ list, width: 400, height: 300, font: "serif" })).toHaveLength(1);
  });

  it("refuses an id prefix that could break out of the markup", () => {
    expect(() => writeSvg([], 1, 1, "serif", 'a"><script>')).toThrow(/idPrefix/);
  });

  it("writes a batch as the same rectangles one by one", () => {
    const header = decode(goldenBytes("line_basic")).header;
    const svgOf = (ops: Parameters<typeof writeSvg>[0][number]["list"]["ops"]) => writeSvg([{ list: { header, ops }, x: 0, y: 0 }], 100, 50, "serif", "oviyan");
    const rect = (x: number) => ({ k: "fillRect" as const, x, y: 2, w: 6, h: 6, radius: 3, rgba: 0x2c5282ff });
    const batch = { k: "rectBatch" as const, radius: 3, rects: new Float32Array([1, 2, 6, 6, 9, 2, 6, 6]), rgba: new Uint32Array([0x2c5282ff, 0x2c5282ff]) };
    expect(svgOf([batch])).toBe(svgOf([rect(1), rect(9)]));
  });

  it("writes a polygon as Rust does", () => {
    const header = decode(goldenBytes("line_basic")).header;
    const ops = [
      { k: "polygon" as const, rgba: 0x2c52823f, points: new Float32Array([1, 2, 3, 4, 3, 9, 1, 9]) },
      { k: "polygon" as const, rgba: 0x2c52823f, points: new Float32Array([1, 2, 3, 4]) },
    ];
    const out = writeSvg([{ list: { header, ops }, x: 0, y: 0 }], 100, 50, "serif", "oviyan");
    expect(out.match(/<polygon[^>]*>/g)).toEqual(['<polygon fill="#2c5282" fill-opacity="0.247" points="1,2 3,4 3,9 1,9"/>']);
  });
});
