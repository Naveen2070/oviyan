"use client";

import { mountChart, type ComponentOptions, type Mounted } from "@oviyan/chart/internal";
import { useEffect, useRef, type HTMLAttributes } from "react";

/** The chart options, plus any attribute of the `div` the chart is drawn in. */
export interface ChartProps
  extends ComponentOptions,
    Omit<HTMLAttributes<HTMLDivElement>, keyof ComponentOptions | "children"> {}

/**
 * An Oviyan chart. It fills its element: give it `width` and `height`, or size it with CSS. With
 * no height from either, it is drawn 300px tall and warns on the console.
 * Keep `series`, `xAxis` and `yAxis` stable (state or `useMemo`): a new object copies the data
 * again. `legend` is compared by its values.
 */
export function Chart(props: ChartProps) {
  const {
    series,
    xAxis,
    yAxis,
    colorAxisUnits,
    legend,
    width,
    height,
    fontFamily,
    maxPoints,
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
    width,
    height,
    fontFamily,
    maxPoints,
    onError,
  };
  const element = useRef<HTMLDivElement>(null);
  const chart = useRef<Mounted | null>(null);

  useEffect(() => {
    const mounted = mountChart(element.current!, options);
    chart.current = mounted;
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
}
