// Rebuilds the pinned test fonts in packages/chart/e2e/fixtures/ (noto-*.ttf, noto-fonts.json and
// the licence files). Needs network: it downloads the pinned @fontsource packages with `npm pack`,
// and cuts each font to the codepoints of crates/oviyan-core/tests/fixtures/non-latin.txt (plus the
// ellipsis, digits and the characters of a unit) with subset-font. Run from the repo root:
//   node scripts/subset-fonts.mjs
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const require = createRequire(
  new URL("../packages/chart/package.json", import.meta.url),
);
const subsetFont = require("subset-font");

const out = new URL(
  "../packages/chart/e2e/fixtures/",
  import.meta.url,
).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const fixture = new URL(
  "../crates/oviyan-core/tests/fixtures/non-latin.txt",
  import.meta.url,
);

// pinned upstream packages (SIL Open Font License 1.1)
const PACKAGES = {
  latin: {
    pkg: "noto-sans",
    version: "5.3.1",
    file: (s) => `noto-sans-${s}-400-normal.woff2`,
  },
  tamil: {
    pkg: "noto-sans-tamil",
    version: "5.3.1",
    file: (s) => `noto-sans-tamil-${s}-400-normal.woff2`,
  },
  devanagari: {
    pkg: "noto-sans-devanagari",
    version: "5.3.2",
    file: (s) => `noto-sans-devanagari-${s}-400-normal.woff2`,
  },
  arabic: {
    pkg: "noto-sans-arabic",
    version: "5.3.1",
    file: (s) => `noto-sans-arabic-${s}-400-normal.woff2`,
  },
  hebrew: {
    pkg: "noto-sans-hebrew",
    version: "5.3.1",
    file: (s) => `noto-sans-hebrew-${s}-400-normal.woff2`,
  },
  thai: {
    pkg: "noto-sans-thai",
    version: "5.3.1",
    file: (s) => `noto-sans-thai-${s}-400-normal.woff2`,
  },
  cjk: {
    pkg: "noto-sans-sc",
    version: "5.3.2",
    file: (s) => `noto-sans-sc-${s.slice(1, -1)}-400-normal.woff2`,
  },
  emoji: {
    pkg: "noto-emoji",
    version: "5.3.3",
    file: (s) => `noto-emoji-${s.slice(1, -1)}-400-normal.woff2`,
  },
};

// not asked of any font: the zero width joiner and the variation selector are not drawn
const EXEMPT = new Set([0x200d, 0xfe0f]);

function group(cp) {
  if (cp >= 0x0b80 && cp <= 0x0bff) return "tamil";
  if (cp >= 0x0900 && cp <= 0x097f) return "devanagari";
  if (cp >= 0x0600 && cp <= 0x06ff) return "arabic";
  if (cp >= 0x0590 && cp <= 0x05ff) return "hebrew";
  if (cp >= 0x0e00 && cp <= 0x0e7f) return "thai";
  if (cp >= 0x4e00 && cp <= 0x9fff) return "cjk";
  if (cp >= 0x1f000) return "emoji";
  return "latin";
}

function parseRange(range) {
  return range.split(",").map((part) => {
    const [a, b] = part.replace(/U\+/gi, "").split("-");
    return [parseInt(a, 16), parseInt(b ?? a, 16)];
  });
}

const needed = new Set(
  [
    ...readFileSync(fixture, "utf8")
      .split("\n")
      .map((l) => l.split("\t")[1] ?? "")
      .join(""),
  ].map((c) => c.codePointAt(0)),
);
for (const c of "… ()0123456789AV") needed.add(c.codePointAt(0));
for (const cp of EXEMPT) needed.delete(cp);
needed.delete(0x0a);

const work = mkdtempSync(join(tmpdir(), "oviyan-fonts-"));
mkdirSync(out, { recursive: true });
const manifest = [];
try {
  const byGroup = {};
  for (const cp of needed) (byGroup[group(cp)] ??= []).push(cp);
  for (const [g, cps] of Object.entries(byGroup)) {
    const { pkg, version, file } = PACKAGES[g];
    const dir = join(work, pkg);
    mkdirSync(dir);
    execFileSync("npm", ["pack", `@fontsource/${pkg}@${version}`, "--silent"], {
      cwd: dir,
      shell: process.platform === "win32",
      stdio: "ignore",
    });
    execFileSync("tar", ["-xzf", `fontsource-${pkg}-${version}.tgz`], {
      cwd: dir,
    });
    const root = join(dir, "package");
    const slices = Object.entries(
      JSON.parse(readFileSync(join(root, "unicode.json"), "utf8")),
    ).map(([name, range]) => ({ name, ranges: parseRange(range) }));
    const bySlice = new Map();
    for (const cp of cps) {
      const slice = slices.find((s) =>
        s.ranges.some(([a, b]) => cp >= a && cp <= b),
      );
      if (!slice)
        throw new Error(`U+${cp.toString(16)} is in no slice of ${pkg}`);
      (
        bySlice.get(slice.name) ?? bySlice.set(slice.name, []).get(slice.name)
      ).push(cp);
    }
    for (const [name, list] of bySlice) {
      const src = readFileSync(join(root, "files", file(name)));
      const buf = await subsetFont(src, String.fromCodePoint(...list), {
        targetFormat: "sfnt",
      });
      const base = `noto-${g}${g === "cjk" || g === "emoji" || (g === "latin" && name !== "latin") ? `-${name.replace(/[^a-z0-9-]/g, "")}` : ""}.ttf`;
      writeFileSync(join(out, base), buf);
      list.sort((a, b) => a - b);
      manifest.push({
        file: base,
        package: `@fontsource/${pkg}@${version}`,
        codepoints: list,
        bytes: buf.length,
      });
    }
    copyFileSync(join(root, "LICENSE"), join(out, `${pkg}-LICENSE.txt`));
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
manifest.sort((a, b) => a.file.localeCompare(b.file));
writeFileSync(
  join(out, "noto-fonts.json"),
  JSON.stringify({ exempt: [...EXEMPT], fonts: manifest }, null, 2) + "\n",
);
const total = manifest.reduce((n, f) => n + f.bytes, 0);
console.log(
  manifest.map((f) => `${f.file} ${f.bytes} B`).join("\n"),
  `\ntotal ${total} B`,
);
if (total > 150 * 1024)
  throw new Error("the pinned fonts exceed the 150 KB budget");
