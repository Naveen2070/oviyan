import { expect, it, vi } from "vitest";
import { createMeasure } from "../src/measure.ts";
import { fakeContext } from "./doubles.ts";

it("measures with the current font family", () => {
  const { ctx, calls } = fakeContext();
  let family = "serif";
  const measure = createMeasure(ctx, () => family, vi.fn());
  expect(measure("abc", 12)).toBe(18);
  family = "Inter";
  measure("a", 10);
  expect(calls.filter((c) => c[0] === "set font").map((c) => c[1])).toEqual(["12px serif", "10px Inter"]);
});

it("returns NaN and reports a throwing measureText", () => {
  const { ctx } = fakeContext();
  ctx.measureText = () => {
    throw new Error("boom");
  };
  const onFail = vi.fn();
  expect(createMeasure(ctx, () => "serif", onFail)("a", 12)).toBeNaN();
  expect(onFail).toHaveBeenCalledTimes(1);
});
