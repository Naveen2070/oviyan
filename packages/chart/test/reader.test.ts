import { describe, expect, it } from "vitest";
import { dump, fmt2 } from "../src/dump.ts";
import { decode, DecodeError } from "../src/reader.ts";
import { goldenBytes } from "./goldens.ts";

const HEADER = 48;
const good = () => goldenBytes("line_basic");
const view = (b: Uint8Array) => new DataView(b.buffer, b.byteOffset, b.byteLength);
const word = (b: Uint8Array, i: number) => view(b).getUint32(4 * i, true);
const setWord = (b: Uint8Array, i: number, v: number) => view(b).setUint32(4 * i, v, true);
/** Byte offsets of the float, int and text sections. */
function sections(b: Uint8Array) {
  const floats = HEADER + Math.ceil(word(b, 2) / 4) * 4;
  const ints = floats + 4 * word(b, 3);
  return { floats, ints, text: ints + 4 * word(b, 4) };
}
function reason(b: Uint8Array): string {
  try {
    decode(b);
    return "ok";
  } catch (e) {
    return e instanceof DecodeError ? e.reason : String(e);
  }
}
function changed(f: (b: Uint8Array) => void): string {
  const b = good();
  f(b);
  return reason(b);
}
// line_basic starts with 11 Line ops of 2 ints each, so the first Text op's ints start at 22
const FIRST_TEXT_INTS = 22;

describe("decode rejects a bad list as a whole", () => {
  it("accepts the golden", () => expect(reason(good())).toBe("ok"));

  it("short header and short body", () => {
    expect(reason(good().subarray(0, HEADER - 1))).toBe("Truncated");
    expect(reason(good().subarray(0, good().length - 1))).toBe("Truncated");
  });

  it("extra bytes", () => {
    const b = good();
    const longer = new Uint8Array(b.length + 4);
    longer.set(b);
    expect(reason(longer)).toBe("TrailingBytes");
  });

  it("magic, version and opcode", () => {
    expect(changed((b) => (b[0] ^= 1))).toBe("BadMagic");
    expect(changed((b) => setWord(b, 1, 1))).toBe("UnsupportedVersion");
    expect(changed((b) => (b[HEADER] = 99))).toBe("UnknownOpcode");
  });

  it("operands past the floats", () => {
    const b = good();
    const { ints } = sections(b);
    const short = new Uint8Array([...b.subarray(0, ints - 4), ...b.subarray(ints)]);
    setWord(short, 3, word(b, 3) - 1);
    expect(reason(short)).toBe("CursorMismatch");
  });

  it("text outside the blob", () => {
    expect(changed((b) => view(b).setUint32(sections(b).ints + 4 * (FIRST_TEXT_INTS + 3), 1e6, true))).toBe(
      "TextOutOfBounds",
    );
  });

  it("invalid UTF-8", () => {
    expect(changed((b) => (b[sections(b).text] = 0xff))).toBe("BadUtf8");
  });
});

it("reads an unaligned view and copies the points", () => {
  const src = good();
  const big = new Uint8Array(src.length + 1);
  big.set(src, 1);
  const list = decode(big.subarray(1));
  expect(list.ops).toEqual(decode(src).ops);
  const before = JSON.stringify(list.ops);
  big.fill(0);
  expect(JSON.stringify(list.ops)).toBe(before);
});

describe("fmt2 rounds like Rust", () => {
  it.each([
    [0.125, "0.12"],
    [0.375, "0.38"],
    [-0.125, "-0.12"],
    [-0.001, "0.00"],
    [-0, "0.00"],
    [146.5, "146.50"],
    [Math.fround(2.675), Math.fround(2.675).toFixed(2)],
  ])("%s -> %s", (v, want) => expect(fmt2(v)).toBe(want));
});

/** A list holding one Polygon of `points`. */
function polygonBytes(points: number[], rgba: number): Uint8Array {
  const b = new Uint8Array(HEADER + 4 + 4 * points.length + 8);
  const v = view(b);
  [0x5949564f, 0, 1, points.length, 2].forEach((w, i) => setWord(b, i, w));
  b[HEADER] = 28;
  points.forEach((p, i) => v.setFloat32(HEADER + 4 + 4 * i, p, true));
  v.setUint32(HEADER + 4 + 4 * points.length, points.length / 2, true);
  v.setUint32(HEADER + 8 + 4 * points.length, rgba, true);
  return b;
}

describe("polygon", () => {
  it("is read with two floats a point", () => {
    expect(decode(polygonBytes([1, 2, 3, 4, 3, 9], 0x2c52823f)).ops).toEqual([
      { k: "polygon", rgba: 0x2c52823f, points: new Float32Array([1, 2, 3, 4, 3, 9]) },
    ]);
  });

  it("is refused when its count runs past the floats", () => {
    const b = polygonBytes([1, 2, 3, 4, 3, 9], 1);
    view(b).setUint32(b.length - 8, 4, true);
    expect(reason(b)).toBe("CursorMismatch");
  });
});

/** A list holding one RectBatch of `rects` (x, y, w, h each), radius 3. */
function batchBytes(rects: number[], rgba: number): Uint8Array {
  const n = rects.length / 4;
  const floats = [3, ...rects];
  const b = new Uint8Array(HEADER + 4 + 4 * floats.length + 4 * (1 + n));
  const v = view(b);
  [0x5949564f, 0, 1, floats.length, 1 + n].forEach((w, i) => setWord(b, i, w));
  b[HEADER] = 12;
  floats.forEach((f, i) => v.setFloat32(HEADER + 4 + 4 * i, f, true));
  [n, ...Array<number>(n).fill(rgba)].forEach((w, i) => v.setUint32(HEADER + 4 + 4 * floats.length + 4 * i, w, true));
  return b;
}

describe("rect batch", () => {
  it("is read with four floats and a colour a rectangle", () => {
    expect(decode(batchBytes([1, 2, 6, 6, 9, 2, 6, 6], 0x2c5282ff)).ops).toEqual([
      { k: "rectBatch", radius: 3, rects: new Float32Array([1, 2, 6, 6, 9, 2, 6, 6]), rgba: new Uint32Array([0x2c5282ff, 0x2c5282ff]) },
    ]);
  });

  it("is refused when its count runs past the ints", () => {
    const b = batchBytes([1, 2, 6, 6], 1);
    view(b).setUint32(b.length - 8, 2, true);
    expect(reason(b)).toBe("CursorMismatch");
  });
});

/** A list holding one Arc: cx, cy, inner, outer, start, end. */
function arcBytes(floats: number[], rgba: number): Uint8Array {
  const b = new Uint8Array(HEADER + 4 + 4 * floats.length + 4);
  const v = view(b);
  [0x5949564f, 0, 1, floats.length, 1].forEach((w, i) => setWord(b, i, w));
  b[HEADER] = 31;
  floats.forEach((f, i) => v.setFloat32(HEADER + 4 + 4 * i, f, true));
  v.setUint32(HEADER + 4 + 4 * floats.length, rgba, true);
  return b;
}

describe("arc", () => {
  it("is read with six floats and a colour, and dumps as Rust does", () => {
    const list = decode(arcBytes([5, 6, 1, 4, -1.5, 0.03125], 0x2c5282ff));
    expect(list.ops).toEqual([{ k: "arc", cx: 5, cy: 6, inner: 1, outer: 4, start: -1.5, end: 0.03125, rgba: 0x2c5282ff }]);
    // 0.03125 is a tie at four decimals: to even, as Rust rounds it
    expect(dump(list)).toContain("Arc rgba=#2C5282FF c=(5.00,6.00) r=(1.00,4.00) a=(-1.5000,0.0312)");
  });

  it("is refused when the floats run short", () => {
    expect(reason(arcBytes([5, 6, 1, 4, 0], 1))).toBe("CursorMismatch");
  });
});
