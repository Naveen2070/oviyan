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
