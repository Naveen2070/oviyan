/** Time zone offsets from the browser's `Intl`: exact to the second, from 1970 on (NaN before year 100). */

const formats = new Map<string, Intl.DateTimeFormat>();

/** The formatter for a zone name; throws for an unknown one. */
function formatter(zone: string): Intl.DateTimeFormat {
  let f = formats.get(zone);
  if (!f) {
    if (formats.size >= 64) formats.clear();
    const n = "numeric" as const;
    f = new Intl.DateTimeFormat("en-US", {
      timeZone: zone,
      hourCycle: "h23",
      year: n,
      month: n,
      day: n,
      hour: n,
      minute: n,
      second: n,
    });
    formats.set(zone, f);
  }
  return f;
}

const resolve = (name: string) => (name === "local" ? Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC" : name);

export function isZone(name: string): boolean {
  try {
    formatter(resolve(name));
    return true;
  } catch {
    return false;
  }
}

/**
 * Milliseconds to add to a UTC instant for the zone's local time. NaN for an instant `Intl`
 * cannot format; UTC for a zone it does not know.
 */
export function offsetFor(name: string): (utcMs: number) => number {
  let f: Intl.DateTimeFormat;
  try {
    f = formatter(resolve(name));
  } catch {
    return () => 0;
  }
  const seen = new Map<number, number>(); // ponytail: a transition table (C) if panning makes per-frame cost matter
  return (utcMs) => {
    // Date.UTC reads years 0 to 99 as 19xx, and BC years print without an era: refuse both
    if (!(utcMs >= -59e12)) return NaN;
    const s = Math.floor(utcMs / 1000);
    let offset = seen.get(s);
    if (offset === undefined) {
      try {
        const p: Record<string, number> = {};
        for (const { type, value } of f.formatToParts(s * 1000)) p[type] = +value;
        offset = Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute, p.second) - s * 1000;
      } catch {
        return NaN;
      }
      // the oldest quarter goes, so a pan keeps the offsets it just used
      if (seen.size >= 512) for (const k of [...seen.keys()].slice(0, 128)) seen.delete(k);
      seen.set(s, offset);
    }
    return offset;
  };
}
