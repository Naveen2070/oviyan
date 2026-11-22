//! Min/max pyramid. Task 5 rewrites this on top of `scan`.

/// Min/max pyramid over y: level k (k >= 1) holds, per full block of 2^k points, the indices of the
/// block's min and max. Built once per DATA change and extended on append; a query then reads about
/// one block per pixel column instead of scanning every point in it.
// ponytail: stores u32 indices (8 B/pt total) so emitted x is exact; fan-out is 2, an 8/16-ary tree
// would build faster if build time shows up in profiles.
#[derive(Default)]
pub struct Pyramid {
    levels: Vec<Vec<[u32; 2]>>, // levels[k-1][block] = [min_idx, max_idx]
}

impl Pyramid {
    pub fn new(y: &[f32]) -> Self {
        let mut p = Pyramid::default();
        p.extend(y);
        p
    }

    /// Call after `y` grew by appending (existing values must be unchanged).
    /// Only blocks that became full are computed: O(new points) amortized.
    pub fn extend(&mut self, y: &[f32]) {
        let mut k = 1;
        while y.len() >> k > 0 {
            if self.levels.len() < k {
                self.levels.push(Vec::new());
            }
            for b in self.levels[k - 1].len()..(y.len() >> k) {
                let node = if k == 1 {
                    let (i, j) = (2 * b, 2 * b + 1);
                    [
                        if y[j] < y[i] { j } else { i } as u32,
                        if y[j] > y[i] { j } else { i } as u32,
                    ]
                } else {
                    let prev = &self.levels[k - 2];
                    let (l, r) = (prev[2 * b], prev[2 * b + 1]);
                    [
                        if y[r[0] as usize] < y[l[0] as usize] {
                            r[0]
                        } else {
                            l[0]
                        },
                        if y[r[1] as usize] > y[l[1] as usize] {
                            r[1]
                        } else {
                            l[1]
                        },
                    ]
                };
                self.levels[k - 1].push(node);
            }
            k += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(n: usize, seed: u32) -> (Vec<f64>, Vec<f32>) {
        // pseudo-random, tie-free; odd n exercises partial blocks
        let mut s = seed;
        let y = (0..n)
            .map(|i| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 8) as f32 / 16_777_216.0 + i as f32 * 1e-9
            })
            .collect();
        ((0..n).map(|i| i as f64).collect(), y)
    }

    #[test]
    fn extend_equals_rebuild() {
        let (_, y) = series(70_001, 7);
        let mut p = Pyramid::new(&y[..1]);
        for cut in [2, 3, 100, 4_097, 33_333, 70_001] {
            p.extend(&y[..cut]);
            assert_eq!(
                p.levels,
                Pyramid::new(&y[..cut]).levels,
                "after appending to {cut}"
            );
        }
    }
}
