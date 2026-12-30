use crate::clip::{self, Area};
use crate::escape::{colour, num, text};
use crate::{ExportError, Options, Part};
#[cfg(feature = "png")]
use crate::{FontSet, escape::normalise};
use oviyan_core::dl::{Decoded, Op, decode};
use oviyan_core::math;

/// The most SVG text handed to the drawing library.
#[cfg(feature = "png")]
const MAX_RASTER_SVG: usize = 64 * 1024 * 1024;
/// The most label text in one picture, over all parts: one full list. It bounds the shaping work,
/// and the outlines a PDF holds, which are far larger than the SVG text.
#[cfg(feature = "png")]
const MAX_LABEL_BYTES: usize = oviyan_core::limits::MAX_TEXT_BYTES;
/// The most clips open at once: each costs the drawing library a layer the size of the picture.
/// The core's charts open two, counting a part's own clip.
#[cfg(feature = "png")]
const MAX_CLIP_DEPTH: usize = 4;
/// Clips times picture pixels in one PNG: every clip costs a layer, open or not.
#[cfg(feature = "png")]
const MAX_CLIP_PIXELS: f64 = 2e9;
/// The most bytes in one label: shaping time grows faster than the length.
#[cfg(feature = "png")]
const MAX_LABEL: usize = 4096;
/// The largest PNG, in pixels and on one side.
#[cfg(feature = "png")]
const MAX_PIXELS: f64 = 64_000_000.0;
#[cfg(feature = "png")]
const MAX_SIDE_PX: f64 = 32_767.0;
/// The largest PDF page side, in logical pixels: 14,400 points, which readers commonly accept.
#[cfg(feature = "png")]
const MAX_PAGE_SIDE: f64 = 19_200.0;
/// The largest picture side or part offset, in logical pixels, for PNG and PDF.
#[cfg(feature = "png")]
const MAX_LOGICAL: f32 = 1e6;
/// How far outside the picture geometry is cut, in drawn pixels.
#[cfg(feature = "png")]
const MARGIN_PX: f32 = 4096.0;

/// What the SVG is made for.
#[cfg(feature = "png")]
#[derive(Clone, Copy)]
pub(crate) enum Target {
    /// Pixels per logical pixel.
    Png(f32),
    Pdf,
}

/// Writes the parts, in order, as one SVG string. Every part is validated first; on any error
/// nothing is returned. See `docs/svg-export.md`.
pub fn svg(parts: &[Part], options: &Options) -> Result<String, ExportError> {
    write(
        parts,
        options,
        #[cfg(feature = "png")]
        None,
    )
}

/// The SVG that PNG and PDF are made from: every label is placed run by run, one `<text>` per
/// font, because the drawing library mixes two fonts in one element wrongly.
#[cfg(feature = "png")]
pub(crate) fn raster_svg(
    parts: &[Part],
    options: &Options,
    fonts: &FontSet,
    target: Target,
) -> Result<String, ExportError> {
    write(parts, options, Some((fonts, target)))
}

fn write(
    parts: &[Part],
    options: &Options,
    #[cfg(feature = "png")] raster: Option<(&FontSet, Target)>,
) -> Result<String, ExportError> {
    check_options(options)?;
    let decoded = parts
        .iter()
        .map(|p| decode(p.list))
        .collect::<Result<Vec<_>, _>>()?;
    let ok = |v: f32| v.is_finite() && v > 0.0;
    for (p, d) in parts.iter().zip(&decoded) {
        let clip_ok = p
            .clip
            .is_none_or(|(w, h)| w.is_finite() && h.is_finite() && w >= 0.0 && h >= 0.0);
        if !(ok(d.header.width)
            && ok(d.header.height)
            && p.x.is_finite()
            && p.y.is_finite()
            && clip_ok)
        {
            return Err(ExportError::BadSize);
        }
    }
    let (w, h) = match (options.size, decoded.first()) {
        (Some(s), _) => s,
        (None, Some(d)) => (d.header.width, d.header.height),
        (None, None) => return Err(ExportError::BadSize),
    };
    if !(ok(w) && ok(h)) {
        return Err(ExportError::BadSize);
    }

    // checked before anything is written: the drawing library panics on sizes it cannot hold
    #[cfg(feature = "png")]
    let (mut margin, mut pixels) = (0.0_f32, 0.0_f64);
    #[cfg(feature = "png")]
    if let Some((_, target)) = raster {
        // the library reads the size as written, which can round up
        let (w, h) = (written(w), written(h));
        if w > MAX_LOGICAL || h > MAX_LOGICAL {
            return Err(ExportError::TooLarge);
        }
        if parts
            .iter()
            .any(|p| p.x.abs() > MAX_LOGICAL || p.y.abs() > MAX_LOGICAL)
        {
            return Err(ExportError::BadSize);
        }
        match target {
            Target::Png(scale) => {
                let side = |v: f32| (f64::from(v) * f64::from(scale)).round();
                let (pw, ph) = (side(w), side(h));
                if pw < 1.0 || ph < 1.0 {
                    return Err(ExportError::BadSize);
                }
                if pw > MAX_SIDE_PX || ph > MAX_SIDE_PX || pw * ph > MAX_PIXELS {
                    return Err(ExportError::TooLarge);
                }
                (margin, pixels) = ((MARGIN_PX / scale).min(MAX_LOGICAL), pw * ph);
            }
            Target::Pdf => {
                if f64::from(w.max(h)) > MAX_PAGE_SIDE {
                    return Err(ExportError::TooLarge);
                }
                margin = MARGIN_PX;
            }
        }
    }

    let mut w_ = Writer {
        prefix: &options.id_prefix,
        family: &options.font_family,
        defs: String::new(),
        body: String::new(),
        clips: 0,
        area: None,
        #[cfg(feature = "png")]
        fonts: raster.map(|(fonts, _)| fonts),
        #[cfg(feature = "png")]
        margin,
        #[cfg(feature = "png")]
        pixels,
        #[cfg(feature = "png")]
        failed: None,
        #[cfg(feature = "png")]
        label_bytes: 0,
    };
    for (p, d) in parts.iter().zip(&decoded) {
        #[cfg(feature = "png")]
        if raster.is_some() {
            w_.area = Some([
                -margin - p.x,
                -margin - p.y,
                w + margin - p.x,
                h + margin - p.y,
            ]);
        }
        w_.part(p, d);
        #[cfg(feature = "png")]
        if w_.over_cap() || w_.failed.is_some() {
            break;
        }
    }
    #[cfg(feature = "png")]
    if let Some(e) = w_.failed.take() {
        return Err(e);
    }

    let (mut ws, mut hs) = (String::new(), String::new());
    num(w, &mut ws);
    num(h, &mut hs);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ws}\" height=\"{hs}\" viewBox=\"0 0 {ws} {hs}\" direction=\"ltr\">\n<defs>\n{}</defs>\n{}</svg>\n",
        w_.defs, w_.body
    ))
}

/// `v` as `num` writes it.
#[cfg(feature = "png")]
fn written(v: f32) -> f32 {
    let mut s = String::new();
    num(v, &mut s);
    s.parse().unwrap_or(v)
}

fn check_options(o: &Options) -> Result<(), ExportError> {
    let mut id = o.id_prefix.chars();
    let start = id
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if !(start && id.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')) {
        return Err(ExportError::InvalidOption("id_prefix"));
    }
    if o.font_family.chars().any(char::is_control) {
        return Err(ExportError::InvalidOption("font_family"));
    }
    Ok(())
}

struct Writer<'a> {
    prefix: &'a str,
    family: &'a str,
    defs: String,
    body: String,
    clips: u32,
    /// Set for PNG and PDF: geometry is cut to this box, in the current part's own pixels.
    area: Option<Area>,
    /// How far that box reaches past the picture.
    #[cfg(feature = "png")]
    margin: f32,
    /// Pixels in the PNG; 0 otherwise.
    #[cfg(feature = "png")]
    pixels: f64,
    /// Set for PNG and PDF: the fonts that place each label.
    #[cfg(feature = "png")]
    fonts: Option<&'a FontSet>,
    #[cfg(feature = "png")]
    failed: Option<ExportError>,
    #[cfg(feature = "png")]
    label_bytes: usize,
}

impl Writer<'_> {
    fn n(&mut self, v: f32) {
        num(v, &mut self.body);
    }

    /// `name="value"` with a number value, preceded by a space.
    fn attr(&mut self, name: &str, v: f32) {
        self.body.push(' ');
        self.body.push_str(name);
        self.body.push_str("=\"");
        self.n(v);
        self.body.push('"');
    }

    fn paint(&mut self, name: &str, rgba: u32) {
        let (hex, op) = colour(rgba);
        self.body.push_str(&format!(" {name}=\"{hex}\""));
        if let Some(o) = op {
            self.body.push_str(&format!(" {name}-opacity=\"{o}\""));
        }
    }

    /// Adds a `<clipPath>` to the defs and opens a group that uses it.
    fn open_clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let id = format!("{}-clip-{}", self.prefix, self.clips);
        self.clips += 1;
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        let (x, y, w, h) = match self.area {
            Some(a) => clip::rect(a, x, y, w, h),
            None => (x, y, w, h),
        };
        #[cfg(feature = "png")]
        if f64::from(self.clips) * self.pixels > MAX_CLIP_PIXELS {
            self.failed.get_or_insert(ExportError::TooLarge);
        }
        let d = &mut self.defs;
        d.push_str(&format!("<clipPath id=\"{id}\"><rect"));
        for (k, v) in [("x", x), ("y", y), ("width", w), ("height", h)] {
            d.push_str(&format!(" {k}=\""));
            num(v, d);
            d.push('"');
        }
        d.push_str("/></clipPath>\n");
        self.body
            .push_str(&format!("<g clip-path=\"url(#{id})\">\n"));
    }

    fn part(&mut self, p: &Part, d: &Decoded) {
        self.body.push_str("<g transform=\"translate(");
        self.n(p.x);
        self.body.push(' ');
        self.n(p.y);
        self.body.push_str(")\">\n");
        let mut open = 0usize;
        if let Some((w, h)) = p.clip {
            self.open_clip(0.0, 0.0, w, h);
            open += 1;
        }
        let mut depth = 0usize;
        for op in &d.ops {
            #[cfg(feature = "png")]
            if self.over_cap() || self.failed.is_some() {
                break;
            }
            match op {
                Op::ClipRect { x, y, w, h } => {
                    #[cfg(feature = "png")]
                    if self.fonts.is_some() && open + depth >= MAX_CLIP_DEPTH {
                        self.failed.get_or_insert(ExportError::TooLarge);
                        break;
                    }
                    self.open_clip(*x, *y, *w, *h);
                    depth += 1;
                }
                Op::Restore => {
                    if depth > 0 {
                        depth -= 1;
                        self.body.push_str("</g>\n");
                    }
                }
                Op::FillRect {
                    x,
                    y,
                    w,
                    h,
                    radius,
                    rgba,
                } => self.fill_rect(*x, *y, *w, *h, *radius, *rgba),
                Op::RectBatch {
                    radius,
                    rects,
                    rgba,
                } => {
                    for (&[x, y, w, h], &c) in rects.iter().zip(rgba) {
                        // one batch can be larger than the cap on its own
                        #[cfg(feature = "png")]
                        if self.over_cap() {
                            break;
                        }
                        self.fill_rect(x, y, w, h, *radius, c);
                    }
                }
                Op::Line {
                    x0,
                    y0,
                    x1,
                    y1,
                    stroke_w,
                    rgba,
                    ..
                } => {
                    self.line([*x0, *y0], [*x1, *y1], *stroke_w, *rgba);
                }
                Op::Polyline {
                    stroke_w,
                    rgba,
                    flags,
                    points,
                    ..
                } => self.polyline(*stroke_w, *rgba, flags & 1 != 0, points),
                Op::Polygon { rgba, points } => self.polygon(*rgba, points),
                Op::Arc {
                    cx,
                    cy,
                    r_inner,
                    r_outer,
                    start,
                    end,
                    rgba,
                } => self.arc([*cx, *cy], [*r_inner, *r_outer], [*start, *end], *rgba),
                Op::Text {
                    x,
                    y,
                    size,
                    rgba,
                    flags,
                    text,
                    ..
                } => self.text(*x, *y, *size, *rgba, *flags, text),
            }
        }
        for _ in 0..depth + open {
            self.body.push_str("</g>\n");
        }
        self.body.push_str("</g>\n");
    }

    /// For PNG and PDF: whether the text is over its cap, recorded as the export's failure.
    #[cfg(feature = "png")]
    fn over_cap(&mut self) -> bool {
        let over = self.fonts.is_some() && self.body.len() + self.defs.len() > MAX_RASTER_SVG;
        if over {
            self.failed.get_or_insert(ExportError::TooLarge);
        }
        over
    }

    /// Cut geometry ends well outside the picture as long as no stroke reaches this wide.
    fn stroke(&self, width: f32) -> f32 {
        #[cfg(feature = "png")]
        if self.area.is_some() {
            return width.min(self.margin / 4.0);
        }
        width
    }

    fn line(&mut self, from: [f32; 2], to: [f32; 2], stroke_w: f32, rgba: u32) {
        let cut = match self.area {
            Some(a) => clip::segment(a, from, to),
            None => Some((from, to)),
        };
        let Some(([x0, y0], [x1, y1])) = cut.filter(|_| stroke_w > 0.0) else {
            return;
        };
        self.body.push_str("<line");
        for (k, v) in [("x1", x0), ("y1", y0), ("x2", x1), ("y2", y1)] {
            self.attr(k, v);
        }
        self.paint("stroke", rgba);
        self.attr("stroke-width", self.stroke(stroke_w));
        self.body.push_str(" stroke-linecap=\"butt\"/>\n");
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, rgba: u32) {
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        let (x, y, w, h) = match self.area {
            Some(a) => clip::rect(a, x, y, w, h),
            None => (x, y, w, h),
        };
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.body.push_str("<rect");
        for (k, v) in [("x", x), ("y", y), ("width", w), ("height", h)] {
            self.attr(k, v);
        }
        if radius > 0.0 {
            let r = radius.min(w / 2.0).min(h / 2.0);
            self.attr("rx", r);
            self.attr("ry", r);
        }
        self.paint("fill", rgba);
        self.body.push_str("/>\n");
    }

    fn polyline(&mut self, stroke_w: f32, rgba: u32, round: bool, p: &[f32]) {
        if p.len() < 4 || stroke_w <= 0.0 {
            return;
        }
        let stroke_w = self.stroke(stroke_w);
        let pairs: Vec<(f32, f32)> = p.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
        if round && pairs.iter().all(|q| *q == pairs[0]) {
            if self
                .area
                .is_some_and(|a| !clip::inside(a, pairs[0].0, pairs[0].1))
            {
                return;
            }
            // a dot: the player draws this as a round cap on a zero-length stroke
            self.body.push_str("<circle");
            self.attr("cx", pairs[0].0);
            self.attr("cy", pairs[0].1);
            self.attr("r", stroke_w / 2.0);
            self.paint("fill", rgba);
            self.body.push_str("/>\n");
            return;
        }
        match self.area {
            Some(a) => {
                for piece in clip::polyline(a, p) {
                    // one cut line can be larger than the cap on its own
                    #[cfg(feature = "png")]
                    if self.over_cap() {
                        break;
                    }
                    self.stroked(stroke_w, rgba, round, &piece);
                }
            }
            None => self.stroked(stroke_w, rgba, round, p),
        }
    }

    fn stroked(&mut self, stroke_w: f32, rgba: u32, round: bool, p: &[f32]) {
        self.body.push_str("<polyline fill=\"none\"");
        self.paint("stroke", rgba);
        self.attr("stroke-width", stroke_w);
        self.body
            .push_str(" stroke-linejoin=\"round\" stroke-linecap=\"");
        self.body.push_str(if round { "round" } else { "butt" });
        self.body.push_str("\" points=\"");
        self.points(p);
        self.body.push_str("\"/>\n");
    }

    fn polygon(&mut self, rgba: u32, p: &[f32]) {
        let cut;
        let p = match self.area {
            Some(a) => {
                cut = clip::polygon(a, p);
                &cut[..]
            }
            None => p,
        };
        if p.len() < 6 {
            return;
        }
        self.body.push_str("<polygon");
        self.paint("fill", rgba);
        self.body.push_str(" points=\"");
        self.points(p);
        self.body.push_str("\"/>\n");
    }

    /// A ring slice as a path; a sweep over half a turn is two arcs, since one cannot close a
    /// circle. The web writer does the same sums, so both write the same bytes.
    fn arc(
        &mut self,
        [cx, cy]: [f32; 2],
        [inner, outer]: [f32; 2],
        [start, end]: [f32; 2],
        rgba: u32,
    ) {
        let sweep = f64::from(end) - f64::from(start);
        if outer <= 0.0 || sweep <= 0.0 {
            return;
        }
        // a curve cannot be cut like a line; the core's pies lie inside the picture. The inner
        // radius is checked too: hand-made bytes can make it the larger one
        #[cfg(feature = "png")]
        if self.area.is_some_and(|a| {
            let r = outer.max(inner);
            !(clip::inside(a, cx - r, cy - r) && clip::inside(a, cx + r, cy + r))
        }) {
            self.failed.get_or_insert(ExportError::TooLarge);
            return;
        }
        let parts: u8 = if sweep > core::f64::consts::PI { 2 } else { 1 };
        let at = |r: f32, i: u8| {
            let a = f64::from(start) + sweep * f64::from(i) / f64::from(parts);
            [
                (f64::from(cx) + f64::from(r) * math::cos(a)) as f32,
                (f64::from(cy) + f64::from(r) * math::sin(a)) as f32,
            ]
        };
        self.body.push_str("<path");
        self.paint("fill", rgba);
        self.body.push_str(" d=\"M");
        self.points(&at(outer, 0));
        for i in 1..=parts {
            self.arc_to(outer, '1', at(outer, i));
        }
        self.body.push('L');
        if inner > 0.0 {
            self.points(&at(inner, parts));
            for i in (0..parts).rev() {
                self.arc_to(inner, '0', at(inner, i));
            }
        } else {
            self.points(&[cx, cy]);
        }
        self.body.push_str("Z\"/>\n");
    }

    /// One SVG arc command of radius `r` to `to`; `sweep` is '1' clockwise.
    fn arc_to(&mut self, r: f32, sweep: char, to: [f32; 2]) {
        self.body.push('A');
        self.points(&[r, r]);
        self.body.push_str(" 0 0 ");
        self.body.push(sweep);
        self.body.push(' ');
        self.points(&to);
    }

    /// `x,y` pairs separated by spaces.
    fn points(&mut self, p: &[f32]) {
        for (i, [x, y]) in p.as_chunks::<2>().0.iter().enumerate() {
            if i > 0 {
                self.body.push(' ');
            }
            self.n(*x);
            self.body.push(',');
            self.n(*y);
        }
    }

    fn text(&mut self, x: f32, y: f32, size: f32, rgba: u32, flags: u32, s: &str) {
        if s.is_empty() {
            return;
        }
        #[cfg(feature = "png")]
        if let Some(fonts) = self.fonts {
            return self.runs(fonts, [x, y], size, rgba, flags, s);
        }
        let dir = (flags >> 4) & 3;
        let rtl = dir == 2;
        // text-anchor start and end flip under direction rtl; keep the physical edge
        let anchor = match (flags & 3, rtl) {
            (1, _) => "middle",
            (2, false) | (0 | 3, true) => "end",
            _ => "start",
        };
        let baseline = [
            "text-before-edge",
            "central",
            "alphabetic",
            "text-after-edge",
        ][((flags >> 2) & 3) as usize];
        self.body.push_str("<text");
        self.attr("x", x);
        self.attr("y", y);
        self.attr("font-size", size);
        self.body.push_str(" font-family=\"");
        text(self.family, &mut self.body);
        self.body.push('"');
        self.paint("fill", rgba);
        self.body.push_str(&format!(
            " text-anchor=\"{anchor}\" dominant-baseline=\"{baseline}\""
        ));
        match dir {
            1 => self.body.push_str(" direction=\"ltr\""),
            2 => self.body.push_str(" direction=\"rtl\""),
            _ => {}
        }
        self.body.push_str(" xml:space=\"preserve\">");
        text(s, &mut self.body);
        self.body.push_str("</text>\n");
    }

    /// One `<text>` per run, placed by the widths the fonts measure. Anchors are the physical
    /// left edge: the drawing library ignores `direction`.
    #[cfg(feature = "png")]
    fn runs(
        &mut self,
        fonts: &FontSet,
        [x, y]: [f32; 2],
        size: f32,
        rgba: u32,
        flags: u32,
        label: &str,
    ) {
        self.label_bytes = self.label_bytes.saturating_add(label.len());
        if label.len() > MAX_LABEL || self.label_bytes > MAX_LABEL_BYTES || size > self.margin / 4.0
        {
            self.failed.get_or_insert(ExportError::TooLarge);
            return;
        }
        // anchored this far out, no letter reaches the picture
        if self.area.is_some_and(|a| !clip::inside(a, x, y)) {
            return;
        }
        let label = normalise(label);
        let (runs, missing) = fonts.runs(&label);
        if let Some(c) = missing {
            self.failed.get_or_insert(ExportError::MissingGlyph(c));
            return;
        }
        let width: f32 = runs.iter().map(|r| r.width_em).sum::<f32>() * size;
        let mut x = x - width
            * match flags & 3 {
                1 => 0.5,
                2 => 1.0,
                _ => 0.0,
            };
        let (a, d) = fonts.ascent_descent();
        let n = a + d;
        let y = y + size
            * match (flags >> 2) & 3 {
                0 => a / n,
                1 => (a - d) / (2.0 * n),
                2 => 0.0,
                _ => -d / n,
            };
        for run in runs {
            if self.over_cap() {
                break;
            }
            if !run.text.chars().all(char::is_whitespace) {
                self.body.push_str("<text");
                self.attr("x", x);
                self.attr("y", y);
                self.attr("font-size", size);
                self.body
                    .push_str(&format!(" font-family=\"f{}\"", run.font));
                self.paint("fill", rgba);
                self.body.push_str(
                    " text-anchor=\"start\" dominant-baseline=\"alphabetic\" xml:space=\"preserve\">",
                );
                // marks keep brackets and other neutrals right to left when the library reorders
                let mark = if run.rtl { "\u{200f}" } else { "" };
                self.body.push_str(mark);
                text(run.text, &mut self.body);
                self.body.push_str(mark);
                self.body.push_str("</text>\n");
            }
            x += run.width_em * size;
        }
    }
}

#[cfg(all(test, feature = "png"))]
mod raster_tests {
    use super::*;
    use oviyan_core::dl::Builder;
    use oviyan_core::dl::ops::{HAlign, VAlign};

    fn list(label: &str, h: HAlign, v: VAlign) -> Vec<u8> {
        let mut b = Builder::new();
        b.reset(200.0, 60.0, 1.0);
        b.text(100.0, 30.0, 20.0, 0x000000FF, 0, h, v, label);
        b.finish().to_owned()
    }

    fn draw(list: &[u8], fonts: &FontSet) -> Result<String, ExportError> {
        let part = Part {
            list,
            x: 0.0,
            y: 0.0,
            clip: None,
        };
        raster_svg(&[part], &Options::default(), fonts, Target::Png(1.0))
    }

    /// The value of `name` in every `<text>` element.
    fn attrs(svg: &str, name: &str) -> Vec<String> {
        svg.split("<text")
            .skip(1)
            .map(|t| {
                let head = &t[..t.find('>').unwrap()];
                let from = head.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
                head[from..].split('"').next().unwrap().to_string()
            })
            .collect()
    }

    fn arabic() -> FontSet {
        let mut f = FontSet::new();
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/chart/e2e/fixtures"
        );
        f.add(std::fs::read(format!("{dir}/noto-arabic.ttf")).unwrap())
            .unwrap();
        f
    }

    #[test]
    fn each_vertical_alignment_moves_the_baseline_by_the_first_fonts_metrics() {
        let fonts = FontSet::new();
        let (a, d) = fonts.ascent_descent();
        let n = a + d;
        for (v, shift) in [
            (VAlign::Top, 20.0 * a / n),
            (VAlign::Middle, 20.0 * (a - d) / (2.0 * n)),
            (VAlign::Baseline, 0.0),
            (VAlign::Bottom, -20.0 * d / n),
        ] {
            let svg = draw(&list("Hi", HAlign::Left, v), &fonts).unwrap();
            let y: f32 = attrs(&svg, "y")[0].parse().unwrap();
            assert!((y - (30.0 + shift)).abs() < 0.01, "{y} {shift}");
            assert_eq!(attrs(&svg, "dominant-baseline"), ["alphabetic"]);
        }
    }

    #[test]
    fn a_mixed_label_is_one_text_element_per_run_placed_from_its_own_width() {
        let fonts = arabic();
        let label = "Sensor \u{633}\u{646}\u{633}\u{648}\u{631}";
        let svg = draw(&list(label, HAlign::Center, VAlign::Middle), &fonts).unwrap();
        assert!(!svg.contains("<tspan"));
        assert_eq!(attrs(&svg, "font-family"), ["f0", "f2"]);
        assert_eq!(attrs(&svg, "text-anchor"), ["start", "start"]);
        for t in svg.split("<text").skip(1) {
            assert!(!t[..t.find('>').unwrap()].contains("direction"), "{t}");
        }
        let x: f32 = attrs(&svg, "x")[0].parse().unwrap();
        let width = oviyan_core::text::TextMeasurer::measure(&fonts, label, 20.0);
        assert!((x - (100.0 - width / 2.0)).abs() < 0.01, "{x} {width}");
    }

    #[test]
    fn markup_is_escaped_and_a_missing_glyph_is_an_error() {
        let fonts = FontSet::new();
        let svg = draw(&list("<&\"", HAlign::Left, VAlign::Middle), &fonts).unwrap();
        assert!(svg.contains("&lt;&amp;&quot;"), "{svg}");
        assert_eq!(
            draw(&list("a\u{1f44d}", HAlign::Left, VAlign::Middle), &fonts),
            Err(ExportError::MissingGlyph('\u{1f44d}'))
        );
    }

    /// One drawing step can write more than the cap on its own.
    #[test]
    fn a_picture_over_the_text_cap_is_refused_even_from_one_step() {
        let rects = vec![[1234.5, 1234.5, 1234.5, 1234.5]; 900_000];
        let mut b = Builder::new();
        b.reset(200.0, 60.0, 1.0);
        b.rect_batch(0.0, &rects, 0x000000FF);
        let list = b.finish().to_owned();
        assert_eq!(draw(&list, &FontSet::new()), Err(ExportError::TooLarge));
    }

    /// The builder holds a list to 64 KiB of labels; hand-made bytes, or many parts, are not held.
    /// Every letter costs shaping, and in a PDF an outline of its own.
    #[test]
    fn labels_are_limited_over_the_whole_picture() {
        let fonts = FontSet::new();
        let mut w = Writer {
            prefix: "p",
            family: "f",
            defs: String::new(),
            body: String::new(),
            clips: 0,
            area: None,
            margin: MARGIN_PX,
            pixels: 0.0,
            fonts: Some(&fonts),
            failed: None,
            label_bytes: MAX_LABEL_BYTES - 3,
        };
        w.text(0.0, 0.0, 12.0, 0xff, 0, "abc");
        assert_eq!(w.failed, None);
        w.body.clear();
        w.text(0.0, 0.0, 12.0, 0xff, 0, "d");
        assert_eq!(w.failed, Some(ExportError::TooLarge));
        assert!(w.body.is_empty());
    }

    /// Cutting one polyline can make hundreds of thousands of them.
    #[test]
    fn one_cut_polyline_stops_at_the_text_cap() {
        let fonts = FontSet::new();
        let mut w = Writer {
            prefix: "p",
            family: "f",
            defs: String::new(),
            body: String::new(),
            clips: 0,
            area: Some([0.0, 0.0, 100.0, 100.0]),
            margin: MARGIN_PX,
            pixels: 0.0,
            fonts: Some(&fonts),
            failed: None,
            label_bytes: 0,
        };
        let points: Vec<f32> = (0..1_200_000)
            .flat_map(|i| match i % 4 {
                0 => [10.0, 50.0],
                2 => [90.0, 50.0],
                _ => [50.0, 1.0e9],
            })
            .collect();
        w.polyline(1.0, 0xff, false, &points);
        assert_eq!(w.failed, Some(ExportError::TooLarge));
        assert!(w.body.len() < MAX_RASTER_SVG + 1000, "{}", w.body.len());
    }

    /// Each open clip costs the drawing library a layer as large as the picture.
    #[test]
    fn deeply_nested_clips_are_refused() {
        let nested = |depth: usize| {
            let mut b = Builder::new();
            b.reset(200.0, 60.0, 1.0);
            for _ in 0..depth {
                b.clip_rect(0.0, 0.0, 200.0, 60.0);
            }
            for _ in 0..depth {
                b.restore();
            }
            draw(&b.finish().to_owned(), &FontSet::new())
        };
        assert!(nested(4).is_ok());
        assert_eq!(nested(5), Err(ExportError::TooLarge));
    }

    /// The limit leaves room for every chart the core lays out.
    #[test]
    fn every_core_golden_is_within_the_limits() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../oviyan-core/tests/golden");
        let mut seen = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "bin") {
                continue;
            }
            seen += 1;
            let got = draw(&std::fs::read(&path).unwrap(), &FontSet::new());
            assert_ne!(got, Err(ExportError::TooLarge), "{path:?}");
        }
        assert!(seen > 20, "{seen}");
    }

    #[test]
    fn the_public_writer_is_unchanged() {
        let list = include_bytes!("../../oviyan-core/tests/golden/line_basic.bin");
        let part = Part {
            list,
            x: 0.0,
            y: 0.0,
            clip: None,
        };
        let golden = include_str!("../tests/golden/line_basic.svg").replace("\r\n", "\n");
        assert_eq!(svg(&[part], &Options::default()).unwrap(), golden);
    }
}
