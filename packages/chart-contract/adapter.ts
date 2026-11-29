// What a framework harness provides, and the object the scenarios drive (`window.contract`).
import { memoryBytes } from "@oviyan/chart/internal";

export type Props = {
  series: unknown[];
  xAxis?: unknown;
  yAxis?: unknown[];
  colorAxisUnits?: boolean;
  legend?: boolean | { position?: "bottom" | "left" | "right" };
  width?: number;
  height?: number;
  maxPoints?: number;
};
export type OnError = (code: number, message: string) => void;

export interface Framework {
  /** Renders the component with these props, re-rendering when already mounted. */
  render(props: Props, onError: OnError): Promise<void>;
  unmount(): Promise<void>;
}

export interface Contract {
  mount(props: Props, handler: number): Promise<void>;
  /** "same" re-renders with the very same objects as last time. */
  set(props: Props | "same", handler: number): Promise<void>;
  unmount(): Promise<void>;
  errors: { handler: number; code: number }[];
  /** How many times any chart canvas was cleared for a redraw. */
  draws(): number;
  memory(): number;
}

export const frames = async (n = 2) => {
  for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame);
};

export function install(framework: Framework): void {
  let draws = 0;
  const clearRect = CanvasRenderingContext2D.prototype.clearRect;
  CanvasRenderingContext2D.prototype.clearRect = function (...args) {
    draws++;
    clearRect.apply(this, args);
  };
  const errors: Contract["errors"] = [];
  const handlers = new Map<number, OnError>();
  const handler = (id: number) => {
    let f = handlers.get(id);
    if (!f) handlers.set(id, (f = (code) => void errors.push({ handler: id, code })));
    return f;
  };
  let last: Props;
  const contract: Contract = {
    mount: (props, id) => framework.render((last = props), handler(id)),
    set: (props, id) => framework.render(props === "same" ? last : (last = props), handler(id)),
    unmount: () => framework.unmount(),
    errors,
    draws: () => draws,
    memory: memoryBytes,
  };
  Object.assign(window, { contract });
}
