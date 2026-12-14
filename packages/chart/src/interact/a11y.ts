// The parts of the input layer that exist for people who cannot or do not drag: a reset button
// and a live region that says what range is visible. Both live inside the chart's container.
import type { ChartHandle } from "../chart.ts";
import type { Control } from "../control.ts";

const HIDDEN: Record<string, string> = {
  position: "absolute",
  width: "1px",
  height: "1px",
  overflow: "hidden",
  clip: "rect(0 0 0 0)",
  whiteSpace: "nowrap",
};

/** A number with up to six significant digits, or a time as UTC `YYYY-MM-DD HH:MM`. */
export function format(value: number, time: boolean): string {
  if (!time) return String(Number(value.toPrecision(6)));
  return Number.isFinite(value) ? new Date(value).toISOString().slice(0, 16).replace("T", " ") : String(value);
}

/**
 * Adds the reset button (shown only while the window is not the one a reset gives) and the live
 * region (told the range when a gesture ends). Returns the function that removes both.
 */
export function mountA11y(chart: ChartHandle, control: Control): () => void {
  const { container } = control;
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Reset zoom";
  // top middle: the unit labels of the axes sit in the corners, so the middle of that row is free
  Object.assign(button.style, { position: "absolute", top: "4px", left: "50%", font: "12px sans-serif" });
  const status = document.createElement("div");
  status.setAttribute("role", "status");
  status.setAttribute("aria-live", "polite");
  Object.assign(status.style, HIDDEN);

  const atHome = (): boolean => {
    const [used, home] = [chart.getViewport(), control.home()];
    return used.min === home.min && used.max === home.max;
  };
  const show = (): void => void (button.hidden = atHome());
  const onClick = (): void => control.reset();
  button.addEventListener("click", onClick);
  show();
  container.appendChild(button);
  container.appendChild(status);

  const off = chart.subscribe((event) => {
    if (event.final) {
      const time = control.isTime();
      status.textContent = `Showing ${format(event.min, time)} to ${format(event.max, time)}`;
    }
  });
  // after every draw, so the button is right after the first one, which sends no event
  const offDraw = control.onDraw(show);
  return () => {
    off();
    offDraw();
    button.removeEventListener("click", onClick);
    button.remove();
    status.remove();
  };
}
