// The TypeScript reader and dump must agree with the Rust golden text (ADR 0010).
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { dump } from "../src/dump.ts";
import { decode } from "../src/reader.ts";
import { golden, goldenBytes } from "./goldens.ts";

describe("display list conformance", () => {
  const names = [
    "line_basic", "line_gap", "line_dpr2", "line_empty", "line_m4", "bar_basic", "bar_negative", "bar_numeric", "bar_zoomed",
    "line_two_series", "line_two_series_gap", "line_zoomed",
    "line_axes_two", "line_axes_four", "line_axes_ends", "line_axes_units",
    "legend_grid", "legend_line", "legend_side", "legend_units",
    "legend_grid_hidden", "legend_line_hidden", "legend_side_hidden", "mixed_hidden_bar", "area_basic", "area_gap", "scatter_basic", "candlestick_basic", "heatmap_basic", "pie_basic",
  ];

  it.each(names)("%s: decode and dump equals the Rust golden", (name) => {
    const want = readFileSync(golden(`${name}.txt`), "utf8").replaceAll("\r\n", "\n");
    expect(dump(decode(goldenBytes(name)))).toBe(want);
  });

  // decode only: its escaped Tamil follows the Rust toolchain's Unicode tables
  it("synthetic decodes", () => {
    const { header, ops } = decode(goldenBytes("synthetic"));
    expect(header).toMatchObject({ width: 400, height: 300, dpr: 2, flags: 6, textBytes: 30 });
    expect(ops.map((o) => o.k)).toEqual([
      "clip", "fillRect", "line", "polyline", "polyline", "polyline", "text", "text", "restore",
    ]);
    expect(ops.flatMap((o) => (o.k === "text" ? [o.text] : []))).toEqual(["மார்ச்", 'tab\there "q"']);
  });
});
