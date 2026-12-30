// Text dump of a decoded list, matching crates/oviyan-core/src/dl/disasm.rs.
import type { DisplayList, Op } from "./reader.ts";

/** Rust's `{:.2}`: an exact tie rounds to even (`toFixed` rounds it up), and never "-0.00". */
export function fmt2(v: number): string {
  return fixed(v, 2);
}

function fixed(v: number, places: number): string {
  const abs = Math.abs(v);
  const unit = 10 ** places;
  const scaled = abs * unit; // exact for any f32
  const low = Math.floor(scaled);
  const text = scaled - low === 0.5 ? ((low + (low % 2)) / unit).toFixed(places) : abs.toFixed(places);
  return v < 0 && /[1-9]/.test(text) ? `-${text}` : text;
}

const rgbaText = (v: number) => `#${v.toString(16).toUpperCase().padStart(8, "0")}`;

// the characters `str::escape_debug` escapes in plain text; anything else is printed unchanged
const ESCAPES: Record<string, string> = {
  "\\": "\\\\",
  '"': '\\"',
  "'": "\\'",
  "\n": "\\n",
  "\r": "\\r",
  "\t": "\\t",
  "\0": "\\0",
};
const escapeText = (s: string) => s.replace(/[\\"'\n\r\t\0]/g, (c) => ESCAPES[c]);

const named = (names: string[], v: number) => names[v] ?? String(v);

const pairs = (p: Float32Array) => Array.from({ length: p.length >> 1 }, (_, i) => `(${fmt2(p[2 * i])},${fmt2(p[2 * i + 1])})`);

function line(op: Op): string {
  switch (op.k) {
    case "clip":
      return `ClipRect x=${fmt2(op.x)} y=${fmt2(op.y)} w=${fmt2(op.w)} h=${fmt2(op.h)}`;
    case "restore":
      return "Restore";
    case "fillRect":
      return `FillRect x=${fmt2(op.x)} y=${fmt2(op.y)} w=${fmt2(op.w)} h=${fmt2(op.h)} r=${fmt2(op.radius)} rgba=${rgbaText(op.rgba)}`;
    case "rectBatch": {
      const r = op.rects;
      const items = Array.from(op.rgba, (c, i) => `(${fmt2(r[4 * i]!)},${fmt2(r[4 * i + 1]!)},${fmt2(r[4 * i + 2]!)},${fmt2(r[4 * i + 3]!)})${rgbaText(c)}`);
      return `RectBatch r=${fmt2(op.radius)} n=${items.length} ${items.join(" ")}`;
    }
    case "line":
      return `Line x0=${fmt2(op.x0)} y0=${fmt2(op.y0)} x1=${fmt2(op.x1)} y1=${fmt2(op.y1)} w=${fmt2(op.width)} rgba=${rgbaText(op.rgba)} dash=${op.dash}`;
    case "polyline": {
      const pts = pairs(op.points);
      const caps = op.flags & 1 ? "round" : "butt";
      return `Polyline w=${fmt2(op.width)} rgba=${rgbaText(op.rgba)} dash=${op.dash} caps=${caps} n=${pts.length} pts=${pts.join(" ")}`;
    }
    case "polygon": {
      const pts = pairs(op.points);
      return `Polygon rgba=${rgbaText(op.rgba)} n=${pts.length} pts=${pts.join(" ")}`;
    }
    case "arc":
      return `Arc rgba=${rgbaText(op.rgba)} c=(${fmt2(op.cx)},${fmt2(op.cy)}) r=(${fmt2(op.inner)},${fmt2(op.outer)}) a=(${fixed(op.start, 4)},${fixed(op.end, 4)})`;
    case "text": {
      const h = named(["left", "center", "right"], op.flags & 3);
      const v = named(["top", "middle", "baseline", "bottom"], (op.flags >> 2) & 3);
      const dir = named(["auto", "ltr", "rtl"], (op.flags >> 4) & 3);
      return `Text x=${fmt2(op.x)} y=${fmt2(op.y)} size=${fmt2(op.size)} rgba=${rgbaText(op.rgba)} font=${op.font} align=${h}/${v} dir=${dir} "${escapeText(op.text)}"`;
    }
  }
}

export function dump({ header: h, ops }: DisplayList): string {
  return [
    `version ${h.version}`,
    `size ${fmt2(h.width)}x${fmt2(h.height)} dpr ${fmt2(h.dpr)}`,
    `flags 0x${h.flags.toString(16).toUpperCase().padStart(8, "0")}`,
    `counts ops=${h.nOps} floats=${h.nFloats} ints=${h.nInts} text=${h.textBytes}`,
    ...ops.map(line),
    "",
  ].join("\n");
}
