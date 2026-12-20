use super::{paired_rows, rows, Domain, Fluid, DT};

#[derive(Clone, Copy)]
enum Location {
    West,
    South,
    Center,
}

impl Domain {
    #[inline]
    fn sample(&self, a: &[f32], mut x: f32, mut y: f32, loc: Location) -> f32 {
        // Interior interpolation needs neither boundary mapping nor modulo.
        if x >= 0.
            && y >= 0.
            && x < (self.w - 1) as f32
            && y < (self.h - 1) as f32
            && !(self.obstacles && matches!(loc, Location::Center))
        {
            let (i, j) = (x as usize, y as usize);
            let (u, v) = (x - i as f32, y - j as f32);
            let k = j * self.w + i;
            let low = a[k] * (1. - u) + a[k + 1] * u;
            let high = a[k + self.w] * (1. - u) + a[k + self.w + 1] * u;
            return low * (1. - v) + high * v;
        }
        if self.periodic_x {
            if x < 0. || x >= self.w as f32 {
                x = x.rem_euclid(self.w as f32);
            }
        } else {
            x = x.clamp(0., (self.w - 1) as f32);
        }
        if self.periodic_y {
            y = y.rem_euclid(self.h as f32);
        } else {
            y = y.clamp(0., (self.h - 1) as f32);
        }
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f32, y - j as f32);
        let (i, j) = (
            if self.periodic_x && i == self.w { 0 } else { i },
            if self.periodic_y && j == self.h { 0 } else { j },
        );
        let r = if self.periodic_x && i + 1 == self.w {
            0
        } else {
            (i + 1).min(self.w - 1)
        };
        let t = if self.periodic_y && j + 1 == self.h {
            0
        } else {
            (j + 1).min(self.h - 1)
        };
        let (ll, lr, ul, ur) = (
            j * self.w + i,
            j * self.w + r,
            t * self.w + i,
            t * self.w + r,
        );
        if self.obstacles && matches!(loc, Location::Center) {
            let (mut sum, mut weight) = (0., 0.);
            for (k, w) in [
                (ll, (1. - u) * (1. - v)),
                (ul, (1. - u) * v),
                (lr, u * (1. - v)),
                (ur, u * v),
            ] {
                if self.solid[k] == 0 {
                    sum += w * a[k];
                    weight += w;
                }
            }
            return if weight > 0. { sum / weight } else { 0. };
        }
        let low = a[ll] * (1. - u) + a[lr] * u;
        let high = a[ul] * (1. - u) + a[ur] * u;
        low * (1. - v) + high * v
    }

    // Visit face crossings in parametric order, including both axes at a corner.
    fn trace(&self, x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
        if self.obstacles {
            let (mut i, mut j) = (x as i32, y as i32);
            let next = |cell: i32, pos: f32, delta: f32| {
                if delta == 0. {
                    f32::INFINITY
                } else {
                    ((cell + i32::from(delta > 0.)) as f32 - pos) / delta
                }
            };
            // Bound traversal even for extreme externally supplied velocities.
            // Return the departure cell rather than jumping over unchecked solids.
            for _ in 0..=2 * (self.w + self.h) {
                let tx = next(i, x, dx);
                let ty = next(j, y, dy);
                let t = tx.min(ty);
                if t >= 1. {
                    return (x + dx, y + dy);
                }
                if tx <= ty {
                    i += dx.signum() as i32;
                }
                if ty <= tx {
                    j += dy.signum() as i32;
                }
                let ix = if self.periodic_x {
                    i.rem_euclid(self.w as i32) as usize
                } else {
                    i.clamp(0, self.w as i32 - 1) as usize
                };
                let jy = if self.periodic_y {
                    j.rem_euclid(self.h as i32) as usize
                } else {
                    j.clamp(0, self.h as i32 - 1) as usize
                };
                if self.solid[jy * self.w + ix] != 0 {
                    return (x + dx * t, y + dy * t);
                }
            }
            return (x, y);
        }
        (x + dx, y + dy)
    }

    fn advect(
        &self,
        u: &[f32],
        v: &[f32],
        field: &[f32],
        out: &mut [f32],
        loc: Location,
        parallel: bool,
    ) {
        let (ox, oy) = match loc {
            Location::West => (0., 0.5),
            Location::South => (0.5, 0.),
            Location::Center => (0.5, 0.5),
        };
        let velocity = |x, y| {
            (
                self.sample(u, x, y - 0.5, Location::West),
                self.sample(v, x - 0.5, y, Location::South),
            )
        };
        rows(out, self.w, parallel, |j, row| {
            for (i, value) in row.iter_mut().enumerate() {
                let (x, y) = (i as f32 + ox, j as f32 + oy);
                let k = j * self.w + i;
                let (a, b) = match loc {
                    Location::West => (u[k], self.sample(v, x - 0.5, y, Location::South)),
                    Location::South => (self.sample(u, x, y - 0.5, Location::West), v[k]),
                    // Cell centers are exactly halfway between staggered faces.
                    Location::Center if i + 1 < self.w && j + 1 < self.h => (
                        u[k] * 0.5 + u[k + 1] * 0.5,
                        v[k] * 0.5 + v[k + self.w] * 0.5,
                    ),
                    Location::Center => velocity(x, y),
                };
                // A face trace can also enter the adjacent cell at time zero
                // when that face is open. Longer traces need full traversal.
                let min_x = if ox == 0. && self.west[k] { -1. } else { -ox };
                let min_y = if oy == 0. && self.south[k] { -1. } else { -oy };
                let trace = |dx: f32, dy: f32| {
                    if dx >= min_x && dx < 1. - ox && dy >= min_y && dy < 1. - oy {
                        (x + dx, y + dy)
                    } else {
                        self.trace(x, y, dx, dy)
                    }
                };
                let (mx, my) = trace(-0.5 * DT * a, -0.5 * DT * b);
                let (a, b) = velocity(mx, my);
                let (sx, sy) = trace(-DT * a, -DT * b);
                *value = self.sample(field, sx - ox, sy - oy, loc);
            }
        });
    }
}
impl Fluid {
    pub fn advect_velocity(&mut self) {
        self.transport_velocity();
        self.speed_field();
    }

    pub(super) fn transport_velocity(&mut self) {
        self.domain.advect(
            &self.u,
            &self.v,
            &self.u,
            &mut self.temp_u,
            Location::West,
            self.parallel,
        );
        self.domain.advect(
            &self.u,
            &self.v,
            &self.v,
            &mut self.temp_v,
            Location::South,
            self.parallel,
        );
        std::mem::swap(&mut self.u, &mut self.temp_u);
        std::mem::swap(&mut self.v, &mut self.temp_v);
        self.clamp();
    }

    pub fn advect_dye(&mut self) {
        self.domain.advect(
            &self.u,
            &self.v,
            &self.dye,
            &mut self.temp_dye,
            Location::Center,
            self.parallel,
        );
        std::mem::swap(&mut self.dye, &mut self.temp_dye);
        if self.domain.obstacles {
            for (v, &m) in self.dye.iter_mut().zip(&self.domain.solid) {
                if m != 0 {
                    *v = 0.;
                }
            }
        }
    }

    pub(super) fn confine(&mut self) {
        if self.confinement == 0. {
            return;
        }
        let d = &self.domain;
        // Scratch dye holds vertex curl until dye advection.
        let z = &mut self.temp_dye;
        rows(z, d.w, self.parallel, |y, row| {
            let bottom = if y == 0 {
                (d.h - 1) * d.w
            } else {
                (y - 1) * d.w
            };
            for (x, curl) in row.iter_mut().enumerate() {
                let k = y * d.w + x;
                let l = if x == 0 { k + d.w - 1 } else { k - 1 };
                *curl = if (!d.periodic_y && y == 0) || (!d.periodic_x && x == 0) {
                    0.
                } else {
                    self.v[k] - self.v[l] - self.u[k] + self.u[bottom + x]
                };
            }
        });
        paired_rows(
            &mut self.temp_u,
            &mut self.temp_v,
            d.w,
            self.parallel,
            |y, u, v| {
                let bottom = if y == 0 {
                    (d.h - 1) * d.w
                } else {
                    (y - 1) * d.w
                };
                let top = if y + 1 == d.h { 0 } else { (y + 1) * d.w };
                for x in 0..d.w {
                    let k = y * d.w + x;
                    let l = if x == 0 { k + d.w - 1 } else { k - 1 };
                    let r = if x + 1 == d.w { y * d.w } else { k + 1 };
                    let dx = 0.5 * (z[r].abs() - z[l].abs());
                    let dy = 0.5 * (z[top + x].abs() - z[bottom + x].abs());
                    let norm = (dx * dx + dy * dy).sqrt();
                    let f = if norm > 1e-6 {
                        DT * self.confinement * z[k] / norm
                    } else {
                        0.
                    };
                    u[x] = dy * f;
                    v[x] = -dx * f;
                }
            },
        );
        paired_rows(&mut self.u, &mut self.v, d.w, self.parallel, |y, u, v| {
            let top = if y + 1 == d.h { 0 } else { (y + 1) * d.w };
            for x in 0..d.w {
                let k = y * d.w + x;
                let r = if x + 1 == d.w { y * d.w } else { k + 1 };
                u[x] = if d.west[k] {
                    u[x] + 0.5 * (self.temp_u[k] + self.temp_u[top + x])
                } else {
                    0.
                };
                v[x] = if d.south[k] {
                    v[x] + 0.5 * (self.temp_v[k] + self.temp_v[r])
                } else {
                    0.
                };
            }
        });
    }
}
