// Touch for the tooltip: a tap pins, a hold under the slop follows the finger, a lift, a cancel or
// a second finger ends it. While following it stops the page scrolling and takes the pointer from
// the pan of the interact entry, when that is attached.
import type { GestureChannel } from "../interact/index.ts";

/** How long a touch must stay put to start following, in ms. */
export const HOLD_MS = 350;
/** How far it may move, in CSS pixels, before it is a pan or a scroll instead. */
export const HOLD_SLOP_PX = 8;

export function attachTouch(
  canvas: HTMLCanvasElement,
  hooks: { start(x: number, y: number): void; move(x: number, y: number): void; end(): void; pinTap(x: number, y: number): void },
): () => void {
  let first: { id: number; x: number; y: number } | null = null; // the touch that may still tap or hold
  let timer: ReturnType<typeof setTimeout> | undefined;
  let following = false;

  const local = (e: PointerEvent): [number, number] => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const stop = (): void => {
    clearTimeout(timer);
    first = null;
    if (following) {
      following = false;
      hooks.end();
    }
  };
  const onDown = (e: PointerEvent): void => {
    if (e.pointerType !== "touch") return;
    stop();
    if (!e.isPrimary) return; // a second finger is a pinch
    const f = (first = { id: e.pointerId, x: e.clientX, y: e.clientY });
    timer = setTimeout(() => {
      first = null;
      following = true;
      (canvas as unknown as Record<symbol, GestureChannel | undefined>)[Symbol.for("oviyan.gesture")]?.claim(f.id);
      hooks.start(...local(e));
    }, HOLD_MS);
  };
  const onMove = (e: PointerEvent): void => {
    if (e.pointerType !== "touch") return;
    if (following) hooks.move(...local(e));
    else if (first?.id === e.pointerId && Math.hypot(e.clientX - first.x, e.clientY - first.y) >= HOLD_SLOP_PX) stop(); // a pan or a scroll
  };
  const onUp = (e: PointerEvent): void => {
    if (e.pointerType !== "touch") return;
    if (e.type === "pointerup" && first?.id === e.pointerId) hooks.pinTap(...local(e)); // the timer has not fired: a tap
    stop();
  };
  const onTouchMove = (e: TouchEvent): void => {
    if (following && e.cancelable) e.preventDefault();
  };
  const bound: [string, (e: never) => void, AddEventListenerOptions?][] = [
    ["pointerdown", onDown],
    ["pointermove", onMove],
    ["pointerup", onUp],
    ["pointercancel", onUp],
    ["touchmove", onTouchMove, { passive: false }],
  ];
  for (const [type, f, o] of bound) canvas.addEventListener(type, f as EventListener, o);
  return () => {
    for (const [type, f] of bound) canvas.removeEventListener(type, f as EventListener);
    stop();
  };
}
