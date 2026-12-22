// Draws a golden display list so pixel.spec.ts can probe it. `?list=<name>` picks another golden
// (default line_basic); `?svg=1` also puts the exported `<name>.svg` of e2e/fixtures/ in the page,
// next to the canvas, drawn with the same pinned font.
/// <reference types="vite/client" />
import { draw } from "../src/player.ts";
import { decode } from "../src/reader.ts";
import fontUrl from "./fixtures/inter-latin-400-normal.woff2?url";

const lists = import.meta.glob(
  "../../../crates/oviyan-core/tests/golden/*.bin",
  { query: "?url", import: "default" },
) as Record<string, () => Promise<string>>;
const svgs = import.meta.glob("./fixtures/*.svg", {
  query: "?raw",
  import: "default",
}) as Record<string, () => Promise<string>>;

// `?list=` comes from the address bar: only call a loader the glob really holds
function load<T>(files: Record<string, () => Promise<T>>, key: string) {
  if (!Object.hasOwn(files, key)) throw new Error(`no fixture ${key}`);
  return files[key]();
}

const params = new URLSearchParams(location.search);
const name = params.get("list") ?? "line_basic";

const face = new FontFace("OviyanTest", `url(${fontUrl})`);
document.fonts.add(await face.load());

const listUrl = await load(
  lists,
  `../../../crates/oviyan-core/tests/golden/${name}.bin`,
);
const response = await fetch(listUrl);
const list = decode(new Uint8Array(await response.arrayBuffer()));

const canvas = document.getElementById("chart") as HTMLCanvasElement;
const dpr = window.devicePixelRatio;
canvas.width = Math.round(list.header.width * dpr);
canvas.height = Math.round(list.header.height * dpr);
canvas.style.width = `${canvas.width / dpr}px`;
canvas.style.height = `${canvas.height / dpr}px`;
draw(canvas.getContext("2d")!, list, dpr, "OviyanTest");

if (params.get("svg") === "1") {
  const holder = document.getElementById("svg") as HTMLElement;
  holder.innerHTML = await load(svgs, `./fixtures/${name}.svg`);
}
(window as unknown as { __ready: boolean }).__ready = true;
