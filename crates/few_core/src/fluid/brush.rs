use super::{Fluid, MAX_RADIUS, MAX_SPEED};
use crate::command::SimCommand;
use crate::grid::normalized_to_cell;

impl Fluid {
    /// Stamp a velocity disk on face samples and dye on cell centers.
    pub fn brush(&mut self, x: usize, y: usize, vx: f32, vy: f32, radius: u16, dye: f32) {
        self.stamp((x, y), radius, dye, Some((vx, vy)), None);
        self.speed_field();
    }

    fn stamp(
        &mut self,
        center: (usize, usize),
        radius: u16,
        dye: f32,
        velocity: Option<(f32, f32)>,
        burst: Option<f32>,
    ) {
        let (x, y) = center;
        let d = &self.domain;
        let r = radius.clamp(2, MAX_RADIUS) as usize;
        let r2 = (r * r) as f32;
        let velocity = velocity.map(|(a, b)| {
            let scale = MAX_SPEED / a.hypot(b).max(MAX_SPEED);
            (a * scale, b * scale)
        });
        for j in y.saturating_sub(r)..y.saturating_add(r + 2).min(d.h) {
            for i in x.saturating_sub(r)..x.saturating_add(r + 2).min(d.w) {
                let k = j * d.w + i;
                let (dx, dy) = (i as f32 - x as f32, j as f32 - y as f32);
                if d.solid[k] == 0 && dx * dx + dy * dy <= r2 {
                    self.dye[k] = dye.clamp(0., 1.);
                }
                let a = dx - 0.5;
                let b = dy - 0.5;
                if d.west[k] && a * a + dy * dy <= r2 {
                    if let Some((vx, _)) = velocity {
                        self.u[k] = vx;
                    }
                    if let Some(speed) = burst {
                        self.u[k] = speed * a / a.hypot(dy);
                    }
                }
                if d.south[k] && dx * dx + b * b <= r2 {
                    if let Some((_, vy)) = velocity {
                        self.v[k] = vy;
                    }
                    if let Some(speed) = burst {
                        self.v[k] = speed * b / dx.hypot(b);
                    }
                }
            }
        }
    }

    pub(crate) fn edit(&mut self, cmd: SimCommand, mask: &mut [u8]) {
        use SimCommand::*;
        let (w, h) = (self.domain.w, self.domain.h);
        let point = |x, y| {
            (
                normalized_to_cell(x, w).unwrap(),
                normalized_to_cell(y, h).unwrap(),
            )
        };
        match cmd {
            FluidStroke {
                x0,
                y0,
                x1,
                y1,
                radius_cells,
                dye,
            } => {
                let (x, y) = point(x0, y0);
                let (end_x, end_y) = point(x1, y1);
                let (dx, dy) = (end_x as f32 - x as f32, end_y as f32 - y as f32);
                let steps = x.abs_diff(end_x).max(y.abs_diff(end_y));
                // A stationary tap deposits dye without cancelling existing motion.
                let velocity = (steps > 0).then(|| {
                    let scale = MAX_SPEED / dx.hypot(dy);
                    (dx * scale, dy * scale)
                });
                let spacing = usize::from(radius_cells.clamp(2, MAX_RADIUS)) / 2;
                let count = steps.div_ceil(spacing).max(1);
                for i in 0..=count {
                    let t = i as f32 / count as f32;
                    let p = (
                        (x as f32 + t * dx).round() as usize,
                        (y as f32 + t * dy).round() as usize,
                    );
                    self.stamp(p, radius_cells, dye, velocity, None);
                }
            }
            FluidBurst {
                x,
                y,
                radius_cells,
                dye,
                impulse,
            } => {
                self.stamp(
                    point(x, y),
                    radius_cells,
                    dye,
                    None,
                    Some(impulse.clamp(0., MAX_SPEED)),
                );
            }
            PaintFluidSolid { x, y, radius_cells } | EraseFluid { x, y, radius_cells } => {
                let (x, y) = point(x, y);
                let r = radius_cells.clamp(2, MAX_RADIUS) as usize;
                for j in y.saturating_sub(r)..(y + r + 1).min(h) {
                    for i in x.saturating_sub(r)..(x + r + 1).min(w) {
                        if i.abs_diff(x).pow(2) + j.abs_diff(y).pow(2) <= r * r {
                            let k = j * w + i;
                            mask[k] = u8::from(matches!(cmd, PaintFluidSolid { .. }));
                            self.dye[k] = 0.;
                            self.u[k] = 0.;
                            self.v[k] = 0.;
                        }
                    }
                }
                self.set_obstacles(mask).expect("matching engine mask");
                return;
            }
            _ => return,
        }
        self.speed_field();
    }
}
