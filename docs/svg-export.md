# SVG export

`oviyan-export` writes finished [display lists](display-list-format.md) as one SVG string, with no browser. It follows the [web draw rules](web-draw-semantics.md); this page lists only where the SVG differs and what to expect. Decision: [ADR 0020](adr/0020-svg-export.md).

## Use

```rust
use oviyan_export::{svg, Options, Part};

let parts = [Part { list: &chart_bytes, x: 0.0, y: 0.0, clip: None }];
let text = svg(&parts, &Options::default())?;
```

- `Part` is a display list with a position (`x`, `y`) and an optional clip (width and height from its own origin). The caller places the parts, as the web layer does: a chart with a legend is two lists, the chart (laid out in the frame the legend leaves) and the legend, and the caller puts the legend below, left or right of the chart and clips it to its view. The hover overlay is never exported.
- `Options`: `font_family` (default `sans-serif`; pass the family the lists were measured with), `id_prefix` (default `oviyan`, starts every clip id so several SVGs inlined in one page do not collide; letters, digits, `_` and `-`, not starting with a digit or `-`), `size` (the picture size in logical pixels; by default the header size of the first part).
- `ExportError`: `Decode` (a part is not a valid list; nothing is produced), `InvalidOption` and `BadSize` (a size or position that is not finite, or a picture or part size that is not above zero, or a negative clip).
- Example: `cargo run -p oviyan-export --example svg -- --demo legend-grid --position right -o chart.svg`. Demos: `line`, `bar`, `mixed`, `legend-line`, `legend-grid`. It lays the chart out with the core's fake `FixedWidth` measurer, so its widths match no real font.

## Output

One `<svg>` with `width`, `height`, `viewBox` and `direction="ltr"`, one `<defs>` holding every `<clipPath>` (`{id_prefix}-clip-{n}`, counted across all parts), then one `<g transform="translate(x y)">` per part. Numbers use two decimals with trailing zeros removed. Colours are `#rrggbb` with `fill-opacity` or `stroke-opacity` below 255. A `RectBatch` is one `<rect>` per rectangle. A `Polygon` with 3 or more points is a `<polygon>`. A `Polyline` is a `<polyline>`; a polyline whose points are all equal and that has round caps is a `<circle>`. Output is deterministic.

## Differences from the canvas player

| Aspect               | Player (canvas)                                      | SVG output                                                                                                                                                                                                            |
| -------------------- | ---------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Horizontal alignment | `textAlign` left, center, right are physical         | `text-anchor` start and end flip under `direction: rtl`, so for an explicit rtl text the exporter swaps them to keep the physical edge. The root carries `direction="ltr"` so anchors are the same inside an RTL page |
| Direction            | inherit, ltr, rtl                                    | auto writes no `direction`; ltr and rtl write it                                                                                                                                                                      |
| Vertical baseline    | `top`, `middle`, `alphabetic`, `bottom`              | `dominant-baseline` `text-before-edge`, `central`, `alphabetic`, `text-after-edge`                                                                                                                                    |
| Whitespace           | every ASCII whitespace character is drawn as a space | tab, newline, carriage return and form feed become a space; `xml:space="preserve"` keeps runs. Characters XML 1.0 cannot hold (the other controls, U+FFFE, U+FFFF) become U+FFFD                                      |
| Rect radius          | `roundRect` scales all radii by one factor           | `rx = ry = min(radius, w/2, h/2)`                                                                                                                                                                                     |
| Negative sizes       | a negative rect or clip size draws mirrored          | the origin moves and the size is made positive. `roundRect` with a negative size is not verified                                                                                                                      |
| Skipped ops          | zero-width lines and polylines, short polylines      | the same, and a zero-size rect and an empty text also produce no element                                                                                                                                              |

## Limits

- **Fonts.** The SVG holds text, not glyphs or paths. The viewer's fonts decide the shapes, so a viewer without a font for a script shows missing-glyph boxes. Pass the family the lists were measured with; a different font changes widths and can make text overlap.
- **Baselines.** Measured in Chromium with one font at 12 px: SVG `text-before-edge` puts the ink about 2 px lower than canvas `top`, `central` 1 px lower than `middle`, `text-after-edge` 1 px higher than `bottom`. On the line chart golden the x labels sit 2 to 3 px lower. Other renderers may ignore `text-before-edge` and `text-after-edge`; a consumer that needs exact text positions should test its viewer.
- **Measurer.** Widths in a list come from the measurer that laid it out. `FixedWidth` counts chars, not clusters, so it over-counts combining and emoji sequences. A real consumer supplies a real measurer.
- **Size.** The largest golden (`line_zoomed`, 8.5 KB as a display list) exports to 16.3 KB. There is no cap.
- **Not included.** Font embedding and text to paths in the SVG, and the hover overlay. PNG and PDF are separate functions, below. In the browser, `toSvg` from `@oviyan/chart/svg` writes the same bytes ([`docs/web-api.md`](web-api.md#svg-export)).

## PNG and PDF

Two features of the crate, both off by default: `png`, and `pdf` (which turns `png` on). They need Rust 1.89; nothing changes in the web packages. Decision: [ADR 0025](adr/0025-png-pdf-export.md).

```rust
use oviyan_export::{FontSet, Options, Part, pdf, png};

let mut fonts = FontSet::new();           // Noto Sans Latin and Latin-ext are built in
fonts.add(std::fs::read("NotoSansTamil.ttf")?)?;
// lay the lists out with `&fonts` as the measurer, then:
let image = png(&parts, &Options::default(), &fonts, 2.0)?;
let page = pdf(&parts, &Options::default(), &fonts)?;
```

- **Fonts.** Only the built-in fonts and those added are used, never system fonts. Each character takes the first of them that can shape it; a character none can is `MissingGlyph`. `Options::font_family` is ignored.
- **Widths.** `FontSet` is a `TextMeasurer`. Lists laid out with it get the widths that are drawn.
- **Size.** A PNG is the picture size times `scale`, with a transparent background. A PDF page is the picture size at 96 dpi (1 pixel is 0.75 point).
- **PDF text** is outlines: it cannot be selected, searched or read by a screen reader, and files are about twice as large as with real text.
- **Limits**, each `TooLarge`: a font file over 32 MB; SVG text over 64 MB; a PNG over 64,000,000 pixels or 32,767 on one side; a PDF page side over 14,400 points; a picture side over 1,000,000 pixels; a label over 4 KiB, or more than 64 KiB of labels in one picture; a font size over 1,024 drawn pixels; an arc reaching far outside the picture; more than 4 clips open at once; in a PNG, clips times pixels over 2,000,000,000. A part placed more than 1,000,000 pixels away is `BadSize`.
- **Values far off the chart.** Lines and areas are cut a little outside the picture, so one wild value on a pinned axis draws like it does in a browser.
- **Speed.** The worst case measured, a 1000 x 1000 cell heatmap at 1920 x 1080, took 2.4 s and 231 MB at its peak on a desktop PC.
- **Not drawn or not exact:** colour emoji fonts do not draw; letters do not join across two fonts inside one word; a variable font may measure slightly differently from how it draws. Each line is laid out left to right, as on a left to right web page.

## Tests and fonts

- `crates/oviyan-export/tests/conformance.rs` exports every golden display list except the four hover overlays, parses the result with `roxmltree`, and checks the elements against the decoded ops one to one. Five `.svg` goldens are stored in `tests/golden/` (`UPDATE_GOLDEN=1` rewrites them, then read the diff). They are made from the core's `.bin` goldens, which CI does not byte-check.
- `packages/chart/e2e/pixel.spec.ts` draws `line_basic` with the player and from `fixtures/line_basic.svg` (written by the same Rust test) and compares them: at most 1% of pixels differ by more than 8 per channel outside the text strips (measured 0.05%), text edges within 1 px sideways and 4 px vertically.
- Non-Latin text: `crates/oviyan-core/tests/fixtures/non-latin.txt` lists 12 fixtures (Tamil, Devanagari, Arabic, Hebrew, Thai, CJK, emoji, a combining mark). The core tests check that a legend name is cut only at whole grapheme clusters. `packages/chart/test/fonts-cmap.test.ts` reads the pinned fonts' cmap tables and checks that every codepoint of every fixture is mapped (a missing-glyph box is ink, so a pixel test cannot see it); `e2e/glyphs.spec.ts` draws every fixture with those fonts alone. Shaping (ZWJ ligatures such as the family emoji) is the font's job and is not asserted.
- The fonts are subsets of Noto Sans (Latin, Tamil, Devanagari, Arabic, Hebrew, Thai, Simplified Chinese) and Noto Emoji, taken from the `@fontsource` packages listed in `packages/chart/e2e/fixtures/noto-fonts.json`, under the SIL Open Font License 1.1 (the licence texts are next to them). `node scripts/subset-fonts.mjs` rebuilds them (network needed).
