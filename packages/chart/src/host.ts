/** Wraps a host callback so a throw becomes `NaN` and never crosses into WASM. */
export function guard<A extends unknown[]>(fn: (...args: A) => number, onFail: () => void): (...args: A) => number {
  return (...args: A) => {
    try {
      return fn(...args);
    } catch {
      onFail();
      return NaN;
    }
  };
}

/** Wraps a host callback that returns text: a throw or a non-string becomes `undefined`. */
export function guardText<A extends unknown[]>(
  fn: (...args: A) => string,
  onFail: () => void,
): (...args: A) => string | undefined {
  return (...args: A) => {
    try {
      const text = fn(...args);
      return typeof text === "string" ? text : undefined;
    } catch {
      onFail();
      return undefined;
    }
  };
}
