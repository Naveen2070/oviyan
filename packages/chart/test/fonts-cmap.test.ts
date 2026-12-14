// Checks the pinned test fonts (e2e/fixtures/noto-*.ttf) by reading their cmap tables, so a missing
// glyph cannot hide behind a system fallback font: every codepoint of every non-Latin fixture must
// be mapped by one of the pinned files. A missing-glyph box is ink, so a pixel test cannot see it.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const fixtures = new URL("../e2e/fixtures/", import.meta.url);
const manifest = JSON.parse(
  readFileSync(new URL("noto-fonts.json", fixtures), "utf8"),
) as {
  exempt: number[];
  fonts: { file: string; package: string; codepoints: number[] }[];
};
const rows = readFileSync(
  new URL(
    "../../../crates/oviyan-core/tests/fixtures/non-latin.txt",
    import.meta.url,
  ),
  "utf8",
)
  .split("\n")
  .filter(Boolean)
  .map((line) => line.split("\t") as [string, string]);

/** The codepoints a TrueType file maps to a glyph other than .notdef (cmap formats 4 and 12). */
export function mapped(buf: Buffer): { cps: Set<number>; formats: number[] } {
  const tables = new Map<string, number>();
  for (let i = 0; i < buf.readUInt16BE(4); i++) {
    const at = 12 + 16 * i;
    tables.set(buf.toString("latin1", at, at + 4), buf.readUInt32BE(at + 8));
  }
  const cmap = tables.get("cmap");
  if (cmap === undefined) throw new Error("no cmap table");
  const cps = new Set<number>();
  const formats: number[] = [];
  for (let i = 0; i < buf.readUInt16BE(cmap + 2); i++) {
    const sub = cmap + buf.readUInt32BE(cmap + 4 + 8 * i + 4);
    const format = buf.readUInt16BE(sub);
    if (format === 4) {
      const segs = buf.readUInt16BE(sub + 6) / 2;
      const ends = sub + 14;
      const starts = ends + 2 * segs + 2;
      const deltas = starts + 2 * segs;
      const offsets = deltas + 2 * segs;
      for (let s = 0; s < segs; s++) {
        const [end, start, delta, off] = [ends, starts, deltas, offsets].map(
          (p) => buf.readUInt16BE(p + 2 * s),
        );
        for (let c = start; c <= end && c < 0xffff; c++) {
          const glyph =
            off === 0
              ? (c + delta) & 0xffff
              : buf.readUInt16BE(offsets + 2 * s + off + 2 * (c - start));
          if (glyph !== 0 && (off === 0 || (glyph + delta) & 0xffff))
            cps.add(c);
        }
      }
    } else if (format === 12) {
      for (let g = 0; g < buf.readUInt32BE(sub + 12); g++) {
        const at = sub + 16 + 12 * g;
        const [start, end, first] = [0, 4, 8].map((o) =>
          buf.readUInt32BE(at + o),
        );
        for (let c = start; c <= end; c++)
          if (first + (c - start) !== 0) cps.add(c);
      }
    } else continue;
    formats.push(format);
  }
  return { cps, formats };
}

const maps = new Map(
  manifest.fonts.map((f) => [
    f.file,
    mapped(readFileSync(new URL(f.file, fixtures))),
  ]),
);
const union = new Set([...maps.values()].flatMap((m) => [...m.cps]));

describe("pinned fonts", () => {
  it("each file maps the codepoints the manifest lists for it", () => {
    for (const f of manifest.fonts) {
      const m = maps.get(f.file)!;
      expect(
        f.codepoints.filter((c) => !m.cps.has(c)),
        f.file,
      ).toEqual([]);
    }
  });

  it("every codepoint of every fixture is mapped by some pinned file", () => {
    for (const [name, text] of rows) {
      const missing = [...text]
        .map((c) => c.codePointAt(0)!)
        .filter((c) => !manifest.exempt.includes(c) && !union.has(c));
      expect(
        missing.map((c) => c.toString(16)),
        name,
      ).toEqual([]);
    }
  });

  it("the reader can tell a missing glyph: a character that was not subset is unmapped", () => {
    expect(union.has(0x4e2d)).toBe(false); // 中, not in any fixture
    expect(union.has(0x1f600)).toBe(false); // an emoji that is not in any fixture
    expect(union.has(0x0ba4)).toBe(true); // த
  });

  it("reads both cmap formats", () => {
    const formats = new Set([...maps.values()].flatMap((m) => m.formats));
    expect(formats.has(4)).toBe(true);
    expect(formats.has(12)).toBe(true);
  });

  it("every package has its licence file and is open font licence", () => {
    for (const pkg of new Set(
      manifest.fonts.map((f) =>
        f.package.replace(/^@fontsource\//, "").replace(/@.*/, ""),
      ),
    )) {
      const text = readFileSync(
        new URL(`${pkg}-LICENSE.txt`, fixtures),
        "utf8",
      );
      expect(text, pkg).toMatch(/SIL OPEN FONT LICENSE/i);
    }
  });
});
