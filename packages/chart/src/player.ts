// Replays a decoded display list on a 2D canvas (docs/web-draw-semantics.md). No WASM import.
import { fontCss } from "./measure.ts";
import type { DisplayList } from "./reader.ts";

const css = (rgba: number) => `#${rgba.toString(16).padStart(8, "0")}`;
const ALIGN: CanvasTextAlign[] = ["left", "center", "right"];
const BASELINE: CanvasTextBaseline[] = ["top", "middle", "alphabetic", "bottom"];
const DIRECTION: CanvasDirection[] = ["inherit", "ltr", "rtl"];

/** Below this many rectangles, filling them one by one is quick enough. */
const STAMP_ABOVE = 4096;

/**
 * Draws many solid rectangles as one image, many times faster than filling each: a heatmap's
 * cells. Only where the picture is the same to the pixel: every colour opaque, every edge on a
 * device pixel. Returns false, having drawn nothing, where that does not hold.
 */
function stamp(ctx: CanvasRenderingContext2D, r: Float32Array, rgba: Uint32Array, dpr: number): boolean {
  if (rgba.length <= STAMP_ABOVE || typeof OffscreenCanvas === "undefined") return false;
  const px = new Int32Array(4 * rgba.length); // left, top, right, bottom of each, in device pixels
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (let i = 0; i < rgba.length; i++) {
    if ((rgba[i]! & 0xff) !== 0xff) return false;
    const x = r[4 * i]! * dpr;
    const y = r[4 * i + 1]! * dpr;
    const x1 = x + r[4 * i + 2]! * dpr;
    const y1 = y + r[4 * i + 3]! * dpr;
    const a = Math.round(x);
    const b = Math.round(y);
    const c = Math.round(x1);
    const d = Math.round(y1);
    // written to fail on NaN too
    if (!(c >= a && d >= b && Math.abs(x - a) < 0.01 && Math.abs(y - b) < 0.01 && Math.abs(x1 - c) < 0.01 && Math.abs(y1 - d) < 0.01)) return false;
    px[4 * i] = a;
    px[4 * i + 1] = b;
    px[4 * i + 2] = c;
    px[4 * i + 3] = d;
    if (a < left) left = a;
    if (b < top) top = b;
    if (c > right) right = c;
    if (d > bottom) bottom = d;
  }
  const width = right - left;
  const height = bottom - top;
  if (!(width > 0 && height > 0 && width * height <= 1 << 24)) return false;
  const off = new OffscreenCanvas(width, height);
  const into = off.getContext("2d");
  if (!into) return false;
  const image = into.createImageData(width, height);
  const pixels = new Uint32Array(image.data.buffer);
  for (let i = 0; i < rgba.length; i++) {
    const c = rgba[i]!;
    // 0xRRGGBBAA to the bytes R, G, B, A of a little-endian word
    const word = ((c << 24) | ((c << 8) & 0xff0000) | ((c >>> 8) & 0xff00) | (c >>> 24)) >>> 0;
    const from = px[4 * i]! - left;
    const to = px[4 * i + 2]! - left;
    for (let row = px[4 * i + 1]! - top, end = px[4 * i + 3]! - top; row < end; row++) {
      // a loop, not fill(): a cell is a few pixels wide
      for (let at = row * width + from, last = row * width + to; at < last; at++) pixels[at] = word;
    }
  }
  into.putImageData(image, 0, 0);
  ctx.save();
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(off, left / dpr, top / dpr, width / dpr, height / dpr);
  ctx.restore();
  return true;
}

/** Clears the canvas and draws `list` at device pixel ratio `dpr`. Leaves no saved state behind. */
export function draw(ctx: CanvasRenderingContext2D, list: DisplayList, dpr: number, fontFamily: string): void {
  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.lineJoin = "round";
  let open = 0; // clips not yet restored
  for (const op of list.ops) {
    switch (op.k) {
      case "clip":
        ctx.save();
        ctx.beginPath();
        ctx.rect(op.x, op.y, op.w, op.h);
        ctx.clip();
        open++;
        break;
      case "restore":
        if (open > 0) {
          ctx.restore();
          open--;
        }
        break;
      case "fillRect":
        ctx.fillStyle = css(op.rgba);
        if (op.radius > 0) {
          ctx.beginPath();
          ctx.roundRect(op.x, op.y, op.w, op.h, op.radius);
          ctx.fill();
        } else {
          ctx.fillRect(op.x, op.y, op.w, op.h);
        }
        break;
      case "rectBatch": {
        const { rects: r, rgba, radius } = op;
        // square dots come by the ten thousand: one fillRect each draws far faster than one path
        if (radius <= 0) {
          if (stamp(ctx, r, rgba, dpr)) break;
          let last: number | undefined;
          for (let i = 0; i < rgba.length; i++) {
            if (rgba[i] !== last) ctx.fillStyle = css((last = rgba[i]!));
            ctx.fillRect(r[4 * i]!, r[4 * i + 1]!, r[4 * i + 2]!, r[4 * i + 3]!);
          }
          break;
        }
        // one path for each run of one colour
        for (let i = 0; i < rgba.length; ) {
          const colour = rgba[i]!;
          ctx.fillStyle = css(colour);
          ctx.beginPath();
          for (; i < rgba.length && rgba[i] === colour; i++) {
            const [x, y, w, h] = [r[4 * i]!, r[4 * i + 1]!, r[4 * i + 2]!, r[4 * i + 3]!];
            ctx.roundRect(x, y, w, h, radius);
          }
          ctx.fill();
        }
        break;
      }
      case "line":
        // canvas ignores a zero width and would keep the previous one
        if (op.width <= 0) break;
        ctx.strokeStyle = css(op.rgba);
        ctx.lineWidth = op.width;
        ctx.lineCap = "butt";
        ctx.beginPath();
        ctx.moveTo(op.x0, op.y0);
        ctx.lineTo(op.x1, op.y1);
        ctx.stroke();
        break;
      case "polyline": {
        const p = op.points;
        if (p.length < 4 || op.width <= 0) break;
        ctx.strokeStyle = css(op.rgba);
        ctx.lineWidth = op.width;
        ctx.lineCap = op.flags & 1 ? "round" : "butt";
        ctx.beginPath();
        ctx.moveTo(p[0], p[1]);
        for (let i = 2; i + 1 < p.length; i += 2) ctx.lineTo(p[i], p[i + 1]);
        ctx.stroke();
        break;
      }
      case "polygon": {
        const p = op.points;
        if (p.length < 6) break;
        ctx.fillStyle = css(op.rgba);
        ctx.beginPath();
        ctx.moveTo(p[0], p[1]);
        for (let i = 2; i + 1 < p.length; i += 2) ctx.lineTo(p[i], p[i + 1]);
        ctx.closePath();
        ctx.fill();
        break;
      }
      case "arc":
        if (op.outer <= 0 || op.end <= op.start) break;
        ctx.fillStyle = css(op.rgba);
        ctx.beginPath();
        ctx.arc(op.cx, op.cy, op.outer, op.start, op.end);
        if (op.inner > 0) ctx.arc(op.cx, op.cy, op.inner, op.end, op.start, true);
        else ctx.lineTo(op.cx, op.cy);
        ctx.closePath();
        ctx.fill();
        break;
      case "text":
        ctx.fillStyle = css(op.rgba);
        ctx.font = fontCss(fontFamily, op.size);
        ctx.textAlign = ALIGN[op.flags & 3] ?? "left";
        ctx.textBaseline = BASELINE[(op.flags >> 2) & 3];
        ctx.direction = DIRECTION[(op.flags >> 4) & 3] ?? "inherit";
        ctx.fillText(op.text, op.x, op.y);
        break;
    }
  }
  for (; open > 0; open--) ctx.restore();
  ctx.restore();
}
