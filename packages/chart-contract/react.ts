// React harness, always inside StrictMode.
import { Chart, useViewport, type ChartProps, type ChartViewportHandle } from "@oviyan/react";
import { createElement, StrictMode, useRef, type RefObject } from "react";
import { flushSync } from "react-dom";
import { createRoot, type Root } from "react-dom/client";
import { frames, install, type View } from "./adapter.ts";

const host = document.getElementById("host")!;
let root: Root | null = null;
let handle: RefObject<ChartViewportHandle | null> | null = null;
let watched: View | undefined;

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
    const chart = createElement(Probe, { ...props, onError, style: { height: "100%" } } as ChartProps);
    flushSync(() => root!.render(createElement(StrictMode, null, chart)));
    await frames();
  },
  handle: () => handle!.current!,
  watched: () => watched,
  async unmount() {
    flushSync(() => root?.unmount());
    root = null;
    handle = null;
    watched = undefined;
    await frames();
  },
});
