// For the wrapper packages and the benchmark only; not a public API.
export { memoryBytes } from "./bridge.ts";
export { debugViewport, invalidate, recordTimings, setDefaultHeight, viewportControl } from "./chart.ts";
export type { View } from "./bridge.ts";
export type { SvgOptions } from "./svg/index.ts";
export { mountChart, type ComponentOptions, type Mounted } from "./mount.ts";
