// Display list to SVG: a port of crates/oviyan-export/src/{svg,escape}.rs. test/svg.test.ts holds
// the two to the same bytes, so change them together.
import type { LegendBox } from "../bridge.ts";
import type { DisplayList, Op } from "../reader.ts";

/** What the last frame drew. */
export interface Shown {
  list: DisplayList;
  legend?: DisplayList;
  box?: LegendBox;
  position?: "bottom" | "left" | "right";
  width: number;
  height: number;
  font: string;
}

export interface Part {
  list: DisplayList;
  x: number;
  y: number;
  clip?: [number, number];
}

/** The chart and, beside or under it, the legend's first page (a scrolled legend is not followed). */
export function compose({ list, legend, box, position = "bottom" }: Shown): Part[] {
  if (!legend || !box) return [{ list, x: 0, y: 0 }];
  const { width, height } = list.header;
  return [
    { list, x: position === "left" ? box.width : 0, y: 0 },
    {
      list: legend,
      x: position === "right" ? width : 0,
      y: position === "bottom" ? height : 0,
      clip: [box.viewWidth, box.viewHeight],
    },
  ];
}

/** Rust's `{:.N}` with trailing zeros trimmed. `v` is an f32, so `v * 100` is exact and ties go to even. */
export function num(v: number): string {
  const scaled = v * 100;
  let r = Math.round(scaled);
  if (r - scaled === 0.5 && r % 2 !== 0) r--;
  const s = (r / 100).toFixed(2).replace(/\.?0+$/, "");
  return s === "-0" ? "0" : s;
}

const ESCAPES: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
  "'": "&apos;",
};
const escape = (s: string) =>
  s
    .replace(/[\t\n\r\f]/g, " ")
    .replace(/[\0-\x1f\ufffe\uffff]/g, "\ufffd")
    .replace(/[&<>"']/g, (c) => ESCAPES[c]!);

const attrs = (pairs: Record<string, number>) =>
  Object.entries(pairs)
    .map(([k, v]) => ` ${k}="${num(v)}"`)
    .join("");

function paint(name: string, rgba: number): string {
  const a = rgba & 0xff;
  const hex = (rgba >>> 8).toString(16).padStart(6, "0");
  const opacity =
    a === 255
      ? ""
      : ` ${name}-opacity="${Math.fround(a / 255)
          .toFixed(3)
          .replace(/\.?0+$/, "")}"`;
  return ` ${name}="#${hex}"${opacity}`;
}

/** A negative size flips the origin instead. */
function rect(x: number, y: number, w: number, h: number) {
  return {
    x: w < 0 ? x + w : x,
    y: h < 0 ? y + h : y,
    width: Math.abs(w),
    height: Math.abs(h),
  };
}

const ANCHORS = ["start", "middle", "end"];
const BASELINES = ["text-before-edge", "central", "alphabetic", "text-after-edge"];

const points = (p: Float32Array) => Array.from({ length: p.length >> 1 }, (_, i) => `${num(p[2 * i]!)},${num(p[2 * i + 1]!)}`).join(" ");

/** A ring slice as a path, with the same sums as the Rust writer. */
function arc({ cx, cy, inner, outer, start, end, rgba }: Extract<Op, { k: "arc" }>): string {
  const sweep = end - start;
  if (outer <= 0 || sweep <= 0) return "";
  const parts = sweep > Math.PI ? 2 : 1;
  const at = (r: number, i: number) => {
    const a = start + (sweep * i) / parts;
    return `${num(Math.fround(cx + r * Math.cos(a)))},${num(Math.fround(cy + r * Math.sin(a)))}`;
  };
  const to = (r: number, clockwise: 0 | 1, i: number) => `A${num(r)},${num(r)} 0 0 ${clockwise} ${at(r, i)}`;
  let d = `M${at(outer, 0)}`;
  for (let i = 1; i <= parts; i++) d += to(outer, 1, i);
  if (inner > 0) {
    d += `L${at(inner, parts)}`;
    for (let i = parts - 1; i >= 0; i--) d += to(inner, 0, i);
  } else d += `L${num(cx)},${num(cy)}`;
  return `<path${paint("fill", rgba)} d="${d}Z"/>\n`;
}

function element(op: Exclude<Op, { k: "clip" | "restore" }>, family: string): string {
  switch (op.k) {
    case "fillRect": {
      const r = rect(op.x, op.y, op.w, op.h);
      if (r.width === 0 || r.height === 0) return "";
      const radius = Math.min(op.radius, r.width / 2, r.height / 2);
      return `<rect${attrs(r)}${op.radius > 0 ? attrs({ rx: radius, ry: radius }) : ""}${paint("fill", op.rgba)}/>\n`;
    }
    case "rectBatch": {
      const r = op.rects;
      return Array.from(op.rgba, (rgba, i) =>
        element({ k: "fillRect", x: r[4 * i]!, y: r[4 * i + 1]!, w: r[4 * i + 2]!, h: r[4 * i + 3]!, radius: op.radius, rgba }, family),
      ).join("");
    }
    case "line":
      if (op.width <= 0) return "";
      return `<line${attrs({ x1: op.x0, y1: op.y0, x2: op.x1, y2: op.y1 })}${paint("stroke", op.rgba)}${attrs({ "stroke-width": op.width })} stroke-linecap="butt"/>\n`;
    case "polyline": {
      const p = op.points;
      if (p.length < 4 || op.width <= 0) return "";
      const round = (op.flags & 1) !== 0;
      // a dot: the player draws this as a round cap on a zero-length stroke
      if (round && p.every((v, i) => v === p[i % 2])) {
        return `<circle${attrs({ cx: p[0]!, cy: p[1]!, r: op.width / 2 })}${paint("fill", op.rgba)}/>\n`;
      }
      return `<polyline fill="none"${paint("stroke", op.rgba)}${attrs({ "stroke-width": op.width })} stroke-linejoin="round" stroke-linecap="${round ? "round" : "butt"}" points="${points(p)}"/>\n`;
    }
    case "polygon":
      if (op.points.length < 6) return "";
      return `<polygon${paint("fill", op.rgba)} points="${points(op.points)}"/>\n`;
    case "arc":
      return arc(op);
    case "text": {
      if (!op.text) return "";
      const dir = (op.flags >> 4) & 3;
      const h = op.flags & 3;
      // text-anchor start and end flip under direction rtl; keep the physical edge
      const anchor = ANCHORS[dir === 2 && h !== 1 ? (h === 2 ? 0 : 2) : h === 3 ? 0 : h];
      const direction = dir === 1 ? ' direction="ltr"' : dir === 2 ? ' direction="rtl"' : "";
      return `<text${attrs({ x: op.x, y: op.y, "font-size": op.size })} font-family="${escape(family)}"${paint("fill", op.rgba)} text-anchor="${anchor}" dominant-baseline="${BASELINES[(op.flags >> 2) & 3]}"${direction} xml:space="preserve">${escape(op.text)}</text>\n`;
    }
  }
}

export function writeSvg(parts: Part[], width: number, height: number, family: string, idPrefix: string): string {
  if (!/^[A-Za-z_][A-Za-z0-9_-]*$/.test(idPrefix)) throw new Error("oviyan: idPrefix must be letters, digits, - or _");
  let defs = "";
  let body = "";
  let clips = 0;
  const clip = (x: number, y: number, w: number, h: number) => {
    const id = `${idPrefix}-clip-${clips++}`;
    defs += `<clipPath id="${id}"><rect${attrs(rect(x, y, w, h))}/></clipPath>\n`;
    body += `<g clip-path="url(#${id})">\n`;
  };
  for (const part of parts) {
    body += `<g transform="translate(${num(part.x)} ${num(part.y)})">\n`;
    let open = 0;
    if (part.clip) clip(0, 0, ...part.clip);
    for (const op of part.list.ops) {
      if (op.k === "clip") {
        clip(op.x, op.y, op.w, op.h);
        open++;
      } else if (op.k !== "restore") body += element(op, family);
      else if (open > 0) {
        open--;
        body += "</g>\n";
      }
    }
    body += "</g>\n".repeat(open + (part.clip ? 1 : 0) + 1);
  }
  const size = `width="${num(width)}" height="${num(height)}" viewBox="0 0 ${num(width)} ${num(height)}"`;
  return `<svg xmlns="http://www.w3.org/2000/svg" ${size} direction="ltr">\n<defs>\n${defs}</defs>\n${body}</svg>\n`;
}
