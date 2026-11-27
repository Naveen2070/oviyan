// Draws a golden display list so pixel.spec.ts can probe it.
/// <reference types="vite/client" />
import listUrl from "../../../crates/oviyan-core/tests/golden/line_basic.bin?url";
import { draw } from "../src/player.ts";
import { decode } from "../src/reader.ts";
import fontUrl from "./fixtures/inter-latin-400-normal.woff2?url";

const face = new FontFace("OviyanTest", `url(${fontUrl})`);
document.fonts.add(await face.load());

const response = await fetch(listUrl);
const list = decode(new Uint8Array(await response.arrayBuffer()));

const canvas = document.getElementById("chart") as HTMLCanvasElement;
const dpr = window.devicePixelRatio;
canvas.width = Math.round(list.header.width * dpr);
canvas.height = Math.round(list.header.height * dpr);
canvas.style.width = `${canvas.width / dpr}px`;
canvas.style.height = `${canvas.height / dpr}px`;
draw(canvas.getContext("2d")!, list, dpr, "OviyanTest");
(window as unknown as { __ready: boolean }).__ready = true;
