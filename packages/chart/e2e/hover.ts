// The hover entry as an app loads it: createChart, then a lazy import of the hover entry when a tooltip is wanted.
import { createChart } from "../src/index.ts";
import type { ChartOptions, HoverEvent, TooltipOptions } from "../src/index.ts";

const events: Record<string, (HoverEvent | null)[]> = {};
const errors: string[] = [];
let n = 0;

/** Makes a 400x240 chart in its own box and returns the box id; attaches hover only when `tooltip` is given. */
async function make(options: ChartOptions, tooltip?: TooltipOptions): Promise<string> {
  const id = `c${n++}`;
  const el = document.createElement("div");
  el.id = id;
  Object.assign(el.style, { width: "400px", height: "240px", margin: "0 0 0 10px" });
  document.body.appendChild(el);
  const chart = createChart(el, { ...options, onError: (c, m) => void errors.push(`${c} ${m}`) });
  await chart.ready;
  for (let i = 0; i < 5; i++) await new Promise(requestAnimationFrame);
  events[id] = [];
  if (tooltip) {
    const { attachHover } = await import("../src/hover/index.ts");
    attachHover(chart, () => ({ tooltip, onHover: (e) => void events[id].push(e) }));
  }
  if (options.interactive) (await import("../src/interact/index.ts")).attachInteraction(chart, { tooltip: !!tooltip }); // after hover: the channel is found late
  (window as unknown as Record<string, unknown>)[`__chart_${id}`] = chart;
  return id;
}
Object.assign(window, { __make: make, __events: events, __errors: errors, __ready: true });
