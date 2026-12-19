//! Prescribed inlet, outlet and moving-lid conditions in grid coordinates.
use super::Fluid;
use crate::grid::normalized_to_cell;
use crate::presets::FluidPresetDrivers;
use std::f32::consts::TAU;

impl Fluid {
    pub(crate) fn drive(&mut self, drivers: &FluidPresetDrivers, step: u64) {
        let domain = &self.domain;
        let (w, h) = (domain.w, domain.h);
        let x = |value| normalized_to_cell(value, w).expect("preset x coordinate is valid");
        let y = |value| normalized_to_cell(value, h).expect("preset y coordinate is valid");

        if let Some(inlet) = drivers.inflow {
            let stripe = y(inlet.y_min_norm)..=y(inlet.y_max_norm);
            let oscillating = inlet.v_steps.is_none_or(|count| step < u64::from(count));
            let vertical = if oscillating {
                inlet.v_amp * (TAU * (step % 40_000) as f32 * drivers.dt / inlet.v_period).sin()
            } else {
                0.0
            };
            let inlet_start = x(inlet.x_min_norm);
            let inlet_end = x(inlet.x_max_norm);

            for j in 0..h {
                let row = j * w;
                let emits = stripe.contains(&j);
                if !inlet.balanced_outlet && !emits {
                    continue;
                }
                for i in inlet_start..=inlet_end {
                    let k = row + i;
                    if domain.solid[k] != 0 {
                        continue;
                    }
                    if domain.west[k] {
                        self.u[k] = inlet.u_speed;
                    }
                    if domain.south[k] {
                        self.v[k] = vertical;
                    }
                    if emits {
                        self.dye[k] = inlet.dye_value;
                    }
                }

                if inlet.balanced_outlet {
                    // The west-face slot at x=0 represents the periodic boundary flux.
                    self.u[row] = if domain.solid[row] == 0 && domain.solid[row + w - 1] == 0 {
                        inlet.u_speed
                    } else {
                        0.0
                    };
                    let outlet_start = x(inlet.outlet_x_min_norm.unwrap_or(1.0));
                    for i in outlet_start..w {
                        let k = row + i;
                        if domain.west[k] {
                            self.u[k] = inlet.u_speed;
                        }
                        if domain.south[k] {
                            self.v[k] = self.v[k - 1];
                        }
                        self.dye[k] = 0.0;
                    }
                }
            }
        }

        if let Some(speed) = drivers.lid_speed {
            for j in y(0.98)..h {
                for i in x(0.02)..=x(0.98) {
                    let k = j * w + i;
                    if domain.west[k] {
                        self.u[k] = speed;
                    }
                    self.v[k] = 0.0;
                }
            }
        }
        if let Some(band) = drivers.lid_dye_refresh {
            let row = y(band.y_norm) * w;
            for i in x(band.x_min_norm)..=x(band.x_max_norm) {
                let k = row + i;
                if domain.solid[k] == 0 {
                    self.dye[k] = band.dye_value;
                }
            }
        }
    }
}
