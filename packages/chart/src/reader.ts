// Display list v0 reader (docs/display-list-format.md). The bytes come from our own WASM module,
// so it checks structure and bounds only; clip balance and finite floats are not checked
// (ADR 0010). No WASM import.

export type Op =
  | { k: "clip"; x: number; y: number; w: number; h: number }
  | { k: "restore" }
  | { k: "rectBatch"; radius: number; rects: Float32Array; rgba: Uint32Array }
  | { k: "fillRect"; x: number; y: number; w: number; h: number; radius: number; rgba: number }
  | { k: "line"; x0: number; y0: number; x1: number; y1: number; width: number; rgba: number; dash: number }
  | { k: "polyline"; width: number; rgba: number; dash: number; flags: number; points: Float32Array }
  | { k: "polygon"; rgba: number; points: Float32Array }
  | { k: "arc"; cx: number; cy: number; inner: number; outer: number; start: number; end: number; rgba: number }
  | { k: "text"; x: number; y: number; size: number; rgba: number; font: number; flags: number; text: string };

export interface Header {
  version: number;
  nOps: number;
  nFloats: number;
  nInts: number;
  textBytes: number;
  flags: number;
  epoch: number;
  width: number;
  height: number;
  dpr: number;
}

export interface DisplayList {
  header: Header;
  ops: Op[];
}

export type DecodeReason =
  | "Truncated"
  | "BadMagic"
  | "UnsupportedVersion"
  | "UnknownOpcode"
  | "CursorMismatch"
  | "TextOutOfBounds"
  | "BadUtf8"
  | "TrailingBytes";

export class DecodeError extends Error {
  readonly reason: DecodeReason;
  constructor(reason: DecodeReason) {
    super(`bad display list: ${reason}`);
    this.name = "DecodeError";
    this.reason = reason;
  }
}

const HEADER_BYTES = 48;
const MAGIC = 0x5949564f; // "OVIY", little-endian
const VERSION = 0;
const [CLIP, RESTORE, FILL_RECT, RECT_BATCH, LINE, POLYLINE, POLYGON, TEXT, ARC] = [3, 4, 10, 12, 20, 27, 28, 30, 31];
/** [floats, ints] per opcode; a polyline or polygon adds two floats per point, a rect batch four floats and one int per rectangle. */
const OPERANDS: Record<number, [number, number]> = {
  [CLIP]: [4, 0],
  [RESTORE]: [0, 0],
  [FILL_RECT]: [5, 1],
  [RECT_BATCH]: [1, 1],
  [LINE]: [5, 2],
  [POLYLINE]: [1, 4],
  [POLYGON]: [0, 2],
  [TEXT]: [3, 5],
  [ARC]: [6, 1],
};
const align4 = (n: number) => n + ((4 - (n % 4)) % 4);
const utf8 = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

function fail(reason: DecodeReason): never {
  throw new DecodeError(reason);
}

/** Decodes a whole list or throws `DecodeError`. The result shares no memory with `bytes`. */
export function decode(bytes: Uint8Array): DisplayList {
  if (bytes.length < HEADER_BYTES) fail("Truncated");
  // a DataView, because a view into WASM memory may be unaligned
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const u32 = (at: number) => view.getUint32(at, true);
  const f32 = (at: number) => view.getFloat32(at, true);
  if (u32(0) !== MAGIC) fail("BadMagic");
  if (u32(4) !== VERSION) fail("UnsupportedVersion");
  const header: Header = {
    version: u32(4),
    nOps: u32(8),
    nFloats: u32(12),
    nInts: u32(16),
    textBytes: u32(20),
    flags: u32(24),
    epoch: u32(28),
    width: f32(32),
    height: f32(36),
    dpr: f32(40),
  };
  const { nOps, nFloats, nInts, textBytes } = header;
  const floatsAt = HEADER_BYTES + align4(nOps);
  const intsAt = floatsAt + 4 * nFloats;
  const textAt = intsAt + 4 * nInts;
  const total = textAt + align4(textBytes);
  // every count is bounded by bytes.length from here on
  if (bytes.length < total) fail("Truncated");
  if (bytes.length > total) fail("TrailingBytes");

  const ops: Op[] = [];
  let fc = 0;
  let ic = 0;
  let textTotal = 0;
  for (let n = 0; n < nOps; n++) {
    const code = bytes[HEADER_BYTES + n];
    const operands = OPERANDS[code];
    if (!operands) fail("UnknownOpcode");
    let [nf, ni] = operands;
    if (ic + ni > nInts) fail("CursorMismatch");
    const int = (i: number) => u32(intsAt + 4 * (ic + i));
    if (code === POLYLINE || code === POLYGON) nf += 2 * int(0);
    if (code === RECT_BATCH) {
      nf += 4 * int(0);
      ni += int(0);
    }
    if (fc + nf > nFloats || ic + ni > nInts) fail("CursorMismatch");
    const f = (i: number) => f32(floatsAt + 4 * (fc + i));
    switch (code) {
      case CLIP:
        ops.push({ k: "clip", x: f(0), y: f(1), w: f(2), h: f(3) });
        break;
      case RESTORE:
        ops.push({ k: "restore" });
        break;
      case FILL_RECT:
        ops.push({ k: "fillRect", x: f(0), y: f(1), w: f(2), h: f(3), radius: f(4), rgba: int(0) });
        break;
      case RECT_BATCH: {
        const rects = new Float32Array(nf - 1);
        for (let i = 0; i < rects.length; i++) rects[i] = f(i + 1);
        const rgba = new Uint32Array(ni - 1);
        for (let i = 0; i < rgba.length; i++) rgba[i] = int(i + 1);
        ops.push({ k: "rectBatch", radius: f(0), rects, rgba });
        break;
      }
      case LINE:
        ops.push({ k: "line", x0: f(0), y0: f(1), x1: f(2), y1: f(3), width: f(4), rgba: int(0), dash: int(1) });
        break;
      case POLYLINE: {
        const points = new Float32Array(nf - 1);
        for (let i = 0; i < points.length; i++) points[i] = f(i + 1);
        ops.push({ k: "polyline", width: f(0), rgba: int(1), dash: int(2), flags: int(3), points });
        break;
      }
      case POLYGON: {
        const points = new Float32Array(nf);
        for (let i = 0; i < nf; i++) points[i] = f(i);
        ops.push({ k: "polygon", rgba: int(1), points });
        break;
      }
      case ARC:
        ops.push({ k: "arc", cx: f(0), cy: f(1), inner: f(2), outer: f(3), start: f(4), end: f(5), rgba: int(0) });
        break;
      case TEXT: {
        const off = int(2);
        const len = int(3);
        // ranges never overlap in a built list, so this bounds the decoded text by the input
        textTotal += len;
        if (textTotal > textBytes || off + len > textBytes) fail("TextOutOfBounds");
        let text: string;
        try {
          text = utf8.decode(bytes.subarray(textAt + off, textAt + off + len));
        } catch {
          fail("BadUtf8");
        }
        ops.push({ k: "text", x: f(0), y: f(1), size: f(2), rgba: int(0), font: int(1), flags: int(4), text });
        break;
      }
    }
    fc += nf;
    ic += ni;
  }
  if (fc !== nFloats || ic !== nInts) fail("CursorMismatch");
  return { header, ops };
}
