// Default text for the tooltip (docs/web-api.md). The host replaces these with `formatX` and `formatY`.
import type { HoverContext, HoverSeries } from "../options.ts";

let zone: { name: string | undefined; format: Intl.DateTimeFormat } | undefined;

/** `YYYY-MM-DD HH:mm:ss` in `tz` ("local" is the browser's zone, absent is UTC), the same text in every locale. */
function time(ms: number, tz: string | undefined): string {
  const name = tz === "local" ? undefined : (tz ?? "UTC");
  if (!zone || zone.name !== name) {
    const n = "2-digit" as const;
    zone = {
      name,
      format: new Intl.DateTimeFormat("en-US", { timeZone: name, hourCycle: "h23", year: "numeric", month: n, day: n, hour: n, minute: n, second: n }),
    };
  }
  const p: Record<string, string> = {};
  for (const { type, value } of zone.format.formatToParts(ms)) p[type] = value;
  return `${p.year}-${p.month}-${p.day} ${p.hour}:${p.minute}:${p.second}`;
}

export function defaultFormatX(x: number, ctx: HoverContext): string {
  if (ctx.axis === "time") return time(x, ctx.tz);
  if (ctx.axis === "category") return ctx.category ?? String(ctx.index);
  return String(Number(x.toPrecision(10)));
}

export function defaultFormatY(y: number, series: HoverSeries): string {
  const n = String(Number(y.toPrecision(10))); // 0.1 + 0.2 reads as 0.3
  return series.unit ? `${n} ${series.unit}` : n;
}
