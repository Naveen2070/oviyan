// errors.ts is hand-written; the table in docs/web-api.md is the reference.
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { errorMessage, ERRORS } from "../src/errors.ts";

const doc = readFileSync(new URL("../../../docs/web-api.md", import.meta.url), "utf8");
// cells may be padded: the markdown formatter aligns the columns
const rows = [...doc.matchAll(/^\| +(\d+) +\| +`(\w+)` +\|/gm)].map((m) => [m[2], Number(m[1])] as const);

it("matches the documented table", () => {
  expect(rows.length).toBe(27);
  expect(ERRORS).toEqual(Object.fromEntries(rows));
});

it("names the error in its message", () => {
  for (const [name, code] of rows) expect(errorMessage(code)).toMatch(new RegExp(`^${name}: \\S`));
  expect(errorMessage(999)).toContain("999");
});

it("has PieMix as code 24", () => {
  expect(ERRORS.PieMix).toBe(24);
});

it("has BarXMismatch as code 21", () => {
  expect(ERRORS.BarXMismatch).toBe(21);
  expect(errorMessage(21)).toBe("BarXMismatch: bar series of one chart must share one x");
  expect(errorMessage(16)).toMatch(/reserved/);
});
