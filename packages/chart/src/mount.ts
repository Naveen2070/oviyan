// The behaviour every framework wrapper shares (ADR 0015): mount, pass new options, destroy.
import { createChart, setDefaultHeight } from "./chart.ts";
import { ERRORS } from "./errors.ts";
import type { ChartOptions, Legend } from "./options.ts";

/** What a component takes: every option except the creation mode, which is always 'deferred'. */
export type ComponentOptions = Omit<ChartOptions, "mode">;

export interface Mounted {
  /** The component's full current options. Only what changed reaches the chart: compared by reference, `legend` by its values. */
  set(options: ComponentOptions): void;
  destroy(): void;
}

/** How tall a component draws when neither a prop nor CSS gives its element a height. */
const DEFAULT_HEIGHT = 300;

type Key = Exclude<keyof ComponentOptions, "onError">;
// `satisfies` fails the type check when an option is added and not listed here
const KEYS = Object.keys({
  series: true,
  xAxis: true,
  yAxis: true,
  colorAxisUnits: true,
  legend: true,
  width: true,
  height: true,
  fontFamily: true,
  maxPoints: true,
} satisfies Record<Key, true>) as Key[];

/** The same value: the same object, or for `legend` two objects saying the same thing. */
function same(key: Key, a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (key !== "legend" || !a || !b || typeof a !== "object" || typeof b !== "object") return false;
  const [x, y] = [a as Legend, b as Legend];
  return x.position === y.position && x.layout === y.layout && x.height === y.height && x.width === y.width;
}

const pick = (o: ComponentOptions) =>
  Object.fromEntries(KEYS.map((key) => [key, o[key]])) as unknown as ComponentOptions;

export function mountChart(container: HTMLElement, options: ComponentOptions): Mounted {
  let latest = options;
  /** The options the chart last accepted; new ones are compared with these. */
  let accepted = pick(options);
  let rejected = false;
  let updates = 0;
  let destroyed = false;
  // one handler for the chart's life, so a new callback never causes an update
  const onError = (code: number, message: string) => {
    if (code === ERRORS.InvalidOption) rejected = true;
    if (latest.onError) latest.onError(code, message);
    else console.warn(`oviyan: ${message}`);
  };
  const chart = createChart(container, { ...accepted, onError });
  setDefaultHeight(chart, DEFAULT_HEIGHT);

  return {
    set(next) {
      if (destroyed) return;
      latest = next;
      const changed = KEYS.filter((key) => !same(key, accepted[key], next[key]));
      if (changed.length === 0) return;
      rejected = false;
      const update = ++updates;
      chart.update(Object.fromEntries(changed.map((key) => [key, next[key]])));
      // a rejected update changed nothing, so its keys must be sent again next time. If onError
      // called set() meanwhile, that newer call has the last word.
      if (update === updates && !rejected) accepted = pick(next);
    },
    destroy() {
      destroyed = true;
      chart.destroy();
    },
  };
}
