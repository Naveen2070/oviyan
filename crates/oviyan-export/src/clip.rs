//! Cuts geometry to a box, for PNG and PDF: the drawing library panics on points hundreds of
//! millions of pixels away, which one wild value on a pinned axis is enough to make. The box lies
//! well outside the picture, so nothing visible changes.

/// `[left, top, right, bottom]`.
pub(crate) type Area = [f32; 4];

pub(crate) fn inside(a: Area, x: f32, y: f32) -> bool {
    x >= a[0] && y >= a[1] && x <= a[2] && y <= a[3]
}

/// `x, y, w, h` with the part outside the box removed; `w` and `h` are not negative.
pub(crate) fn rect(a: Area, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (x1, y1) = (x + w, y + h);
    if inside(a, x, y) && inside(a, x1, y1) {
        return (x, y, w, h);
    }
    let (l, r) = (x.clamp(a[0], a[2]), x1.clamp(a[0], a[2]));
    let (t, b) = (y.clamp(a[1], a[3]), y1.clamp(a[1], a[3]));
    (l, t, r - l, b - t)
}

/// The part of a segment inside the box, if any (Liang-Barsky).
pub(crate) fn segment(area: Area, p: [f32; 2], q: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    if inside(area, p[0], p[1]) && inside(area, q[0], q[1]) {
        return Some((p, q));
    }
    let (x, y) = (f64::from(p[0]), f64::from(p[1]));
    let (dx, dy) = (f64::from(q[0]) - x, f64::from(q[1]) - y);
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (d, room) in [
        (-dx, x - f64::from(area[0])),
        (dx, f64::from(area[2]) - x),
        (-dy, y - f64::from(area[1])),
        (dy, f64::from(area[3]) - y),
    ] {
        if d == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if d < 0.0 {
            from = from.max(room / d);
        } else {
            to = to.min(room / d);
        }
    }
    let at = |t: f64| {
        [
            ((x + t * dx) as f32).clamp(area[0], area[2]),
            ((y + t * dy) as f32).clamp(area[1], area[3]),
        ]
    };
    (from <= to).then(|| (at(from), at(to)))
}

/// A polyline as the pieces of it inside the box.
pub(crate) fn polyline(area: Area, points: &[f32]) -> Vec<Vec<f32>> {
    let pairs = points.as_chunks::<2>().0;
    let mut pieces: Vec<Vec<f32>> = Vec::new();
    for (&p, &q) in pairs.iter().zip(pairs.iter().skip(1)) {
        let Some((a, b)) = segment(area, p, q) else {
            continue;
        };
        match pieces.last_mut() {
            Some(piece) if piece.ends_with(&a) => piece.extend(b),
            _ => pieces.push(vec![a[0], a[1], b[0], b[1]]),
        }
    }
    pieces
}

/// A polygon cut to the box, one edge of it at a time (Sutherland-Hodgman).
pub(crate) fn polygon(area: Area, points: &[f32]) -> Vec<f32> {
    let mut pairs = points.as_chunks::<2>().0.to_vec();
    if pairs.iter().all(|p| inside(area, p[0], p[1])) {
        return points.to_vec();
    }
    // (axis, limit, +1 to keep what is above the limit, -1 below)
    for (axis, limit, side) in [
        (0, area[0], 1.0),
        (1, area[1], 1.0),
        (0, area[2], -1.0),
        (1, area[3], -1.0),
    ] {
        let keep = |p: &[f32; 2]| (p[axis] - limit) * side >= 0.0;
        let mut out = Vec::with_capacity(pairs.len() + 4);
        for (i, p) in pairs.iter().enumerate() {
            let prev = &pairs[(i + pairs.len() - 1) % pairs.len()];
            if keep(p) != keep(prev) {
                let t = (f64::from(limit) - f64::from(prev[axis]))
                    / (f64::from(p[axis]) - f64::from(prev[axis]));
                let other = 1 - axis;
                let mut cut = [limit; 2];
                cut[other] = (f64::from(prev[other])
                    + t * (f64::from(p[other]) - f64::from(prev[other])))
                    as f32;
                out.push(cut);
            }
            if keep(p) {
                out.push(*p);
            }
        }
        pairs = out;
    }
    pairs.into_iter().flatten().collect()
}
