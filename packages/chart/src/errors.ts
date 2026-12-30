// Error codes handed to `onError`. Keep in step with the table in docs/web-api.md (a test checks).
const TABLE: [code: number, name: string, meaning: string][] = [
  [1, "InvalidDpr", "the device pixel ratio is not finite, not positive or above the cap"],
  [2, "InvalidTickCount", "too many ticks requested"],
  [3, "InvalidDomain", "an axis domain is not finite or is reversed"],
  [4, "InvalidBandPadding", "bar padding is out of range"],
  [5, "InvalidLogDomain", "a log scale domain is not positive"],
  [6, "ViewportTooLarge", "width or height is above the cap"],
  [7, "InvalidViewport", "width or height is negative or not finite"],
  [8, "UnsortedX", "x values go backwards or are not finite"],
  [9, "LengthMismatch", "x and y, or categories and y, differ in length"],
  [10, "TooManyItems", "more points or labels than the cap"],
  [11, "InvalidFontSize", "the font size is not finite or not positive"],
  [12, "OptionsTruncated", "the options blob ends inside a record"],
  [13, "OptionsBadValue", "a value crossing into the engine is malformed"],
  [14, "TooManySeries", "more series than a chart holds"],
  [15, "NameTooLong", "a series name is above the cap"],
  [16, "BarSeriesUnsupported", "reserved: bars and lines can share a chart, so the engine no longer returns it"],
  [17, "InvalidPointBudget", "maxPoints is above the hard cap"],
  [18, "TooManyAxes", "more than 4 y axes"],
  [19, "InvalidAxisIndex", "a series names a y axis the chart does not have"],
  [20, "UnitTooLong", "a y axis unit is above 32 bytes"],
  [21, "BarXMismatch", "bar series of one chart must share one x"],
  [23, "HeatmapMix", "a heatmap cannot share a chart with another series"],
  [22, "CandlestickMix", "a bar, area or scatter series cannot share a chart with a candlestick"],
  [24, "PieMix", "a pie cannot share a chart with another series"],
  [1000, "HostCallbackFailed", "a host callback threw"],
  [1001, "ChartEngineCrashed", "the chart engine failed to load or stopped working"],
  [1002, "InvalidOption", "an option has an invalid value"],
];

export const ERRORS: Readonly<Record<string, number>> = Object.fromEntries(TABLE.map(([code, name]) => [name, code]));

export function errorMessage(code: number): string {
  const row = TABLE.find((r) => r[0] === code);
  return row ? `${row[1]}: ${row[2]}` : `Unknown error ${code}`;
}
