# ADR 0025: PNG and PDF export

Status: accepted, 2026-12-30. Amends [ADR 0020](0020-svg-export.md).

## Context

Servers need pictures and pages, not only SVG. A trial showed that `resvg` draws Tamil and Arabic like a browser, that `svg2pdf`'s own text shaping does not, and that `usvg` 0.51 mixes two fonts in one text element wrongly.

## Decision

Both formats are made from the SVG writer, behind the `png` and `pdf` features. A `FontSet` orders each label, splits it by font and direction, measures it with the same shaper the drawing library uses, and the writer places each piece in its own `<text>`. `resvg` draws the PNG. For the PDF, `usvg` turns the text into outlines first and `svg2pdf` writes the page.

Rejected: replaying the display list into a raster and a PDF library (two more players to keep equal); system fonts (output would differ between servers); drawing the letter outlines ourselves.

## Consequences

- PDF text cannot be selected, searched or read by a screen reader.
- The crate needs Rust 1.89, ships Noto Sans under the OFL, and allows BSD and Zlib licences in its dependencies.
- Two versions of `usvg` are built: `svg2pdf` has no release on the newer one.
- We order and position text runs ourselves.
