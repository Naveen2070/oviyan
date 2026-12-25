"use client";

import type { ViewportEvent, ViewportRange } from "@oviyan/chart";
import { mountChart, type ComponentOptions, type Mounted } from "@oviyan/chart/internal";
import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type HTMLAttributes,
  type RefObject,
} from "react";

/** The chart options, plus any attribute of the `div` the chart is drawn in. */
export interface ChartProps
  extends ComponentOptions,
    Omit<HTMLAttributes<HTMLDivElement>, keyof ComponentOptions | "children"> {}

/** What a ref to a `Chart` gives: the viewport calls of the chart (see `useViewport`), its legend items and `toSvg()`. */
export type ChartViewportHandle = Pick<Mounted, "getViewport" | "setViewport" | "clearViewport" | "subscribe" | "getLegendItems" | "toSvg">;

/**
 * An Oviyan chart. It fills its element: give it `width` and `height`, or size it with CSS. With
 * no height from either, it is drawn 300px tall and warns on the console.
 * Keep `series`, `xAxis` and `yAxis` stable (state or `useMemo`): a new object copies the data
 * again. `legend` is compared by its values; `hiddenSeries` and `defaultHiddenSeries` by their keys, in any order. `viewport` and `defaultViewport` are compared by value.
 * `tooltip` may be an inline object: only a change of its `mode` re-attaches the hover. `onHover` gets
 * the hit under the pointer, or `null`. A ref gives the viewport calls, `getLegendItems()` and `toSvg()`.
 */
export const Chart = forwardRef<ChartViewportHandle, ChartProps>(function Chart(props, ref) {
  const {
    series,
    xAxis,
    yAxis,
    colorAxisUnits,
    legend,
    hiddenSeries,
    defaultHiddenSeries,
    onHiddenSeriesChange,
    width,
    height,
    fontFamily,
    maxPoints,
    viewport,
    defaultViewport,
    group,
    interactive,
    drag,
    slider,
    tooltip,
    onHover,
    onViewportChange,
    onError,
    style,
    ...attributes
  } = props;
  const options: ComponentOptions = {
    series,
    xAxis,
    yAxis,
    colorAxisUnits,
    legend,
    hiddenSeries,
    defaultHiddenSeries,
    onHiddenSeriesChange,
    width,
    height,
    fontFamily,
    maxPoints,
    viewport,
    defaultViewport,
    group,
    interactive,
    drag,
    slider,
    tooltip,
    onHover,
    onViewportChange,
    onError,
  };
  const element = useRef<HTMLDivElement>(null);
  const chart = useRef<Mounted | null>(null);
  // one set of listeners for the component's life, so a remount (StrictMode) keeps the subscriptions
  const listeners = useRef(new Set<(event: ViewportEvent) => void>());
  // a call made before the chart is mounted is applied when it is
  const pending = useRef<ViewportRange | null | undefined>(undefined);

  useImperativeHandle(
    ref,
    () => ({
      getViewport: () => chart.current?.getViewport() ?? { min: 0, max: 1, seq: 0 },
      getLegendItems: () => chart.current?.getLegendItems() ?? [],
      toSvg: (svg) => chart.current?.toSvg(svg) ?? Promise.resolve(null),
      setViewport: (v) => (chart.current ? chart.current.setViewport(v) : void (pending.current = v)),
      clearViewport: () => (chart.current ? chart.current.clearViewport() : void (pending.current = null)),
      subscribe: (fn) => {
        listeners.current.add(fn);
        return () => void listeners.current.delete(fn);
      },
    }),
    [],
  );

  useEffect(() => {
    const mounted = mountChart(element.current!, options);
    chart.current = mounted;
    mounted.subscribe((event) => listeners.current.forEach((fn) => fn(event)));
    if (pending.current) mounted.setViewport(pending.current);
    else if (pending.current === null) mounted.clearViewport();
    pending.current = undefined;
    return () => {
      chart.current = null;
      mounted.destroy();
    };
    // mounts once; the effect below forwards every later change
  }, []);

  // mountChart ignores options that have not changed
  useEffect(() => chart.current?.set(options));

  const size = { width: width ?? style?.width, height: height ?? style?.height };
  return <div {...attributes} ref={element} style={{ ...style, ...size }} />;
});

/**
 * The window a chart draws, as `{ min, max, seq }`: `undefined` until the chart reports its first
 * change, then the last one, re-rendering on each. Pass the ref given to `Chart`.
 */
export function useViewport(
  handle: RefObject<ChartViewportHandle | null>,
): { min: number; max: number; seq: number } | undefined {
  const [view, setView] = useState<{ min: number; max: number; seq: number }>();
  useEffect(() => handle.current?.subscribe(({ min, max, seq }) => setView({ min, max, seq })), [handle]);
  return view;
}
