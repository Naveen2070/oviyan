// Draws every non-Latin fixture with the pinned Noto subsets only and reports, per row, how many
// pixels are not blank. Which codepoints the fonts map is checked by test/fonts-cmap.test.ts; this
// page shows the fonts load and shape, and a row is drawn from its whole text, not a legend-cut name.
/// <reference types="vite/client" />
import manifest from "./fixtures/noto-fonts.json";
import rowsText from "../../../crates/oviyan-core/tests/fixtures/non-latin.txt?raw";

const urls = import.meta.glob("./fixtures/noto-*.ttf", {
  query: "?url",
  import: "default",
}) as Record<string, () => Promise<string>>;

const FAMILY = "OviyanNoto";
const range = (cps: number[]) =>
  cps.map((c) => `U+${c.toString(16)}`).join(",");
for (const f of manifest.fonts) {
  const url = await urls[`./fixtures/${f.file}`]();
  document.fonts.add(
    await new FontFace(FAMILY, `url(${url})`, {
      unicodeRange: range(f.codepoints),
    }).load(),
  );
}

const rows = rowsText
  .split("\n")
  .filter(Boolean)
  .map((l) => l.split("\t") as [string, string]);
const [W, H] = [320, 40];
const canvas = document.getElementById("rows") as HTMLCanvasElement;
const dpr = window.devicePixelRatio;
canvas.width = W * dpr;
canvas.height = H * rows.length * dpr;
canvas.style.width = `${W}px`;
canvas.style.height = `${H * rows.length}px`;
const ctx = canvas.getContext("2d")!;
ctx.scale(dpr, dpr);
ctx.font = `24px ${FAMILY}`;
ctx.textBaseline = "middle";
ctx.fillStyle = "#000";
rows.forEach(([, text], i) => ctx.fillText(text, 8, H * i + H / 2));

const ink: Record<string, number> = {};
rows.forEach(([name], i) => {
  const data = ctx.getImageData(0, H * i * dpr, W * dpr, H * dpr).data;
  let n = 0;
  for (let p = 3; p < data.length; p += 4) if (data[p] > 0) n++;
  ink[name] = n / (dpr * dpr);
});
(window as unknown as { __ink: Record<string, number> }).__ink = ink;
(window as unknown as { __ready: boolean }).__ready = true;
