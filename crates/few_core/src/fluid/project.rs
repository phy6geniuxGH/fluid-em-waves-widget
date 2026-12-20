use super::{paired_rows, rows, Domain};
use rayon::prelude::*;

// Each color owns a compact half-width plane with one ghost row/column
// on each side. Solid and isolated cells have zero inverse degree.
type Pair = [Vec<f32>; 2];
pub(super) struct Pressure {
    pub q: Vec<f32>,
    p: Pair,
    rhs: Pair,
    inv: Pair,
    stride: usize,
    scratch: Vec<Pair>,
    previous: Vec<f32>,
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
            scratch: vec![],
            previous: vec![],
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
        let [red_rhs, black_rhs] = &mut self.rhs;
        paired_rows(
            &mut red_rhs[stride..len - stride],
            &mut black_rhs[stride..len - stride],
            stride,
            parallel,
            |y, red, black| {
                let pair = [red, black];
                let top = if y + 1 == d.h { 0 } else { (y + 1) * d.w };
                for x in 0..d.w {
                    let k = y * d.w + x;
                    let right = if x + 1 == d.w { y * d.w } else { k + 1 };
                    pair[(x + y) & 1][1 + x / 2] = (u[right] - u[k]) + (v[top + x] - v[k]);
                }
            },
        );
        if !warm {
            for p in &mut self.p {
                p.fill(0.);
            }
        }
        let mut remaining = sweeps;
        if parallel && !d.periodic_y && d.h >= 128 && sweeps >= BLOCK {
            // A preceding unblocked sweep can leave the last black halo stale.
            if warm && d.periodic_x {
                for row in self.p[1].chunks_exact_mut(stride) {
                    row[0] = row[stride - 2];
                    row[stride - 1] = row[1];
                }
            }
            self.blocked(d, sweeps / BLOCK);
            remaining %= BLOCK;
        }
        for _ in 0..remaining {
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
        rows(&mut self.q, d.w, parallel, |y, row| {
            let start = (y + 1) * stride + 1;
            for (x, q) in row.iter_mut().enumerate() {
                *q = self.p[(x + y) & 1][start + x / 2];
            }
        });
        paired_rows(u, v, d.w, parallel, |y, u, v| {
            let bottom = if y == 0 {
                (d.h - 1) * d.w
            } else {
                (y - 1) * d.w
            };
            for x in 0..d.w {
                let k = y * d.w + x;
                if d.west[k] {
                    let left = if x == 0 { k + d.w - 1 } else { k - 1 };
                    u[x] -= self.q[k] - self.q[left];
                }
                if d.south[k] {
                    v[x] -= self.q[k] - self.q[bottom + x];
                }
            }
        });
    }

    // Each half-sweep depends only on the opposite color one row away.
    // Start from black with a 2*BLOCK halo and shrink it by one row per
    // color. Only the central rows are published at each synchronization.
    fn blocked(&mut self, d: &Domain, blocks: usize) {
        let stride = self.stride;
        let len = self.p[0].len();
        let [red, black] = &mut self.p;
        self.scratch.resize_with(d.h.div_ceil(HEIGHT), || {
            std::array::from_fn(|_| vec![0.; stride * (HEIGHT + 4 * BLOCK + 2)])
        });
        self.previous.resize(len, 0.);
        let previous = &mut self.previous;
        let scratch = &mut self.scratch;
        for _ in 0..blocks {
            std::mem::swap(black, previous);
            red[stride..len - stride]
                .par_chunks_mut(HEIGHT * stride)
                .zip(black[stride..len - stride].par_chunks_mut(HEIGHT * stride))
                .zip(scratch.par_iter_mut())
                .enumerate()
                .for_each(|(band, ((out_r, out_b), [r, b]))| {
                    let start = band * HEIGHT;
                    let end = start + out_r.len() / stride;
                    let base = start.saturating_sub(2 * BLOCK);
                    let limit = (end + 2 * BLOCK).min(d.h);
                    let count = (limit - base + 2) * stride;
                    b[..count].copy_from_slice(&previous[base * stride..base * stride + count]);
                    for pass in 0..2 * BLOCK {
                        let c = pass % 2;
                        let halo = 2 * BLOCK - 1 - pass;
                        let (dst, src) = if c == 0 {
                            (&mut *r, &mut *b)
                        } else {
                            (&mut *b, &mut *r)
                        };
                        for y in start.saturating_sub(halo)..(end + halo).min(d.h) {
                            let i = (y - base + 1) * stride;
                            let j = (y + 1) * stride + 1;
                            let n = stride - 2;
                            let row = &mut dst[i..i + stride];
                            let left = i + ((y + c) & 1);
                            let w = &src[left..left + n];
                            let e = &src[left + 1..left + 1 + n];
                            let s = &src[i + 1 - stride..i + 1 - stride + n];
                            let t = &src[i + 1 + stride..i + 1 + stride + n];
                            let rhs = &self.rhs[c][j..j + n];
                            let inv = &self.inv[c][j..j + n];
                            for (k, q) in row[1..=n].iter_mut().enumerate() {
                                *q = ((w[k] + e[k]) + (s[k] + t[k]) - rhs[k]) * inv[k];
                            }
                            if d.periodic_x {
                                row[0] = row[n];
                                row[n + 1] = row[1];
                            }
                        }
                    }
                    let offset = (start - base + 1) * stride;
                    out_r.copy_from_slice(&r[offset..offset + out_r.len()]);
                    out_b.copy_from_slice(&b[offset..offset + out_b.len()]);
                });
        }
    }
}
const HEIGHT: usize = 32;
const BLOCK: usize = 5;
