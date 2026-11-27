import { describe, expect, it } from "vitest";
import { fmt2 } from "../src/dump.ts";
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
