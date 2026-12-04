// The second canvas above the chart that shows the core's overlay list (crosshair and markers).
import type { Control } from "../control.ts";
import { draw } from "../player.ts";
import { decode } from "../reader.ts";

export interface Overlay {
  /** Clears the overlay, then draws `bytes` (a display list) when given. The canvas is made on the first call with bytes. */
  show(bytes: Uint8Array | null): void;
  remove(): void;
}

export function createOverlay({ canvas, container }: Control): Overlay {
  let el: HTMLCanvasElement | undefined;
  let set = false; // whether this overlay made the container positioned
  return {
    show(bytes) {
      if (!el) {
        if (!bytes) return;
        // the overlay is absolute: it needs the chart's box as its frame
        if (globalThis.getComputedStyle?.(container).position === "static") {
          container.style.position = "relative";
          set = true;
        }
        el = document.createElement("canvas");
        el.setAttribute("aria-hidden", "true");
        Object.assign(el.style, { position: "absolute", pointerEvents: "none" });
        container.appendChild(el);
      }
      // same device size as the chart canvas; resizing clears it
      if (el.width !== canvas.width) el.width = canvas.width;
      if (el.height !== canvas.height) el.height = canvas.height;
      const [c, p] = [container.getBoundingClientRect(), canvas.getBoundingClientRect()];
      Object.assign(el.style, { left: `${p.left - c.left - container.clientLeft}px`, top: `${p.top - c.top - container.clientTop}px`, width: canvas.style.width, height: canvas.style.height });
      const ctx = el.getContext("2d");
      if (!ctx) return;
      ctx.clearRect(0, 0, el.width, el.height);
      if (bytes) draw(ctx, decode(bytes), globalThis.devicePixelRatio || 1, "");
    },
    remove() {
      el?.remove();
      el = undefined;
      if (set && container.style.position === "relative") container.style.position = "";
      set = false;
    },
  };
}
