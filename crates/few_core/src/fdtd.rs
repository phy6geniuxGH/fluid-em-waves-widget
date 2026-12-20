//! Two-dimensional TMz Yee-grid finite-difference time-domain solver.
//!
//! PML conductivity is calibrated from the exterior medium at (0, 0), which
//! must be uniform; local epsilon is applied only to the electric update.
use rayon::prelude::*;

use crate::grid::{checked_area, FieldView, GridError};

pub const PML_CELLS: usize = 24;
const BAND_ROWS: usize = 16;
const REFLECTION: f32 = 1.0e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointSource {
    pub x: usize,
    pub y: usize,
    pub freq: f32,
    pub phase_rad: f32,
    pub amplitude: f32,
    pub ramp_steps: u32,
    pub gaussian_sigma_steps: Option<f32>,
    pub gaussian_center_step: f32,
    pub repeat_steps: Option<u32>,
}

impl PointSource {
    fn value(self, tick: u64, dt: f32) -> f32 {
        let n = self
            .repeat_steps
            .filter(|r| *r > 0)
            .map_or(tick as f32, |r| (tick % u64::from(r)) as f32);
        let ramp = if self.ramp_steps == 0 {
            1.0
        } else {
            (n / self.ramp_steps as f32).min(1.0)
        };
        let t = n - self.gaussian_center_step;
        let pulse = self
            .gaussian_sigma_steps
            .map_or(1.0, |s| (-(t / s).powi(2)).exp());
        self.amplitude
            * ramp
            * pulse
            * (std::f32::consts::TAU * self.freq * dt * (n - self.gaussian_center_step)
                + self.phase_rad)
                .sin()
    }
}

#[derive(Clone, Copy, Debug)]
struct Loss {
    decay: f32,
    gain: f32,
}

fn loss(n: usize, offset: f32, dt: f32, speed: f32, absorbing: bool) -> Vec<Loss> {
    (0..n)
        .map(|i| {
            let depth = if absorbing {
                (1.0 - (i as f32 + offset).min(n as f32 - 1.0 - i as f32 - offset)
                    / PML_CELLS as f32)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let rate = 2.0 * speed * (-REFLECTION.ln()) * depth.powi(3) / PML_CELLS as f32;
            let half = rate * dt * 0.5;
            Loss {
                decay: (1.0 - half) / (1.0 + half),
                gain: dt / (1.0 + half),
            }
        })
        .collect()
}

#[derive(Debug)]
pub struct Fdtd {
    w: usize,
    h: usize,
    dt: f32,
    mu: f32,
    tick: u64,
    eps: Vec<f32>,
    pec: Vec<u8>,
    ezx: Vec<f32>,
    ezy: Vec<f32>,
    ez: Vec<f32>,
    hx: Vec<f32>,
    hy: Vec<f32>,
    hmag: Vec<f32>,
    ex_loss: Vec<Loss>,
    ey_loss: Vec<Loss>,
    hx_loss: Vec<Loss>,
    hy_loss: Vec<Loss>,
    absorb_x: bool,
    absorb_y: bool,
}

impl Fdtd {
    pub fn new(
        w: usize,
        h: usize,
        dt: f32,
        eps: &[f32],
        mu: f32,
        absorb_x: bool,
        absorb_y: bool,
    ) -> Result<Self, GridError> {
        let len = checked_area(w, h)?;
        if (absorb_x && w <= 2 * PML_CELLS)
            || (absorb_y && h <= 2 * PML_CELLS)
            || !dt.is_finite()
            || dt <= 0.0
            || !mu.is_finite()
            || mu <= 0.0
            || eps.len() != len
            || eps.iter().any(|v| !v.is_finite() || *v <= 0.0)
        {
            return Err(GridError);
        }
        let fastest = eps
            .iter()
            .copied()
            .fold(f32::INFINITY, f32::min)
            .mul_add(mu, 0.0)
            .sqrt()
            .recip();
        if !fastest.is_finite() || fastest * dt > std::f32::consts::FRAC_1_SQRT_2 {
            return Err(GridError);
        }
        let exterior_speed = (eps[0] * mu).sqrt().recip();
        let mut pec = vec![0; len];
        if absorb_x {
            for y in 0..h {
                pec[y * w] = 1;
                pec[y * w + w - 1] = 1;
            }
        }
        if absorb_y {
            for x in 0..w {
                pec[x] = 1;
                pec[(h - 1) * w + x] = 1;
            }
        }
        Ok(Self {
            w,
            h,
            dt,
            mu,
            tick: 0,
            eps: eps.to_vec(),
            pec,
            ezx: vec![0.; len],
            ezy: vec![0.; len],
            ez: vec![0.; len],
            hx: vec![0.; len],
            hy: vec![0.; len],
            hmag: vec![0.; len],
            ex_loss: loss(w, 0., dt, exterior_speed, absorb_x),
            ey_loss: loss(h, 0., dt, exterior_speed, absorb_y),
            hx_loss: loss(h, 0.5, dt, exterior_speed, absorb_y),
            hy_loss: loss(w, 0.5, dt, exterior_speed, absorb_x),
            absorb_x,
            absorb_y,
        })
    }
    pub fn dimensions(&self) -> (usize, usize) {
        (self.w, self.h)
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn dt(&self) -> f32 {
        self.dt
    }
    pub fn ez(&self) -> &[f32] {
        &self.ez
    }
    pub fn ezx(&self) -> &[f32] {
        &self.ezx
    }
    pub fn ezy(&self) -> &[f32] {
        &self.ezy
    }
    pub fn hx(&self) -> &[f32] {
        &self.hx
    }
    pub fn hy(&self) -> &[f32] {
        &self.hy
    }
    pub fn h_mag_view(&self) -> FieldView<'_> {
        FieldView {
            w: self.w,
            h: self.h,
            values: &self.hmag,
        }
    }
    pub fn eps(&self) -> &[f32] {
        &self.eps
    }
    pub fn pec(&self) -> &[u8] {
        &self.pec
    }
    pub fn set_ez(&mut self, field: &[f32]) -> Result<(), GridError> {
        if field.len() != self.ez.len() || field.iter().any(|v| !v.is_finite()) {
            return Err(GridError);
        }
        self.ez.copy_from_slice(field);
        for i in 0..field.len() {
            let v = if self.pec[i] != 0 { 0. } else { field[i] };
            self.ezx[i] = v * 0.5;
            self.ezy[i] = v * 0.5;
            self.ez[i] = v;
        }
        Ok(())
    }
    pub fn set_materials(&mut self, eps: &[f32], pec: &[u8]) -> Result<(), GridError> {
        if eps.len() != self.eps.len()
            || pec.len() != self.pec.len()
            || eps.iter().any(|v| !v.is_finite() || *v <= 0.)
        {
            return Err(GridError);
        }
        let fastest = eps
            .iter()
            .copied()
            .fold(f32::INFINITY, f32::min)
            .mul_add(self.mu, 0.)
            .sqrt()
            .recip();
        if fastest * self.dt > std::f32::consts::FRAC_1_SQRT_2 {
            return Err(GridError);
        }
        self.eps.copy_from_slice(eps);
        self.pec.copy_from_slice(pec);
        if self.absorb_x {
            for y in 0..self.h {
                self.pec[y * self.w] = 1;
                self.pec[y * self.w + self.w - 1] = 1;
            }
        }
        if self.absorb_y {
            for x in 0..self.w {
                self.pec[x] = 1;
                self.pec[(self.h - 1) * self.w + x] = 1;
            }
        }
        for i in 0..self.ez.len() {
            if self.pec[i] != 0 {
                self.ezx[i] = 0.;
                self.ezy[i] = 0.;
                self.ez[i] = 0.;
            }
        }
        Ok(())
    }
    pub fn ez_view(&self) -> FieldView<'_> {
        FieldView {
            w: self.w,
            h: self.h,
            values: &self.ez,
        }
    }
    pub fn eps_view(&self) -> FieldView<'_> {
        FieldView {
            w: self.w,
            h: self.h,
            values: &self.eps,
        }
    }
    pub fn h_mag(&self) -> Vec<f32> {
        self.hx
            .iter()
            .zip(&self.hy)
            .map(|(x, y)| (x * x + y * y).sqrt())
            .collect()
    }
    pub fn advance_h(&mut self) {
        let (w, h, mu) = (self.w, self.h, self.mu);
        let ez = &self.ez;
        let hx_loss = &self.hx_loss;
        let hy_loss = &self.hy_loss;
        let absorb_x = self.absorb_x;
        let absorb_y = self.absorb_y;
        self.hx
            .par_chunks_mut(w * BAND_ROWS)
            .enumerate()
            .for_each(|(band, row)| {
                let y0 = band * BAND_ROWS;
                for (offset, chunk) in row.chunks_mut(w).enumerate() {
                    let y = y0 + offset;
                    let yn = if y + 1 == h && !absorb_y {
                        0
                    } else {
                        (y + 1).min(h - 1)
                    };
                    for x in 0..w {
                        let k = y * w + x;
                        let l = hx_loss[y];
                        chunk[x] = l.decay * chunk[x] - l.gain * (ez[yn * w + x] - ez[k]) / mu;
                    }
                }
            });
        self.hy
            .par_chunks_mut(w * BAND_ROWS)
            .enumerate()
            .for_each(|(band, row)| {
                let y0 = band * BAND_ROWS;
                for (offset, chunk) in row.chunks_mut(w).enumerate() {
                    let y = y0 + offset;
                    for x in 0..w {
                        let xn = if x + 1 == w && !absorb_x {
                            0
                        } else {
                            (x + 1).min(w - 1)
                        };
                        let k = y * w + x;
                        let l = hy_loss[x];
                        chunk[x] = l.decay * chunk[x] + l.gain * (ez[y * w + xn] - ez[k]) / mu;
                    }
                }
            });
    }
    pub fn advance_e(&mut self, sources: &[PointSource]) {
        let tick = self.tick;
        self.advance_e_at(sources.iter().map(|&source| (source, tick)));
    }

    /// Interactive sources have independent ages. The solver tick still
    /// advances exactly once per electric update, including empty grids.
    pub(crate) fn advance_e_at(&mut self, sources: impl IntoIterator<Item = (PointSource, u64)>) {
        let w = self.w;
        let h = self.h;
        let dt = self.dt;
        let eps = &self.eps;
        let pec = &self.pec;
        let hy = &self.hy;
        let hx = &self.hx;
        let ex_loss = &self.ex_loss;
        let ey_loss = &self.ey_loss;
        self.ezx
            .par_chunks_mut(w * BAND_ROWS)
            .enumerate()
            .for_each(|(band, row)| {
                let y0 = band * BAND_ROWS;
                for (off, chunk) in row.chunks_mut(w).enumerate() {
                    let y = y0 + off;
                    for x in 0..w {
                        let k = y * w + x;
                        if pec[k] != 0 {
                            chunk[x] = 0.;
                            continue;
                        }
                        let xp = if x == 0 { w - 1 } else { x - 1 };
                        let l = ex_loss[x];
                        chunk[x] = l.decay * chunk[x] + l.gain * (hy[k] - hy[y * w + xp]) / eps[k];
                    }
                }
            });
        self.ezy
            .par_chunks_mut(w * BAND_ROWS)
            .enumerate()
            .for_each(|(band, row)| {
                let y0 = band * BAND_ROWS;
                for (off, chunk) in row.chunks_mut(w).enumerate() {
                    let y = y0 + off;
                    let yp = if y == 0 { h - 1 } else { y - 1 };
                    for x in 0..w {
                        let k = y * w + x;
                        if pec[k] != 0 {
                            chunk[x] = 0.;
                            continue;
                        }
                        let l = ey_loss[y];
                        chunk[x] = l.decay * chunk[x] - l.gain * (hx[k] - hx[yp * w + x]) / eps[k];
                    }
                }
            });
        for (s, age) in sources {
            if s.x < w && s.y < h {
                let k = s.y * w + s.x;
                if pec[k] == 0 {
                    let v = s.value(age, dt) * 0.5;
                    self.ezx[k] += v;
                    self.ezy[k] += v;
                }
            }
        }
        self.ez
            .par_chunks_mut(w * BAND_ROWS)
            .enumerate()
            .for_each(|(band, row)| {
                let start = band * w * BAND_ROWS;
                let n = row.len();
                for i in 0..n {
                    row[i] = self.ezx[start + i] + self.ezy[start + i];
                }
            });
        let hx = &self.hx;
        let hy = &self.hy;
        self.hmag
            .par_iter_mut()
            .enumerate()
            .for_each(|(k, v)| *v = (hx[k] * hx[k] + hy[k] * hy[k]).sqrt());
        self.tick += 1;
    }
    pub fn step(&mut self, sources: &[PointSource]) {
        self.advance_h();
        self.advance_e(sources);
    }
}

#[cfg(test)]
#[path = "fdtd_tests.rs"]
mod fdtd_tests;
