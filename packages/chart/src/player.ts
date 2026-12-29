// Replays a decoded display list on a 2D canvas (docs/web-draw-semantics.md). No WASM import.
import { fontCss } from "./measure.ts";
import type { DisplayList } from "./reader.ts";

const css = (rgba: number) => `#${rgba.toString(16).padStart(8, "0")}`;
const ALIGN: CanvasTextAlign[] = ["left", "center", "right"];
const BASELINE: CanvasTextBaseline[] = ["top", "middle", "alphabetic", "bottom"];
const DIRECTION: CanvasDirection[] = ["inherit", "ltr", "rtl"];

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
