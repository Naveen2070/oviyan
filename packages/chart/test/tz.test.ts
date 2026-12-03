import { afterEach, expect, it, vi } from "vitest";
import { isZone, offsetFor } from "../src/tz.ts";

const H = 3_600_000;
const NY_SPRING = Date.UTC(2026, 2, 8, 7, 0, 0); // 02:00 EST becomes 03:00 EDT
const NY_FALL = Date.UTC(2026, 10, 1, 6, 0, 0); // 02:00 EDT becomes 01:00 EST

afterEach(() => vi.restoreAllMocks());

it("flips New York's offset exactly at the spring-forward second", () => {
  const ny = offsetFor("America/New_York");
  expect(ny(NY_SPRING - 1000)).toBe(-5 * H);
  expect(ny(NY_SPRING - 1)).toBe(-5 * H);
  expect(ny(NY_SPRING)).toBe(-4 * H);
});

it("flips New York's offset exactly at the fall-back second", () => {
  const ny = offsetFor("America/New_York");
  expect(ny(NY_FALL - 1000)).toBe(-4 * H);
  expect(ny(NY_FALL)).toBe(-5 * H);
});

it("keeps half-hour and 45-minute zones exact", () => {
  const jan = Date.UTC(2026, 0, 1);
  expect(offsetFor("Asia/Kolkata")(jan)).toBe(5.5 * H);
  expect(offsetFor("Asia/Kathmandu")(jan)).toBe(5.75 * H);
  expect(offsetFor("UTC")(123456789)).toBe(0);
});

it("handles fractional and negative instants", () => {
  const ist = offsetFor("Asia/Kolkata");
  expect(ist(Date.UTC(2026, 0, 1) + 0.7)).toBe(5.5 * H);
  expect(ist(-1000)).toBe(5.5 * H);
});

it("answers NaN, never throws, for non-finite or out-of-range instants", () => {
  const utc = offsetFor("UTC");
  // before year 100 Date.UTC would read the year as 19xx, so those are refused too
  for (const bad of [NaN, Infinity, -Infinity, 1e300, -6e13, -8.64e15]) expect(utc(bad)).toBeNaN();
});

it("knows which names are zones", () => {
  expect(isZone("Europe/London")).toBe(true);
  expect(isZone("Mars/Olympus")).toBe(false);
  expect(isZone("")).toBe(false);
  expect(isZone("local")).toBe(true);
});

it('"local" follows the viewer\'s zone', () => {
  const when = Date.UTC(2026, 6, 1);
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  expect(offsetFor("local")(when)).toBe(offsetFor(zone)(when));
});

it('"local" falls back to UTC when the zone cannot be resolved', () => {
  vi.spyOn(Intl.DateTimeFormat.prototype, "resolvedOptions").mockReturnValue({ timeZone: "" } as never);
  expect(offsetFor("local")(Date.UTC(2026, 6, 1))).toBe(0);
  expect(isZone("local")).toBe(true); // the check must not reject it either
});

it("forgets only the oldest quarter of its cached offsets when full", () => {
  const parts = vi.spyOn(Intl.DateTimeFormat.prototype, "formatToParts");
  const utc = offsetFor("UTC");
  const t = (i: number) => Date.UTC(2026, 0, 1) + i * 1000;
  for (let i = 0; i <= 512; i++) utc(t(i)); // 513 distinct seconds: the 513th finds the cache full
  const asked = parts.mock.calls.length;
  utc(t(500)); // recent: still cached
  expect(parts.mock.calls.length).toBe(asked);
  utc(t(0)); // the oldest: evicted
  expect(parts.mock.calls.length).toBe(asked + 1);
});
