import { describe, expect, it } from "vitest";
import type { View } from "../src/bridge.ts";
import {
  boxWindow, keyAction, MIN_BOX, panBy, pinchWindow, pixelToX, wheelFactor, zoomAround,
} from "../src/interact/gesture.ts";

const view: View = {
  plot: { left: 40, top: 8, width: 200, height: 100 },
  x: { min: 10, max: 30 },
  y: [{ min: 0, max: 5 }],
};
const close = (a: number, b: number, tol = 1e-9) =>
  expect(Math.abs(a - b)).toBeLessThanOrEqual(tol * Math.max(1, Math.abs(a), Math.abs(b)));

/** A deterministic spread of windows, anchors and factors. */
const cases = Array.from({ length: 200 }, (_, i) => {
  const min = ((i * 37) % 101) - 50;
  const width = 0.5 + ((i * 53) % 97);
  return { win: { min, max: min + width }, anchor: min + (((i * 29) % 100) / 99) * width, factor: 0.2 + ((i * 17) % 59) / 10 };
});

describe("pixelToX", () => {
  it("maps the plot edges to the domain ends", () => {
    expect(pixelToX(view, 40)).toBe(10);
    expect(pixelToX(view, 240)).toBe(30);
    expect(pixelToX(view, 140)).toBe(20);
  });
});

describe("zoomAround", () => {
  it("keeps the anchor at the same fraction and scales the width", () => {
    for (const { win, anchor, factor } of cases) {
      const out = zoomAround(win, anchor, factor);
      const f = (anchor - win.min) / (win.max - win.min);
      close((anchor - out.min) / (out.max - out.min), f, 1e-7);
      close(out.max - out.min, (win.max - win.min) / factor);
    }
  });
  it("is the identity at factor 1", () => {
    const out = zoomAround({ min: 3, max: 9 }, 5, 1);
    close(out.min, 3);
    close(out.max, 9);
  });
});

describe("panBy", () => {
  it("keeps the width and moves against the drag", () => {
    expect(panBy({ min: 10, max: 30 }, 50, 200)).toEqual({ min: 5, max: 25 }); // a quarter of the plot to the right
    expect(panBy({ min: 10, max: 30 }, -100, 200)).toEqual({ min: 20, max: 40 });
  });
});

describe("boxWindow", () => {
  it("is null under the minimum and orders and clips its ends", () => {
    expect(boxWindow(view, 100, 100 + MIN_BOX - 1)).toBeNull();
    expect(boxWindow(view, 140, 100)).toEqual({ min: 16, max: 20 });
    expect(boxWindow(view, 0, 400)).toEqual({ min: 10, max: 30 });
    expect(boxWindow(view, 100, 100 + MIN_BOX)).not.toBeNull();
  });
});

describe("wheelFactor", () => {
  it("zooms in for a negative delta, by line and page units too", () => {
    expect(wheelFactor({ deltaY: -100, deltaMode: 0 }, 100)).toBeGreaterThan(1.15);
    expect(wheelFactor({ deltaY: 100, deltaMode: 0 }, 100)).toBeLessThan(0.87);
    close(wheelFactor({ deltaY: -1, deltaMode: 1 }, 100), wheelFactor({ deltaY: -16, deltaMode: 0 }, 100));
    close(wheelFactor({ deltaY: -1, deltaMode: 2 }, 100), wheelFactor({ deltaY: -100, deltaMode: 0 }, 100));
    expect(wheelFactor({ deltaY: 0, deltaMode: 0 }, 100)).toBe(1);
  });
});

describe("pinchWindow", () => {
  it("is a zoom around the point when the fingers stay put", () => {
    for (const { win, factor } of cases) {
      const a = pinchWindow(win, 0.4, 0.4, factor);
      const b = zoomAround(win, win.min + 0.4 * (win.max - win.min), factor);
      close(a.min, b.min, 1e-7);
      close(a.max, b.max, 1e-7);
    }
  });
  it("moves the point under the fingers to where they went", () => {
    const out = pinchWindow({ min: 0, max: 100 }, 0.5, 0.25, 2);
    close(out.min + 0.25 * (out.max - out.min), 50); // data 50 is now at a quarter
  });
});

describe("keyAction", () => {
  const win = { min: 0, max: 100 };
  it("pans a tenth, zooms by 1.25 around the centre, and resets", () => {
    expect(keyAction("ArrowRight", win)).toEqual({ op: "pan", to: { min: 10, max: 110 } });
    expect(keyAction("ArrowLeft", win)).toEqual({ op: "pan", to: { min: -10, max: 90 } });
    const zin = keyAction("+", win) as { to: { min: number; max: number } };
    close(zin.to.max - zin.to.min, 80);
    close((zin.to.min + zin.to.max) / 2, 50);
    const zout = keyAction("-", win) as { to: { min: number; max: number } };
    close(zout.to.max - zout.to.min, 125);
    expect(keyAction("Home", win)).toEqual({ op: "reset" });
    expect(keyAction("0", win)).toEqual({ op: "reset" });
    expect(keyAction("a", win)).toBeNull();
  });
});
