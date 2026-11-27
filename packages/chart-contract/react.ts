// React harness, always inside StrictMode.
import { Chart, type ChartProps } from "@oviyan/react";
import { createElement, StrictMode } from "react";
import { flushSync } from "react-dom";
import { createRoot, type Root } from "react-dom/client";
import { frames, install } from "./adapter.ts";

const host = document.getElementById("host")!;
let root: Root | null = null;

install({
  async render(props, onError) {
    root ??= createRoot(host);
    // the host box sizes the chart, so the component fills it unless a size prop says otherwise
    const chart = createElement(Chart, { ...props, onError, style: { height: "100%" } } as ChartProps);
    flushSync(() => root!.render(createElement(StrictMode, null, chart)));
    await frames();
  },
  async unmount() {
    flushSync(() => root?.unmount());
    root = null;
    await frames();
  },
});
