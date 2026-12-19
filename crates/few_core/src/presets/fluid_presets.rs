//! Data-driven builders for the four Fluid presets (`docs/PRESETS.md` section 2).

use crate::grid::{normalized_to_cell, Grid2D};

use super::{FluidDyeBand, FluidInflow, FluidPresetData, PresetError, PresetId};

const FLUID_DT: f32 = 0.10;
const FLUID_SWEEPS: usize = 100;

pub(crate) fn build_fluid_preset(
    id: PresetId,
    width: usize,
    height: usize,
) -> Result<FluidPresetData, PresetError> {
    let mut mask = Grid2D::new(width, height, 0u8).map_err(|_| PresetError::InvalidDimensions)?;
    let mut dye = Grid2D::new(width, height, 0.0f32).map_err(|_| PresetError::InvalidDimensions)?;
    let mut u = Grid2D::new(width, height, 0.0f32).map_err(|_| PresetError::InvalidDimensions)?;
    let mut v = Grid2D::new(width, height, 0.0f32).map_err(|_| PresetError::InvalidDimensions)?;
    let mut speed =
        Grid2D::new(width, height, 0.0f32).map_err(|_| PresetError::InvalidDimensions)?;

    let (vorticity_strength, inflow, lid_speed, lid_dye_refresh) = match id {
        PresetId::VonKarman => {
            build_von_karman(width, height, &mut mask, &mut u, &mut dye);
            (
                0.25,
                Some(FluidInflow {
                    x_min_norm: 0.0,
                    x_max_norm: 0.02,
                    y_min_norm: 0.43,
                    y_max_norm: 0.57,
                    u_speed: 1.6,
                    v_amp: 0.08,
                    v_period: 4.0,
                    v_steps: Some(30),
                    dye_value: 1.0,
                    balanced_outlet: true,
                    outlet_x_min_norm: Some(0.98),
                }),
                None,
                None,
            )
        }
        PresetId::Jet => {
            build_jet(width, height, &mut mask, &mut u, &mut dye)?;
            (
                0.28,
                Some(FluidInflow {
                    x_min_norm: 0.01,
                    x_max_norm: 0.05,
                    y_min_norm: 0.45,
                    y_max_norm: 0.55,
                    u_speed: 2.6,
                    v_amp: 0.05,
                    v_period: 3.0,
                    v_steps: None,
                    dye_value: 1.0,
                    balanced_outlet: false,
                    outlet_x_min_norm: None,
                }),
                None,
                None,
            )
        }
        PresetId::TwoVortices => {
            build_two_vortices(width, height, &mut u, &mut v, &mut dye);
            (0.18, None, None, None)
        }
        PresetId::LidCavity => {
            build_lid_cavity(width, height, &mut mask, &mut u, &mut dye);
            (
                0.15,
                None,
                Some(2.2),
                Some(FluidDyeBand {
                    y_norm: 0.96,
                    x_min_norm: 0.10,
                    x_max_norm: 0.30,
                    dye_value: 0.8,
                }),
            )
        }
        _ => return Err(PresetError::WrongMode),
    };

    // Populate initial speed magnitude `sqrt(u^2 + v^2)` for immediate visualization.
    let u_s = u.view().values;
    let v_s = v.view().values;
    let spd = speed.as_mut_slice();
    for k in 0..spd.len() {
        spd[k] = u_s[k].hypot(v_s[k]);
    }

    Ok(FluidPresetData {
        mask,
        dye,
        u,
        v,
        speed,
        dt: FLUID_DT,
        vorticity_strength,
        projection_sweeps: FLUID_SWEEPS,
        inflow,
        lid_speed,
        lid_dye_refresh,
    })
}

fn build_von_karman(
    w: usize,
    h: usize,
    mask: &mut Grid2D<u8>,
    u: &mut Grid2D<f32>,
    dye: &mut Grid2D<f32>,
) {
    let cx = 0.25 * w as f32;
    let cy = 0.50 * h as f32;
    let r = 0.06 * w.min(h) as f32;
    let r2 = r * r;
    let x_in = normalized_to_cell(0.02, w).unwrap_or(1);
    let y0 = normalized_to_cell(0.43, h).unwrap_or(0);
    let y1 = normalized_to_cell(0.57, h).unwrap_or(h - 1);

    let m = mask.as_mut_slice();
    let u_s = u.as_mut_slice();
    let d = dye.as_mut_slice();
    for y in 0..h {
        for x in 0..w {
            let k = y * w + x;
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= r2 {
                m[k] = 1;
            } else {
                u_s[k] = 1.6;
                if x <= x_in && (y0..=y1).contains(&y) {
                    d[k] = 1.0;
                }
            }
        }
    }
}

fn build_jet(
    w: usize,
    h: usize,
    mask: &mut Grid2D<u8>,
    u: &mut Grid2D<f32>,
    dye: &mut Grid2D<f32>,
) -> Result<(), PresetError> {
    let x_collar = normalized_to_cell(0.06, w).unwrap_or(2);
    let y_bot0 = normalized_to_cell(0.40, h).unwrap_or(0);
    let y_bot1 = normalized_to_cell(0.44, h).unwrap_or(0);
    let y_top0 = normalized_to_cell(0.56, h).unwrap_or(h - 1);
    let y_top1 = normalized_to_cell(0.60, h).unwrap_or(h - 1);

    if y_top0 <= y_bot1 + 1 {
        return Err(PresetError::BlockedOpening);
    }

    let x_emit0 = normalized_to_cell(0.01, w).unwrap_or(1);
    let x_emit1 = normalized_to_cell(0.05, w).unwrap_or(x_collar);
    let y_emit0 = normalized_to_cell(0.45, h).unwrap_or(y_bot1 + 1);
    let y_emit1 = normalized_to_cell(0.55, h).unwrap_or(y_top0 - 1);

    let m = mask.as_mut_slice();
    let u_s = u.as_mut_slice();
    let d = dye.as_mut_slice();
    for y in 0..h {
        for x in 0..=x_collar {
            let k = y * w + x;
            if (y_bot0..=y_bot1).contains(&y) || (y_top0..=y_top1).contains(&y) {
                m[k] = 1;
            } else if (x_emit0..=x_emit1).contains(&x) && (y_emit0..=y_emit1).contains(&y) {
                u_s[k] = 2.6;
                d[k] = 1.0;
            }
        }
    }
    Ok(())
}

fn build_two_vortices(
    w: usize,
    h: usize,
    u: &mut Grid2D<f32>,
    v: &mut Grid2D<f32>,
    dye: &mut Grid2D<f32>,
) {
    let c1 = (0.38 * w as f32, 0.50 * h as f32);
    let c2 = (0.62 * w as f32, 0.50 * h as f32);
    let sigma = (0.07 * w.min(h) as f32).max(1.0);
    let v_max = 2.2f32;

    let u_s = u.as_mut_slice();
    let v_s = v.as_mut_slice();
    let d = dye.as_mut_slice();
    for y in 0..h {
        for x in 0..w {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let mut ux = 0.0f32;
            let mut vy = 0.0f32;
            let mut dye_val = 0.0f32;
            for &(cx, cy) in &[c1, c2] {
                let dx = px - cx;
                let dy = py - cy;
                let r = dx.hypot(dy);
                let rs = r / sigma;
                dye_val += (-rs * rs).exp();
                if r > 1e-5 {
                    let v_theta = v_max * rs * (0.5 * (1.0 - rs * rs)).exp();
                    ux += -v_theta * (dy / r);
                    vy += v_theta * (dx / r);
                }
            }
            let k = y * w + x;
            u_s[k] = ux;
            v_s[k] = vy;
            d[k] = dye_val.clamp(0.0, 1.0);
        }
    }
}

fn build_lid_cavity(
    w: usize,
    h: usize,
    mask: &mut Grid2D<u8>,
    u: &mut Grid2D<f32>,
    dye: &mut Grid2D<f32>,
) {
    let wall = 2usize.min(w / 4).min(h / 4);
    let lid_y = normalized_to_cell(0.98, h).unwrap_or(h - 1);
    let tracer_ys = [0.25f32, 0.50, 0.75, 0.92];

    let m = mask.as_mut_slice();
    let u_s = u.as_mut_slice();
    let d = dye.as_mut_slice();
    for y in 0..h {
        for x in 0..w {
            let k = y * w + x;
            if x < wall || x + wall >= w || y < wall {
                m[k] = 1;
            } else if y >= lid_y {
                u_s[k] = 2.2;
            }
        }
    }
    for norm_y in tracer_ys {
        if let Some(y0) = normalized_to_cell(norm_y, h) {
            for y in y0..(y0 + 2).min(lid_y) {
                for x in wall..(w - wall) {
                    let k = y * w + x;
                    if m[k] == 0 {
                        d[k] = 0.9;
                    }
                }
            }
        }
    }
}
