// React harness, always inside StrictMode.
import { Chart, useViewport, type ChartProps, type ChartViewportHandle } from "@oviyan/react";
import { createElement, createRef, StrictMode, useRef, type RefObject } from "react";
import { flushSync } from "react-dom";
import { createRoot, type Root } from "react-dom/client";
import { frames, install, onHidden, onHover, tooltipOf, type View } from "./adapter.ts";

const host = document.getElementById("host")!;
let root: Root | null = null;
let handle: RefObject<ChartViewportHandle | null> | null = null;
let watched: View | undefined;
/** The extra charts of `renderMany`, each in its own root. */
const many: { box: HTMLElement; root: Root; ref: RefObject<ChartViewportHandle | null> }[] = [];

/** The chart, with a ref, and the hook that reads its window. */
function Probe(props: ChartProps) {
  const ref = useRef<ChartViewportHandle>(null);
  watched = useViewport(ref);
  handle = ref;
  return createElement(Chart, { ...props, ref });
}

install({
  async render(props, onError) {
    root ??= createRoot(host);
    // the host box sizes the chart, so the component fills it unless a size prop says otherwise
    const chart = createElement(Probe, { ...props, tooltip: tooltipOf(props.tooltip), onHover, onHiddenSeriesChange: onHidden, onError, style: { height: "100%" } } as ChartProps);
    flushSync(() => root!.render(createElement(StrictMode, null, chart)));
    await frames();
  },
  async renderMany(list, onError) {
    list.forEach((props, i) => {
      if (!many[i]) {
        const box = document.body.appendChild(document.createElement("div"));
        box.style.cssText = "width: 160px; height: 90px";
        many[i] = { box, root: createRoot(box), ref: createRef() };
      }
      const { root, ref } = many[i];
      flushSync(() => root.render(createElement(Chart, { ...props, tooltip: tooltipOf(props.tooltip), onHover, onHiddenSeriesChange: onHidden, onError, ref, style: { height: "100%" } } as ChartProps)));
    });
    await frames();
  },
  handles: () => many.map((m) => m.ref.current!),
  handle: () => handle!.current!,
  watched: () => watched,
  async unmount() {
    for (const m of many.splice(0)) {
      flushSync(() => m.root.unmount());
      m.box.remove();
    }
    flushSync(() => root?.unmount());
    root = null;
    handle = null;
    watched = undefined;
    await frames();
  },
});
