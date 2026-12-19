//! Data-driven builders for the five Electromagnetic (EM) presets (`docs/PRESETS.md` section 3).

use crate::command::SourceWaveform;
use crate::grid::{normalized_to_cell, Grid2D};

use super::{EmLineSourceSpec, EmPresetData, EmSourceSpec, PresetError, PresetId};

pub const EM_PML_CELLS: usize = 24;
pub const EM_DT: f32 = 0.50;

/// Phased array anchor constants shared with `SimulationEngine` (`SetPhasedArray`).
/// Frequency is in cycles per simulation time unit (`c / lambda = 1 / (T * dt)`, `T = 80`, `dt = 0.5`).
pub const PHASED_ARRAY_X: f32 = 0.28;
pub const PHASED_ARRAY_Y: f32 = 0.50;
pub const PHASED_ARRAY_SPACING_CELLS: f32 = 20.0;
pub const PHASED_ARRAY_FREQ: f32 = 1.0 / 40.0;
pub const PHASED_ARRAY_PHASE_STEP: f32 = -1.074_487_9;
pub const PHASED_ARRAY_RAMP_STEPS: u32 = 240;

pub(crate) fn build_em_preset(
    id: PresetId,
    width: usize,
    height: usize,
) -> Result<EmPresetData, PresetError> {
    if width <= 2 * EM_PML_CELLS || height <= 2 * EM_PML_CELLS {
        return Err(PresetError::InvalidDimensions);
    }
    let mut mask = Grid2D::new(width, height, 0u8).map_err(|_| PresetError::InvalidDimensions)?;
    let mut eps_r =
        Grid2D::new(width, height, 1.0f32).map_err(|_| PresetError::InvalidDimensions)?;
    let mut sources = Vec::new();
    let mut line_source = None;
    let mut pulse_sigma_steps = None;
    let mut pulse_n0_steps = None;
    let mut pulse_repeat_steps = None;

    match id {
        PresetId::DoubleSlit => {
            line_source = Some(build_double_slit(width, height, &mut mask)?);
        }
        PresetId::ConvexLens => {
            line_source = Some(build_convex_lens(width, height, &mut eps_r));
        }
        PresetId::WaveguideBend => {
            sources.push(build_waveguide_bend(width, height, &mut mask)?);
        }
        PresetId::CornerReflector => {
            let (src, repeat) = build_corner_reflector(width, height, &mut mask);
            pulse_sigma_steps = src.pulse_sigma_steps;
            pulse_n0_steps = src.pulse_n0_steps;
            sources.push(src);
            pulse_repeat_steps = Some(repeat);
        }
        PresetId::PhasedArray => {
            sources = build_phased_array_sources(height, 4, PHASED_ARRAY_PHASE_STEP);
        }
        _ => return Err(PresetError::WrongMode),
    }

    validate_courant(&eps_r, EM_DT)?;
    validate_sources(width, height, &sources, line_source.as_ref())?;

    Ok(EmPresetData {
        mask,
        eps_r,
        dt: EM_DT,
        pml_cells: EM_PML_CELLS,
        sources,
        line_source,
        pulse_sigma_steps,
        pulse_n0_steps,
        pulse_repeat_steps,
    })
}

/// Exact independent `PT-E05` double-slit fixture (`768 x 512`, `y_bar = 80`, slits at `336, 432`,
/// slit width `5`, line source at `y = 48`).
pub fn build_pt_e05_double_slit() -> Result<EmPresetData, PresetError> {
    let (w, h) = (768usize, 512usize);
    let mut mask = Grid2D::new(w, h, 0u8).map_err(|_| PresetError::InvalidDimensions)?;
    let eps_r = Grid2D::new(w, h, 1.0f32).map_err(|_| PresetError::InvalidDimensions)?;
    let line = build_double_slit_cells(
        w,
        &mut mask,
        80,
        (336, 432),
        5,
        48,
        (EM_PML_CELLS, w - EM_PML_CELLS - 1),
    )?;
    validate_courant(&eps_r, EM_DT)?;
    validate_sources(w, h, &[], Some(&line))?;
    Ok(EmPresetData {
        mask,
        eps_r,
        dt: EM_DT,
        pml_cells: EM_PML_CELLS,
        sources: Vec::new(),
        line_source: Some(line),
        pulse_sigma_steps: None,
        pulse_n0_steps: None,
        pulse_repeat_steps: None,
    })
}

/// Returns the initial EM point sources for a preset at grid `height` (empty for line-source or fluid presets).
pub fn preset_em_sources(id: PresetId, height: usize) -> Vec<EmSourceSpec> {
    match id {
        PresetId::WaveguideBend => vec![EmSourceSpec {
            norm_x: 0.20,
            norm_y: 0.32,
            waveform: SourceWaveform::Sine,
            freq: 1.0 / 16.0,
            phase_rad: 0.0,
            amplitude: 1.2,
            ramp_steps: 96,
            pulse_sigma_steps: None,
            pulse_n0_steps: None,
        }],
        PresetId::CornerReflector => vec![EmSourceSpec {
            norm_x: 0.48,
            norm_y: 0.44,
            waveform: SourceWaveform::GaussianPulse,
            freq: 1.0 / 14.0,
            phase_rad: 0.0,
            amplitude: 1.0,
            ramp_steps: 0,
            pulse_sigma_steps: Some(18.0),
            pulse_n0_steps: Some(40),
        }],
        PresetId::PhasedArray => build_phased_array_sources(height, 4, PHASED_ARRAY_PHASE_STEP),
        _ => Vec::new(),
    }
}

/// Builds `count` (clamped to `2..=4`) vertical phased-array sources using normalized coordinates.
pub fn build_phased_array_sources(
    height: usize,
    count: u8,
    phase_step_rad: f32,
) -> Vec<EmSourceSpec> {
    let count = count.clamp(2, 4) as usize;
    (0..count)
        .map(|k| {
            let offset = (k as f32 - (count - 1) as f32 / 2.0) * PHASED_ARRAY_SPACING_CELLS;
            EmSourceSpec {
                norm_x: PHASED_ARRAY_X,
                norm_y: PHASED_ARRAY_Y + offset / height as f32,
                waveform: SourceWaveform::Sine,
                freq: PHASED_ARRAY_FREQ,
                phase_rad: k as f32 * phase_step_rad,
                amplitude: 1.0,
                ramp_steps: PHASED_ARRAY_RAMP_STEPS,
                pulse_sigma_steps: None,
                pulse_n0_steps: None,
            }
        })
        .collect()
}

fn build_double_slit(
    w: usize,
    h: usize,
    mask: &mut Grid2D<u8>,
) -> Result<EmLineSourceSpec, PresetError> {
    let y_bar = normalized_to_cell(0.15625, h).ok_or(PresetError::InvalidDimensions)?;
    let y_src = normalized_to_cell(0.09375, h).ok_or(PresetError::InvalidDimensions)?;
    let slit_centers = (
        normalized_to_cell(0.4375, w).ok_or(PresetError::InvalidDimensions)?,
        normalized_to_cell(0.5625, w).ok_or(PresetError::InvalidDimensions)?,
    );
    let slit_w = ((5.0 * w as f32 / 768.0).round() as usize).max(3);
    let source_x0 = normalized_to_cell(0.30, w).ok_or(PresetError::InvalidDimensions)?;
    let source_x1 = normalized_to_cell(0.70, w).ok_or(PresetError::InvalidDimensions)?;
    build_double_slit_cells(
        w,
        mask,
        y_bar,
        slit_centers,
        slit_w,
        y_src,
        (source_x0, source_x1),
    )
}

fn build_double_slit_cells(
    w: usize,
    mask: &mut Grid2D<u8>,
    y_bar: usize,
    slit_centers: (usize, usize),
    slit_w: usize,
    y_src: usize,
    source_x_range: (usize, usize),
) -> Result<EmLineSourceSpec, PresetError> {
    let (x1, x2) = slit_centers;
    let (source_x0, source_x1) = source_x_range;
    let half = slit_w / 2;
    let s1_start = x1.saturating_sub(half);
    let s1_end = s1_start + slit_w;
    let s2_start = x2.saturating_sub(half);
    let s2_end = s2_start + slit_w;
    if s1_end >= s2_start || s1_start <= EM_PML_CELLS || s2_end >= w - EM_PML_CELLS {
        return Err(PresetError::BlockedOpening);
    }

    let m = mask.as_mut_slice();
    let mut open1 = 0usize;
    let mut open2 = 0usize;
    for x in 0..w {
        let in_s1 = (s1_start..s1_end).contains(&x);
        let in_s2 = (s2_start..s2_end).contains(&x);
        if in_s1 {
            open1 += 1;
        } else if in_s2 {
            open2 += 1;
        } else {
            m[y_bar * w + x] = 1;
        }
    }
    if open1 < 3 || open2 < 3 {
        return Err(PresetError::BlockedOpening);
    }

    // The runtime preset limits excitation to the slit span. PT-E05 passes its original
    // full-width source and exact physics-test geometry.
    Ok(EmLineSourceSpec {
        x0: source_x0,
        y0: y_src,
        x1: source_x1,
        y1: y_src,
        waveform: SourceWaveform::Sine,
        freq: 1.0 / 12.0,
        amplitude: 1.0,
        ramp_steps: 192,
    })
}

fn build_convex_lens(w: usize, h: usize, eps_r: &mut Grid2D<f32>) -> EmLineSourceSpec {
    let wf = w as f32;
    let hf = h as f32;
    let r = 0.29;
    let r2 = r * r;
    let c1x = 0.21;
    let c2x = 0.63;
    let cy = 0.50;

    let eps = eps_r.as_mut_slice();
    for y in 0..h {
        let ny = (y as f32 + 0.5) / hf;
        let dy2 = (ny - cy) * (ny - cy);
        for x in 0..w {
            let nx = (x as f32 + 0.5) / wf;
            let d1 = (nx - c1x) * (nx - c1x) + dy2;
            let d2 = (nx - c2x) * (nx - c2x) + dy2;
            if d1 <= r2 && d2 <= r2 {
                eps[y * w + x] = 2.25;
            }
        }
    }

    let x_src = normalized_to_cell(0.20, w).unwrap_or(EM_PML_CELLS);
    let y0 = normalized_to_cell(0.28, h).unwrap_or(EM_PML_CELLS);
    let y1 = normalized_to_cell(0.72, h).unwrap_or(h - EM_PML_CELLS - 1);
    EmLineSourceSpec {
        x0: x_src,
        y0,
        x1: x_src,
        y1,
        waveform: SourceWaveform::Sine,
        freq: 1.0 / 18.0,
        amplitude: 1.0,
        ramp_steps: 144,
    }
}

fn build_waveguide_bend(
    w: usize,
    h: usize,
    mask: &mut Grid2D<u8>,
) -> Result<EmSourceSpec, PresetError> {
    let wall = 3usize;
    let x_in = normalized_to_cell(0.14, w).unwrap_or(EM_PML_CELLS);
    let x_l = normalized_to_cell(0.445, w).unwrap_or(w / 2);
    let x_r = normalized_to_cell(0.555, w).unwrap_or(w / 2 + 10);
    let y_b = normalized_to_cell(0.265, h).unwrap_or(EM_PML_CELLS);
    let y_t = normalized_to_cell(0.375, h).unwrap_or(h / 2);
    let y_out = normalized_to_cell(0.86, h).unwrap_or(h - EM_PML_CELLS - 1);

    if x_r <= x_l + 6 || y_t <= y_b + 6 {
        return Err(PresetError::BlockedOpening);
    }

    let m = mask.as_mut_slice();
    // Bottom horizontal wall (`y in [y_b - wall, y_b)`, `x in [x_in, x_r + wall]`)
    for y in y_b.saturating_sub(wall)..y_b {
        for x in x_in..=(x_r + wall).min(w - 1) {
            m[y * w + x] = 1;
        }
    }
    // Top horizontal wall (`y in [y_t, y_t + wall)`, `x in [x_in, x_l]`)
    for y in y_t..(y_t + wall).min(h) {
        for x in x_in..=x_l {
            m[y * w + x] = 1;
        }
    }
    // Left vertical wall (`x in [x_l - wall, x_l)`, `y in [y_t, y_out]`)
    for y in y_t..=y_out {
        for x in x_l.saturating_sub(wall)..x_l {
            m[y * w + x] = 1;
        }
    }
    // Right vertical wall (`x in [x_r, x_r + wall)`, `y in [y_b, y_out]`)
    for y in y_b..=y_out {
        for x in x_r..(x_r + wall).min(w) {
            m[y * w + x] = 1;
        }
    }
    // 45-degree miter bevel across outer corner `(x_mid, y_b)` -> `(x_r, y_mid)`
    let x_mid = normalized_to_cell(0.50, w).unwrap_or((x_l + x_r) / 2);
    let y_mid = normalized_to_cell(0.32, h).unwrap_or((y_b + y_t) / 2);
    for y in y_b..=y_mid {
        for x in x_mid..=x_r {
            let lhs = (x - x_mid) * (y_mid - y_b);
            let rhs = (y - y_b) * (x_r - x_mid);
            if lhs >= rhs {
                m[y * w + x] = 1;
            }
        }
    }

    Ok(EmSourceSpec {
        norm_x: 0.20,
        norm_y: 0.32,
        waveform: SourceWaveform::Sine,
        freq: 1.0 / 16.0,
        phase_rad: 0.0,
        amplitude: 1.2,
        ramp_steps: 96,
        pulse_sigma_steps: None,
        pulse_n0_steps: None,
    })
}

fn build_corner_reflector(w: usize, h: usize, mask: &mut Grid2D<u8>) -> (EmSourceSpec, u32) {
    let wall = 3usize;
    let x_v = normalized_to_cell(0.76, w).unwrap_or(w - EM_PML_CELLS - 4);
    let y_v = normalized_to_cell(0.76, h).unwrap_or(h - EM_PML_CELLS - 4);
    let x0 = normalized_to_cell(0.36, w).unwrap_or(EM_PML_CELLS);
    let y0 = normalized_to_cell(0.36, h).unwrap_or(EM_PML_CELLS);

    let m = mask.as_mut_slice();
    for y in y0..(y_v + wall).min(h) {
        for x in x_v..(x_v + wall).min(w) {
            m[y * w + x] = 1;
        }
    }
    for y in y_v..(y_v + wall).min(h) {
        for x in x0..(x_v + wall).min(w) {
            m[y * w + x] = 1;
        }
    }

    // Per-tier repetition interval longer than round-trip return plus pulse width (`docs/PRESETS.md`).
    let repeat_steps = match w {
        0..=300 => 560,
        301..=600 => 1000,
        _ => 1440,
    };

    (
        EmSourceSpec {
            norm_x: 0.48,
            norm_y: 0.44,
            waveform: SourceWaveform::GaussianPulse,
            freq: 1.0 / 14.0,
            phase_rad: 0.0,
            amplitude: 1.0,
            ramp_steps: 0,
            pulse_sigma_steps: Some(18.0),
            pulse_n0_steps: Some(40),
        },
        repeat_steps,
    )
}

fn validate_courant(eps_r: &Grid2D<f32>, dt: f32) -> Result<(), PresetError> {
    let limit = std::f64::consts::FRAC_1_SQRT_2;
    let dt64 = f64::from(dt);
    if !dt64.is_finite() || dt64 <= 0.0 {
        return Err(PresetError::CourantViolation);
    }
    let mut max_speed = 0.0f64;
    for &eps in eps_r.view().values {
        let e = f64::from(eps);
        if !e.is_finite() || e <= 0.0 {
            return Err(PresetError::CourantViolation);
        }
        max_speed = max_speed.max(1.0 / e.sqrt());
    }
    if max_speed * dt64 > limit {
        return Err(PresetError::CourantViolation);
    }
    Ok(())
}

fn validate_sources(
    w: usize,
    h: usize,
    sources: &[EmSourceSpec],
    line_source: Option<&EmLineSourceSpec>,
) -> Result<(), PresetError> {
    let inside = |x: usize, y: usize| {
        x >= EM_PML_CELLS && x < w - EM_PML_CELLS && y >= EM_PML_CELLS && y < h - EM_PML_CELLS
    };
    for s in sources {
        let x = normalized_to_cell(s.norm_x, w).ok_or(PresetError::SourceInPml)?;
        let y = normalized_to_cell(s.norm_y, h).ok_or(PresetError::SourceInPml)?;
        if !inside(x, y) {
            return Err(PresetError::SourceInPml);
        }
    }
    if let Some(line) = line_source {
        if !inside(line.x0, line.y0) || !inside(line.x1, line.y1) {
            return Err(PresetError::SourceInPml);
        }
    }
    Ok(())
}
