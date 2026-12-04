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

/** An element of the fake page; `calls`, `context` and the size matter for canvases only. */
export interface FakeElement {
  tag: string;
  width: number;
  height: number;
  style: Record<string, string>;
  attributes: Record<string, string>;
  calls: Call[];
  context: CanvasRenderingContext2D;
  children: FakeElement[];
  parent: FakeElement | null;
  textContent: string;
  type: string;
  disabled: boolean;
  tabIndex: number;
  scrollTop: number;
  scrollLeft: number;
  listeners: Record<string, Set<(event?: unknown) => void>>;
  /** The options each listener type was added with, last one wins. */
  listenerOptions: Record<string, unknown>;
  /** What getBoundingClientRect reports; tests set it. */
  rect: { left: number; top: number; width: number; height: number };
  /** Pointer ids captured through setPointerCapture. */
  captured: Set<number>;
  getBoundingClientRect(): { left: number; top: number; width: number; height: number; right: number; bottom: number };
  setPointerCapture(id: number): void;
  releasePointerCapture(id: number): void;
  focus(): void;
  setAttribute(name: string, value: string): void;
  getContext(): CanvasRenderingContext2D;
  appendChild(child: FakeElement): void;
  append(...children: FakeElement[]): void;
  replaceChildren(...children: FakeElement[]): void;
  className: string;
  insertBefore(child: FakeElement, before: FakeElement): void;
  replaceWith(other: FakeElement): void;
  remove(): void;
  addEventListener(type: string, listener: (event?: unknown) => void, options?: unknown): void;
  removeEventListener(type: string, listener: (event?: unknown) => void): void;
  /** Runs the listeners of `type` with `event`. */
  fire(type: string, event?: unknown): void;
  scrollBy(by: { top?: number; left?: number }): void;
}

export interface FakeContainer extends FakeElement {
  clientWidth: number;
  clientHeight: number;
  clientLeft: number;
  clientTop: number;
}

/** Every element below `root`, depth first. */
export const descendants = (root: FakeElement): FakeElement[] =>
  root.children.flatMap((c) => [c, ...descendants(c)]);

/** The chart's own canvas: the one outside the legend. */
export function canvasOf(box: FakeElement): FakeElement {
  const find = (e: FakeElement): FakeElement | undefined => {
    if (e.attributes["aria-label"] === "legend") return undefined;
    if (e.tag === "canvas") return e;
    return e.children.map(find).find(Boolean);
  };
  const found = find(box);
  if (!found) throw new Error("no chart canvas");
  return found;
}

/** Stubs the browser globals `createChart` uses. Frames run only when `tick` is called. */
export function fakeDom() {
  const frames = new Map<number, () => void>();
  let lastFrame = 0;
  const observers = new Map<object, { target: object; callback: () => void }>();
  const ratio = new Set<() => void>();
  const fonts = new Set<() => void>();
  let onCanvas = (_: FakeElement) => {};

  const listeners = (set: Set<() => void>) => ({
    addEventListener: (_: string, f: () => void) => void set.add(f),
    removeEventListener: (_: string, f: () => void) => void set.delete(f),
  });

  /** Takes `child` out of its parent, as moving it in a real page would. */
  function detach(child: FakeElement) {
    const siblings = child.parent?.children;
    siblings?.splice(siblings.indexOf(child), 1);
    child.parent = null;
  }

  function element(tag: string): FakeElement {
    const e = {
      tag,
      width: 0,
      height: 0,
      style: {},
      attributes: {} as Record<string, string>,
      children: [],
      parent: null,
      textContent: "",
      type: "",
      disabled: false,
      tabIndex: -1,
      scrollTop: 0,
      scrollLeft: 0,
      listeners: {},
      listenerOptions: {},
      rect: { left: 0, top: 0, width: 0, height: 0 },
      captured: new Set<number>(),
      getBoundingClientRect() {
        const r = e.rect;
        return { ...r, right: r.left + r.width, bottom: r.top + r.height };
      },
      setPointerCapture(id: number) {
        e.captured.add(id);
      },
      releasePointerCapture(id: number) {
        e.captured.delete(id);
      },
      focus() {
        e.fire("focus");
      },
      setAttribute(name: string, value: string) {
        e.attributes[name] = value;
      },
      getContext: () => e.context,
      appendChild(child: FakeElement) {
        detach(child);
        e.children.push(child);
        child.parent = e;
      },
      append(...children: FakeElement[]) {
        children.forEach((c) => e.appendChild(c));
      },
      replaceChildren(...children: FakeElement[]) {
        [...e.children].forEach((c) => c.remove());
        e.append(...children);
      },
      className: "",
      insertBefore(child: FakeElement, before: FakeElement) {
        detach(child);
        e.children.splice(e.children.indexOf(before), 0, child);
        child.parent = e;
      },
      replaceWith(other: FakeElement) {
        const parent = e.parent;
        if (!parent) return;
        detach(other);
        parent.children.splice(parent.children.indexOf(e), 1, other);
        [other.parent, e.parent] = [parent, null];
      },
      remove: () => detach(e),
      addEventListener(type: string, listener: (event?: unknown) => void, options?: unknown) {
        (e.listeners[type] ??= new Set()).add(listener);
        e.listenerOptions[type] = options;
      },
      removeEventListener(type: string, listener: (event?: unknown) => void) {
        e.listeners[type]?.delete(listener);
      },
      fire(type: string, event?: unknown) {
        [...(e.listeners[type] ?? [])].forEach((f) => f(event));
      },
      scrollBy({ top = 0, left = 0 }) {
        e.scrollTop += top;
        e.scrollLeft += left;
        e.fire("scroll");
      },
    } as unknown as FakeElement;
    if (tag === "canvas") {
      const fake = fakeContext(e);
      e.context = fake.ctx;
      e.calls = fake.calls;
      onCanvas(e);
    }
    return e;
  }

  vi.stubGlobal("document", { createElement: element, fonts: listeners(fonts) });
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
      const box = element("div") as FakeContainer;
      [box.clientWidth, box.clientHeight, box.clientLeft, box.clientTop] = [width, height, 0, 0];
      return box as FakeContainer & HTMLElement;
    },
    /** Lets a test change every canvas before the chart sees it. */
    onCanvas(f: (c: FakeElement) => void) {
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
