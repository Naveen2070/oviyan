use crate::escape::{colour, num, text};
use crate::{ExportError, Options, Part};
use oviyan_core::dl::{Decoded, Op, decode};
use oviyan_core::math;

/// Writes the parts, in order, as one SVG string. Every part is validated first; on any error
/// nothing is returned. See `docs/svg-export.md`.
pub fn svg(parts: &[Part], options: &Options) -> Result<String, ExportError> {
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

    let mut w_ = Writer {
        prefix: &options.id_prefix,
        family: &options.font_family,
        defs: String::new(),
        body: String::new(),
        clips: 0,
    };
    for (p, d) in parts.iter().zip(&decoded) {
        w_.part(p, d);
    }

    let (mut ws, mut hs) = (String::new(), String::new());
    num(w, &mut ws);
    num(h, &mut hs);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ws}\" height=\"{hs}\" viewBox=\"0 0 {ws} {hs}\" direction=\"ltr\">\n<defs>\n{}</defs>\n{}</svg>\n",
        w_.defs, w_.body
    ))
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
            match op {
                Op::ClipRect { x, y, w, h } => {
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
                    if *stroke_w > 0.0 {
                        self.body.push_str("<line");
                        for (k, v) in [("x1", x0), ("y1", y0), ("x2", x1), ("y2", y1)] {
                            self.attr(k, *v);
                        }
                        self.paint("stroke", *rgba);
                        self.attr("stroke-width", *stroke_w);
                        self.body.push_str(" stroke-linecap=\"butt\"/>\n");
                    }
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

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, rgba: u32) {
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        if w == 0.0 || h == 0.0 {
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
        let pairs: Vec<(f32, f32)> = p.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect();
        if round && pairs.iter().all(|q| *q == pairs[0]) {
            // a dot: the player draws this as a round cap on a zero-length stroke
            self.body.push_str("<circle");
            self.attr("cx", pairs[0].0);
            self.attr("cy", pairs[0].1);
            self.attr("r", stroke_w / 2.0);
            self.paint("fill", rgba);
            self.body.push_str("/>\n");
            return;
        }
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
}
