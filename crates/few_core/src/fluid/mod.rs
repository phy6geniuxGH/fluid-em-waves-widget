//! Unit-spaced staggered fluid grid. Each cell stores its west and south face
//! velocities. The opposite outer faces wrap or have zero normal velocity.
mod advect;
mod brush;
mod drivers;
mod project;

use crate::grid::{checked_area, FieldView};
use rayon::prelude::*;
use std::sync::OnceLock;

pub const SWEEPS: usize = 100;
pub const MAX_SPEED: f32 = 4.;
pub const MAX_RADIUS: u16 = 32;
pub const DT: f32 = 0.1;
pub const BAND: usize = 16;

#[derive(Clone, Copy, Debug)]
pub enum Component {
    U,
    V,
    Dye,
    Pressure,
    Speed,
}

struct Domain {
    w: usize,
    h: usize,
    periodic_x: bool,
    periodic_y: bool,
    solid: Vec<u8>,
    obstacles: bool,
    west: Vec<bool>,
    south: Vec<bool>,
}

impl Domain {
    fn neighbors(&self, k: usize) -> [usize; 4] {
        let x = k % self.w;
        let len = self.w * self.h;
        [
            if x == 0 { k + self.w - 1 } else { k - 1 },
            if x + 1 == self.w {
                k + 1 - self.w
            } else {
                k + 1
            },
            if k < self.w {
                k + len - self.w
            } else {
                k - self.w
            },
            if k + self.w >= len {
                k + self.w - len
            } else {
                k + self.w
            },
        ]
    }

    fn divergence(&self, u: &[f32], v: &[f32], k: usize) -> f32 {
        let [_, r, _, t] = self.neighbors(k);
        (u[r] - u[k]) + (v[t] - v[k])
    }
}

fn rows<T: Send>(
    values: &mut [T],
    width: usize,
    parallel: bool,
    f: impl Fn(usize, &mut [T]) + Sync,
) {
    if parallel {
        values
            .par_chunks_mut(width * BAND)
            .enumerate()
            .for_each(|(band, chunk)| {
                for (y, row) in chunk.chunks_exact_mut(width).enumerate() {
                    f(band * BAND + y, row);
                }
            });
    } else {
        for (y, row) in values.chunks_exact_mut(width).enumerate() {
            f(y, row);
        }
    }
}

// A row pair belongs to one worker so both velocity components can be
// updated in a single traversal without synchronizing between components.
fn paired_rows(
    a: &mut [f32],
    b: &mut [f32],
    width: usize,
    parallel: bool,
    f: impl Fn(usize, &mut [f32], &mut [f32]) + Sync,
) {
    let band = |i: usize, a: &mut [f32], b: &mut [f32]| {
        for (j, (u, v)) in a
            .chunks_exact_mut(width)
            .zip(b.chunks_exact_mut(width))
            .enumerate()
        {
            f(i * BAND + j, u, v);
        }
    };
    if parallel {
        a.par_chunks_mut(width * BAND)
            .zip(b.par_chunks_mut(width * BAND))
            .enumerate()
            .for_each(|(i, (u, v))| band(i, u, v));
    } else {
        band(0, a, b);
    }
}

pub struct Fluid {
    domain: Domain,
    u: Vec<f32>,
    v: Vec<f32>,
    dye: Vec<f32>,
    speed: Vec<f32>,
    temp_u: Vec<f32>,
    temp_v: Vec<f32>,
    temp_dye: Vec<f32>,
    pressure: project::Pressure,
    pub confinement: f32,
    parallel: bool,
}

impl Fluid {
    pub fn new(w: usize, h: usize, periodic: bool) -> Result<Self, &'static str> {
        Self::new_with_boundaries(w, h, periodic, periodic)
    }

    pub(crate) fn new_with_boundaries(
        w: usize,
        h: usize,
        periodic_x: bool,
        periodic_y: bool,
    ) -> Result<Self, &'static str> {
        let len = checked_area(w, h).map_err(|_| "grid dimensions must be in 1..=2048")?;
        if (periodic_x && !w.is_multiple_of(2)) || (periodic_y && !h.is_multiple_of(2)) {
            return Err("periodic checkerboards require even dimensions");
        }
        let zeros = || vec![0.; len];
        let mut s = Self {
            domain: Domain {
                w,
                h,
                periodic_x,
                periodic_y,
                solid: vec![0; len],
                obstacles: false,
                west: vec![false; len],
                south: vec![false; len],
            },
            u: zeros(),
            v: zeros(),
            dye: zeros(),
            speed: zeros(),
            temp_u: zeros(),
            temp_v: zeros(),
            temp_dye: zeros(),
            pressure: project::Pressure::new(w, h),
            confinement: 0.,
            parallel: len > 128 * 128,
        };
        s.rebuild();
        Ok(s)
    }
    pub fn field(&self, component: Component) -> FieldView<'_> {
        let values = match component {
            Component::U => &self.u,
            Component::V => &self.v,
            Component::Dye => &self.dye,
            Component::Pressure => &self.pressure.q,
            Component::Speed => &self.speed,
        };
        FieldView {
            w: self.domain.w,
            h: self.domain.h,
            values,
        }
    }

    pub fn set_fields(&mut self, u: &[f32], v: &[f32], dye: &[f32]) -> Result<(), &'static str> {
        if [u, v, dye]
            .iter()
            .any(|a| a.len() != self.u.len() || a.iter().any(|x| !x.is_finite()))
        {
            return Err("fields must be finite and match the grid");
        }
        self.u.copy_from_slice(u);
        self.v.copy_from_slice(v);
        self.dye.copy_from_slice(dye);
        self.clamp();
        self.speed_field();
        Ok(())
    }

    pub fn set_obstacles(&mut self, mask: &[u8]) -> Result<(), &'static str> {
        if mask.len() != self.u.len() {
            return Err("mask size mismatch");
        }
        self.domain.solid.copy_from_slice(mask);
        self.rebuild();
        self.speed_field();
        Ok(())
    }

    fn rebuild(&mut self) {
        let d = &mut self.domain;
        d.obstacles = d.solid.iter().any(|&m| m != 0);
        for k in 0..self.u.len() {
            let [l, _, b, _] = d.neighbors(k);
            d.west[k] = (d.periodic_x || k % d.w != 0) && d.solid[k] == 0 && d.solid[l] == 0;
            d.south[k] = (d.periodic_y || k >= d.w) && d.solid[k] == 0 && d.solid[b] == 0;
        }
        self.pressure.rebuild(d);
        self.clamp();
    }
    fn clamp(&mut self) {
        for k in 0..self.u.len() {
            if !self.domain.west[k] {
                self.u[k] = 0.;
            }
            if !self.domain.south[k] {
                self.v[k] = 0.;
            }
            if self.domain.solid[k] != 0 {
                self.dye[k] = 0.;
            }
        }
    }
    fn speed_field(&mut self) {
        let w = self.domain.w;
        rows(&mut self.speed, w, self.parallel, |y, row| {
            let k = y * w;
            let top = if y + 1 == self.domain.h { 0 } else { k + w };
            let u = &self.u[k..k + w];
            let v = &self.v[k..k + w];
            let vt = &self.v[top..top + w];
            for (x, s) in row.iter_mut().enumerate() {
                let r = if x + 1 == w { 0 } else { x + 1 };
                *s = 0.5 * ((u[x] + u[r]).powi(2) + (v[x] + vt[x]).powi(2)).sqrt();
            }
        });
    }
    pub fn divergence(&self) -> Vec<f32> {
        (0..self.u.len())
            .map(|k| self.domain.divergence(&self.u, &self.v, k))
            .collect()
    }

    pub fn project(&mut self, sweeps: usize) {
        self.pressure.solve(
            &self.domain,
            &mut self.u,
            &mut self.v,
            sweeps,
            self.parallel,
            false,
        );
        self.speed_field();
    }

    /// Use a persistent eight-worker pool unless the caller supplied a Rayon pool.
    /// The solver has no random draws. Identical brush events completely specify replay.
    pub fn step(&mut self) {
        self.step_with_sweeps(SWEEPS);
    }

    pub(crate) fn step_with_sweeps(&mut self, sweeps: usize) {
        static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
        if self.parallel && rayon::current_thread_index().is_none() {
            if let Some(pool) =
                POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(8).build().ok())
            {
                pool.install(|| self.advance(false, sweeps));
                return;
            }
            self.parallel = false;
        }
        self.advance(false, sweeps);
    }
    fn advance(&mut self, warm: bool, sweeps: usize) {
        self.transport_velocity();
        self.confine();
        self.pressure.solve(
            &self.domain,
            &mut self.u,
            &mut self.v,
            sweeps,
            self.parallel,
            warm,
        );
        self.speed_field();
        self.advect_dye();
    }
}

#[cfg(test)]
mod tests;
