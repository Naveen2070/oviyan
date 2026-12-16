// The legend on the page: a wrapper around the chart's canvas holding a scroll box, which shows the
// legend's own canvas, between two arrow buttons when it does not all fit. With toggling on, one
// transparent button lies over each entry of the canvas.
import type { LegendBox, LegendRect } from "./bridge.ts";
import type { Legend } from "./options.ts";
import { draw } from "./player.ts";
import type { DisplayList } from "./reader.ts";

export interface LegendFrame {
  box: LegendBox;
  list: DisplayList;
  settings: Legend;
  /** Names the canvas, one entry per item. */
  labels: string[];
  /** The chart's whole size in CSS pixels. */
  width: number;
  height: number;
  dpr: number;
  fontFamily: string;
  /** One cell per item, in the legend canvas's own pixels. */
  rects: LegendRect[];
  visible: boolean[];
  /** Toggling is on: there is one button per cell. */
  toggle: boolean;
  /** A click, Enter or Space on item `index`; `solo` when a modifier was held. */
  onToggle: (index: number, solo: boolean) => void;
}

function element<K extends "div" | "canvas" | "button">(
  tag: K,
  style: Partial<CSSStyleDeclaration>,
): HTMLElementTagNameMap[K] {
  const made = document.createElement(tag);
  Object.assign(made.style, style);
  return made;
}

/** The widest and tallest canvas browsers draw, in device pixels; a larger one stays blank. */
const CANVAS_LIMIT = 32_767;

const ARROW_STYLE: Partial<CSSStyleDeclaration> = {
  flex: "none",
  padding: "0",
  border: "0",
  background: "transparent",
  color: "#4A5568",
  font: "10px/1 sans-serif",
  cursor: "pointer",
};

const ENTRY_STYLE: Partial<CSSStyleDeclaration> = {
  position: "absolute",
  padding: "0",
  margin: "0",
  border: "0",
  background: "transparent",
  cursor: "pointer",
  font: "inherit",
};

/** Shift, Alt or Meta, or Ctrl off the Mac (where it opens a menu), asks to show only this series. */
function solo({ shiftKey, altKey, metaKey, ctrlKey }: MouseEvent | KeyboardEvent): boolean {
  const mac = (globalThis.navigator?.platform ?? "").startsWith("Mac");
  return !!(shiftKey || altKey || metaKey || (ctrlKey && !mac));
}

export class LegendView {
  #chart: HTMLCanvasElement;
  #wrapper = element("div", { display: "flex" });
  #group = element("div", { display: "flex", flex: "none" });
  #view = element("div", { flex: "none", overflow: "auto", scrollbarWidth: "none" });
  /** Holds the canvas and the entry buttons, which are placed against its corner. */
  #content = element("div", { position: "relative" });
  #canvas = element("canvas", { display: "block" });
  /** The entry buttons, reused between frames, each with its click and keydown listeners. */
  #entries: { button: HTMLButtonElement; click: (event: MouseEvent) => void; key: (event: KeyboardEvent) => void }[] = [];
  #onToggle: LegendFrame["onToggle"] = () => {};
  #toggling = false;
  #context: CanvasRenderingContext2D | null;
  /** Back and forward; in the page only while something does not fit. */
  #arrows = [element("button", ARROW_STYLE), element("button", ARROW_STYLE)];
  #clicks = [() => this.#scroll(-1), () => this.#scroll(1)];
  #arrowsShown = false;
  /** The box of the last frame, and whether it scrolls sideways. */
  #box: LegendBox | undefined;
  #sideways = false;
  /** What the scroll position belongs to. */
  #shown = "";

  /** Takes `chart`'s place in the page and holds it. */
  constructor(chart: HTMLCanvasElement) {
    this.#chart = chart;
    this.#group.setAttribute("role", "group");
    this.#group.setAttribute("aria-label", "legend");
    this.#view.tabIndex = 0; // so the keyboard can scroll it
    this.#view.addEventListener("scroll", this.#update);
    this.#view.addEventListener("wheel", this.#wheel, { passive: false });
    this.#arrows.forEach((arrow, i) => {
      arrow.type = "button";
      arrow.addEventListener("click", this.#clicks[i]);
    });
    this.#canvas.setAttribute("role", "img");
    this.#context = this.#canvas.getContext("2d");
    this.#content.appendChild(this.#canvas);
    this.#view.appendChild(this.#content);
    this.#group.appendChild(this.#view);
    chart.replaceWith(this.#wrapper);
    this.#wrapper.appendChild(chart);
  }

  show({ box, list, settings, labels, width, height, dpr, fontFamily, rects, visible, toggle, onToggle }: LegendFrame): void {
    this.#onToggle = onToggle;
    const position = settings.position ?? "bottom";
    const sideways = position === "bottom" && settings.layout === "line";
    this.#box = box;
    this.#sideways = sideways;
    Object.assign(this.#wrapper.style, {
      flexDirection: position === "bottom" ? "column" : "row",
      width: `${width}px`,
      height: `${height}px`,
    });
    // elements move only when they must: moving one loses its keyboard focus and scroll position
    const parts = position === "left" ? [this.#group, this.#chart] : [this.#chart, this.#group];
    if (this.#wrapper.children[0] !== parts[0] || this.#wrapper.children.length < 2) {
      parts.forEach((part) => this.#wrapper.appendChild(part));
    }
    Object.assign(this.#group.style, {
      flexDirection: sideways ? "row" : "column",
      width: `${box.width}px`,
      height: `${box.height}px`,
    });
    const overflows = sideways ? box.contentWidth > box.viewWidth : box.contentHeight > box.viewHeight;
    // a swipe or wheel that reaches an end stays there; without overflow the page must still move
    Object.assign(this.#view.style, {
      width: `${box.viewWidth}px`,
      height: `${box.viewHeight}px`,
      overscrollBehaviorX: overflows && sideways ? "contain" : "auto",
      overscrollBehaviorY: overflows && !sideways ? "contain" : "auto",
    });

    const [back, next] = this.#arrows;
    const names = sideways ? ["left", "right"] : ["up", "down"];
    const signs = sideways ? ["◀", "▶"] : ["▲", "▼"];
    this.#arrows.forEach((arrow, i) => {
      arrow.setAttribute("aria-label", `Scroll legend ${names[i]}`);
      arrow.textContent = signs[i];
      Object.assign(arrow.style, sideways ? { width: "20px", height: "100%" } : { width: "100%", height: "20px" });
    });
    // around the scroll box, which stays where it is
    if (overflows !== this.#arrowsShown) {
      this.#arrowsShown = overflows;
      if (overflows) {
        this.#group.insertBefore(back, this.#view);
        this.#group.appendChild(next);
      } else {
        back.remove();
        next.remove();
      }
    }

    // a long line at a high pixel ratio is drawn less sharply rather than not at all
    const scale = Math.min(dpr, CANVAS_LIMIT / box.contentWidth, CANVAS_LIMIT / box.contentHeight);
    const deviceWidth = Math.round(box.contentWidth * scale);
    const deviceHeight = Math.round(box.contentHeight * scale);
    if (this.#canvas.width !== deviceWidth || this.#canvas.height !== deviceHeight) {
      this.#canvas.width = deviceWidth;
      this.#canvas.height = deviceHeight;
    }
    this.#canvas.style.width = `${deviceWidth / scale}px`;
    this.#canvas.style.height = `${deviceHeight / scale}px`;
    this.#canvas.setAttribute("aria-label", labels.join(", "));
    Object.assign(this.#content.style, { width: `${box.contentWidth}px`, height: `${box.contentHeight}px` });
    this.#entryButtons(toggle ? rects : [], visible, labels);
    if (this.#context) draw(this.#context, list, scale, fontFamily);

    const shown = `${position} ${sideways} ${labels.length}`;
    if (shown !== this.#shown) {
      this.#shown = shown;
      this.#view.scrollTop = 0;
      this.#view.scrollLeft = 0;
    }
    this.#update();
  }

  /** One button per cell while toggling is on; the last shown entry is marked disabled, not removed. */
  #entryButtons(rects: LegendRect[], visible: boolean[], labels: string[]): void {
    const on = rects.length > 0;
    // the canvas says nothing the buttons do not, so a screen reader reads each entry once
    if (on || this.#toggling) this.#canvas.setAttribute("aria-hidden", String(on));
    this.#toggling = on;
    while (this.#entries.length > rects.length) {
      const { button, click, key } = this.#entries.pop()!;
      button.removeEventListener("click", click);
      button.removeEventListener("keydown", key);
      button.remove();
    }
    while (this.#entries.length < rects.length) {
      const button = element("button", ENTRY_STYLE);
      button.type = "button";
      const toggle = (event: MouseEvent | KeyboardEvent): void => {
        const index = this.#entries.findIndex((entry) => entry.button === button);
        if (index >= 0) this.#onToggle(index, solo(event));
      };
      // Enter is taken on keydown, with no click after it: Firefox gives the click Enter makes no
      // Shift, Alt, Ctrl or Meta, so a click alone could not tell "show only this series".
      const key = (event: KeyboardEvent): void => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        toggle(event);
      };
      button.addEventListener("click", toggle);
      button.addEventListener("keydown", key);
      this.#content.appendChild(button);
      this.#entries.push({ button, click: toggle, key });
    }
    const last = visible.filter(Boolean).length === 1 ? visible.indexOf(true) : -1;
    this.#entries.forEach(({ button }, i) => {
      const { x, y, width, height } = rects[i]!;
      Object.assign(button.style, { left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px` });
      button.setAttribute("aria-label", labels[i] ?? "");
      button.setAttribute("aria-pressed", String(visible[i] !== false));
      button.setAttribute("aria-disabled", String(i === last));
    });
  }

  /** Puts the chart's canvas back and removes everything this added. */
  remove(): void {
    this.#view.removeEventListener("scroll", this.#update);
    this.#view.removeEventListener("wheel", this.#wheel);
    this.#arrows.forEach((arrow, i) => arrow.removeEventListener("click", this.#clicks[i]));
    this.#entryButtons([], [], []);
    this.#wrapper.replaceWith(this.#chart);
  }

  #scroll(direction: number): void {
    const box = this.#box;
    if (!box) return;
    const by = this.#sideways ? { left: direction * 0.8 * box.viewWidth } : { top: direction * box.viewHeight };
    this.#view.scrollBy({ ...by, behavior: "smooth" });
  }

  /** A mouse wheel turns up and down only: on a line it scrolls sideways, until an end. */
  #wheel = (event: WheelEvent): void => {
    const box = this.#box;
    const { deltaX, deltaY, deltaMode, shiftKey, ctrlKey } = event;
    // sideways gestures, shift and zooming are the browser's own
    if (!box || shiftKey || ctrlKey || Math.abs(deltaX) >= Math.abs(deltaY)) return;
    if (!this.#sideways) {
      // a column scrolls natively, but at its end Firefox and WebKit hand the wheel to the page despite `overscroll-behavior: contain`
      const { scrollTop, clientHeight, scrollHeight } = this.#view;
      if (scrollHeight > clientHeight && (deltaY < 0 ? scrollTop <= 0 : scrollTop >= scrollHeight - clientHeight - 1)) {
        event.preventDefault();
      }
      return;
    }
    const at = this.#view.scrollLeft;
    // at an end the page scrolls instead
    if (deltaY < 0 ? at <= 0 : at >= box.contentWidth - box.viewWidth - 1) return;
    event.preventDefault();
    this.#view.scrollLeft = at + deltaY * (deltaMode ? 16 : 1); // 16 px to a line
  };

  /** Disables the arrow with nothing more in its direction. */
  #update = (): void => {
    const box = this.#box;
    if (!box) return;
    const at = this.#sideways ? this.#view.scrollLeft : this.#view.scrollTop;
    const end = this.#sideways ? box.contentWidth - box.viewWidth : box.contentHeight - box.viewHeight;
    // a pixel of slack: scroll positions are fractional at some pixel ratios
    [at <= 0, at >= end - 1].forEach((done, i) => {
      const arrow = this.#arrows[i];
      // not `disabled`, which would drop the keyboard focus of the arrow just used
      arrow.setAttribute("aria-disabled", String(done));
      arrow.style.opacity = done ? "0.3" : "1";
      arrow.style.cursor = done ? "default" : "pointer";
    });
  };
}
