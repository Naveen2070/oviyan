// Small hand-written stand-ins for browser objects.
import { vi } from "vitest";

export type Call = [name: string, ...args: unknown[]];

/** A 2D context that records every method call and property write as `[name, ...args]`. */
export function fakeContext(canvas: { width: number; height: number } = { width: 320, height: 180 }) {
  const calls: Call[] = [];
  const state: Record<string, unknown> = {
    canvas,
    measureText: (s: string) => ({ width: s.length * 6 }),
  };
  const ctx = new Proxy(state, {
    get: (target, key: string) =>
      key in target
        ? target[key]
        : (...args: unknown[]) => {
            calls.push([key, ...args]);
          },
    set: (target, key: string, value) => {
      target[key] = value;
      calls.push([`set ${key}`, value]);
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { ctx, calls };
}

export interface FakeCanvas {
  width: number;
  height: number;
  style: Record<string, string>;
  attributes: Record<string, string>;
  calls: Call[];
  context: CanvasRenderingContext2D;
  setAttribute(name: string, value: string): void;
  getContext(): CanvasRenderingContext2D;
  remove(): void;
}

export interface FakeContainer {
  clientWidth: number;
  clientHeight: number;
  children: FakeCanvas[];
  appendChild(child: FakeCanvas): void;
}

/** Stubs the browser globals `createChart` uses. Frames run only when `tick` is called. */
export function fakeDom() {
  const frames = new Map<number, () => void>();
  let lastFrame = 0;
  const observers = new Map<object, { target: object; callback: () => void }>();
  const ratio = new Set<() => void>();
  const fonts = new Set<() => void>();
  const boxes: FakeContainer[] = [];
  let onCanvas = (_: FakeCanvas) => {};

  const listeners = (set: Set<() => void>) => ({
    addEventListener: (_: string, f: () => void) => void set.add(f),
    removeEventListener: (_: string, f: () => void) => void set.delete(f),
  });

  function canvas(): FakeCanvas {
    const c = {
      width: 0,
      height: 0,
      style: {},
      attributes: {} as Record<string, string>,
      setAttribute(name: string, value: string) {
        c.attributes[name] = value;
      },
      getContext: () => c.context,
      remove() {
        for (const box of boxes) box.children = box.children.filter((x) => x !== c);
      },
    } as unknown as FakeCanvas;
    const fake = fakeContext(c);
    c.context = fake.ctx;
    c.calls = fake.calls;
    onCanvas(c);
    return c;
  }

  vi.stubGlobal("document", { createElement: canvas, fonts: listeners(fonts) });
  vi.stubGlobal("requestAnimationFrame", (f: () => void) => {
    frames.set(++lastFrame, f);
    return lastFrame;
  });
  vi.stubGlobal("cancelAnimationFrame", (id: number) => void frames.delete(id));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      callback: () => void;
      constructor(callback: () => void) {
        this.callback = callback;
      }
      observe(target: object) {
        observers.set(this, { target, callback: this.callback });
      }
      disconnect() {
        observers.delete(this);
      }
    },
  );
  vi.stubGlobal("matchMedia", () => listeners(ratio));
  vi.stubGlobal("devicePixelRatio", 1);

  return {
    container(width = 320, height = 180): FakeContainer & HTMLElement {
      const box: FakeContainer = {
        clientWidth: width,
        clientHeight: height,
        children: [],
        appendChild(child) {
          box.children.push(child);
        },
      };
      boxes.push(box);
      return box as FakeContainer & HTMLElement;
    },
    /** Lets a test change every canvas before the chart sees it. */
    onCanvas(f: (c: FakeCanvas) => void) {
      onCanvas = f;
    },
    pendingFrames: () => frames.size,
    tick() {
      const due = [...frames.values()];
      frames.clear();
      due.forEach((f) => f());
    },
    resize(box: FakeContainer, width: number, height: number) {
      box.clientWidth = width;
      // a test may compute clientHeight itself
      if (Object.getOwnPropertyDescriptor(box, "clientHeight")?.writable) box.clientHeight = height;
      for (const o of observers.values()) if (o.target === box) o.callback();
    },
    ratioChanged(value: number) {
      vi.stubGlobal("devicePixelRatio", value);
      [...ratio].forEach((f) => f());
    },
    fontsLoaded: () => [...fonts].forEach((f) => f()),
    listenerCount: () => observers.size + ratio.size + fonts.size,
  };
}
