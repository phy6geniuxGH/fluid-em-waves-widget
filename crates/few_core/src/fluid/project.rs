use super::{rows, Domain};

// Each color owns a compact half-width plane with one ghost row/column
// on each side. Solid and isolated cells have zero inverse degree.
type Pair = [Vec<f32>; 2];
pub(super) struct Pressure {
    pub q: Vec<f32>,
    p: Pair,
    rhs: Pair,
    inv: Pair,
    stride: usize,
}
impl Pressure {
    pub fn new(w: usize, h: usize) -> Self {
        let stride = w.div_ceil(2) + 2;
        let pair = || std::array::from_fn(|_| vec![0.; stride * (h + 2)]);
        Self {
            q: vec![0.; w * h],
            p: pair(),
            rhs: pair(),
            inv: pair(),
            stride,
        }
    }
    fn index(&self, d: &Domain, k: usize) -> (usize, usize) {
        let (x, y) = (k % d.w, k / d.w);
        ((x + y) & 1, (y + 1) * self.stride + 1 + x / 2)
    }
    pub fn rebuild(&mut self, d: &Domain) {
        self.q.fill(0.);
        for p in &mut self.p {
            p.fill(0.);
        }
        for k in 0..self.q.len() {
            let [_, r, _, t] = d.neighbors(k);
            let degree = d.west[k] as u8 + d.west[r] as u8 + d.south[k] as u8 + d.south[t] as u8;
            let (c, j) = self.index(d, k);
            self.inv[c][j] = if degree == 0 { 0. } else { 1. / degree as f32 };
        }
    }

    pub fn solve(
        &mut self,
        d: &Domain,
        u: &mut [f32],
        v: &mut [f32],
        sweeps: usize,
        parallel: bool,
        warm: bool,
    ) {
        let stride = self.stride;
        let len = self.p[0].len();
        for k in 0..self.q.len() {
            let (c, j) = self.index(d, k);
            self.rhs[c][j] = d.divergence(u, v, k);
        }
        if !warm {
            for p in &mut self.p {
                p.fill(0.);
            }
        }
        for _ in 0..sweeps {
            for color in 0..2 {
                let (red, black) = self.p.split_at_mut(1);
                let (dst, src) = if color == 0 {
                    (&mut red[0], &mut black[0])
                } else {
                    (&mut black[0], &mut red[0])
                };
                if d.periodic_x {
                    for row in src.chunks_exact_mut(stride) {
                        row[0] = row[stride - 2];
                        row[stride - 1] = row[1];
                    }
                }
                if d.periodic_y {
                    src.copy_within(stride..2 * stride, len - stride);
                    src.copy_within(len - 2 * stride..len - stride, 0);
                }
                let inv = &self.inv[color];
                let rhs = &self.rhs[color];
                rows(
                    &mut dst[stride..len - stride],
                    stride,
                    parallel,
                    |y, row| {
                        let start = (y + 1) * stride + 1;
                        let left = start - 1 + ((y + color) & 1);
                        let n = stride - 2;
                        let strip = |i: usize| &src[i..i + n];
                        let (w, e, s, t) = (
                            strip(left),
                            strip(left + 1),
                            strip(start - stride),
                            strip(start + stride),
                        );
                        let b = &rhs[start..start + n];
                        let degree = &inv[start..start + n];
                        for (j, q) in row[1..=n].iter_mut().enumerate() {
                            *q = ((w[j] + e[j]) + (s[j] + t[j]) - b[j]) * degree[j];
                        }
                    },
                );
            }
        }
        for k in 0..self.q.len() {
            let (c, j) = self.index(d, k);
            self.q[k] = self.p[c][j];
        }
        for k in 0..self.q.len() {
            let [l, _, b, _] = d.neighbors(k);
            if d.west[k] {
                u[k] -= self.q[k] - self.q[l];
            }
            if d.south[k] {
                v[k] -= self.q[k] - self.q[b];
            }
        }
    }
}
