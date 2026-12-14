// The optional slider strip: two native range inputs over the data's x extent, one for each end of
// the window. It is laid over the bottom edge of the chart's box, not placed in the flow: the chart
// sizes itself from its container, so an element in the flow would make an auto-height box grow
// on every redraw. The box gets bottom padding for the strip, so it does not cover the legend or the
// x labels (the chart fills the content box).
import type { ChartHandle } from "../chart.ts";
import type { Control } from "../control.ts";

const STEPS = 1000;

export function mountSlider(chart: ChartHandle, control: Control): () => void {
  const strip = document.createElement("div");
  Object.assign(strip.style, {
    position: "absolute",
    left: "0",
    right: "0",
    bottom: "2px",
    display: "flex",
    gap: "8px",
    padding: "0 8px",
  });
  const input = (label: string) => {
    const el = document.createElement("input");
    el.type = "range";
    el.setAttribute("min", "0");
    el.setAttribute("max", String(STEPS));
    el.setAttribute("step", "1");
    el.setAttribute("aria-label", label);
    el.style.flex = "1";
    strip.appendChild(el);
    return el;
  };
  const [start, end] = [input("Window start"), input("Window end")];

  const at = (el: HTMLInputElement) => {
    const [e0, e1] = control.extent() ?? [0, 1];
    return e0 + (Number(el.value) / STEPS) * (e1 - e0);
  };
  // `drawn` is false before the first event: the strip then follows the data, not the build
  const sync = (drawn = true): void => {
    const extent = control.extent();
    strip.hidden = !extent || (drawn && !control.getView());
    if (!extent) return;
    const [e0, e1] = extent;
    const { min, max } = drawn ? chart.getViewport() : { min: e0, max: e1 };
    const pos = (v: number) => String(Math.round(((v - e0) / (e1 - e0 || 1)) * STEPS));
    start.value = pos(min);
    end.value = pos(max);
  };
  // the other end stays; a start past the end is raised to the narrowest window by the clamp
  const onStart = (): void => control.change({ min: at(start), max: chart.getViewport().max }, "set", false);
  const onEnd = (): void => control.change({ min: chart.getViewport().min, max: at(end) }, "set", false);
  const onRelease = (): void => control.end();

  start.addEventListener("input", onStart);
  end.addEventListener("input", onEnd);
  for (const el of [start, end]) el.addEventListener("change", onRelease);
  sync(false);
  const { container } = control;
  const padding = container.style.paddingBottom;
  container.style.paddingBottom = "30px";
  container.appendChild(strip);
  const off = control.onDraw(() => sync());
  return () => {
    off();
    start.removeEventListener("input", onStart);
    end.removeEventListener("input", onEnd);
    for (const el of [start, end]) el.removeEventListener("change", onRelease);
    strip.remove();
    container.style.paddingBottom = padding;
  };
}
