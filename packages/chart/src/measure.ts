import { guard } from "./host.ts";

/** The one font string, used both to measure and to draw. */
export const fontCss = (family: string, size: number): string => `${size}px ${family}`;

/** The measurer handed to the engine: `(text, size) => width` in CSS pixels. */
export function createMeasure(
  ctx: CanvasRenderingContext2D,
  family: () => string,
  onFail: () => void,
): (text: string, size: number) => number {
  return guard((text: string, size: number) => {
    ctx.font = fontCss(family(), size);
    return ctx.measureText(text).width;
  }, onFail);
}
