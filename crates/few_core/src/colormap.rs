//! Colorblind-safe colormap lookup tables (LUTs) and zero-allocation RGBA field rasterizer.
//!
//! Physics grids use a lower-left origin (`y = 0` at bottom, `y = height - 1` at top).
//! [`render_field_rgba`] performs exactly one vertical flip when writing top-left-origin
//! screen RGBA pixels.

use crate::colormap_luts::{BERLIN, CIVIDIS, INFERNO, MAKO, PUOR, VIK, VIRIDIS};
use crate::command::{MaterialKind, Mode};

/// Built-in perceptually uniform, colorblind-safe colormaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Colormap {
    /// Crameri dark-centered diverging map (default for EM waves in Dark theme).
    Berlin,
    /// Crameri light-centered diverging map (default for EM waves in Light theme).
    Vik,
    /// ColorBrewer purple-orange diverging map.
    PuOr,
    /// Matplotlib sequential map (default for Fluid mode).
    Viridis,
    /// Cividis sequential map optimized for red-green color vision deficiency.
    Cividis,
    /// High-contrast thermal sequential map.
    Inferno,
    /// Cool deep-navy to cyan-white sequential map.
    Mako,
}

impl Colormap {
    /// All diverging colormaps (intended for signed fields such as `Ez`).
    pub const DIVERGING: [Colormap; 3] = [Colormap::Berlin, Colormap::Vik, Colormap::PuOr];

    /// All sequential colormaps (intended for non-negative fields such as dye or speed).
    pub const SEQUENTIAL: [Colormap; 4] = [
        Colormap::Viridis,
        Colormap::Cividis,
        Colormap::Inferno,
        Colormap::Mako,
    ];

    /// Returns `true` if this colormap is diverging (centered at `t = 0.5`).
    pub const fn is_diverging(self) -> bool {
        matches!(self, Colormap::Berlin | Colormap::Vik | Colormap::PuOr)
    }

    /// Stable lowercase key persisted in `settings.appearance`.
    pub const fn as_key(self) -> &'static str {
        match self {
            Colormap::Berlin => "berlin",
            Colormap::Vik => "vik",
            Colormap::PuOr => "puor",
            Colormap::Viridis => "viridis",
            Colormap::Cividis => "cividis",
            Colormap::Inferno => "inferno",
            Colormap::Mako => "mako",
        }
    }

    /// Parses any of the 7 colormap keys (ASCII case-insensitive), returning `None` on unknown.
    pub fn from_key(key: &str) -> Option<Self> {
        if key.eq_ignore_ascii_case("berlin") {
            Some(Colormap::Berlin)
        } else if key.eq_ignore_ascii_case("vik") {
            Some(Colormap::Vik)
        } else if key.eq_ignore_ascii_case("puor") {
            Some(Colormap::PuOr)
        } else if key.eq_ignore_ascii_case("viridis") {
            Some(Colormap::Viridis)
        } else if key.eq_ignore_ascii_case("cividis") {
            Some(Colormap::Cividis)
        } else if key.eq_ignore_ascii_case("inferno") {
            Some(Colormap::Inferno)
        } else if key.eq_ignore_ascii_case("mako") {
            Some(Colormap::Mako)
        } else {
            None
        }
    }

    /// Default colormap for a simulation mode (`Viridis` for Fluid, `Berlin` for EM).
    pub const fn default_for_mode(mode: Mode) -> Self {
        match mode {
            Mode::Fluid => Colormap::Viridis,
            Mode::Em => Colormap::Berlin,
        }
    }

    /// Parses a colormap key constrained to the mode's family (sequential for Fluid, diverging
    /// for EM), falling back to [`Self::default_for_mode`] on unknown or cross-family keys.
    pub fn from_key_for_mode(key: &str, mode: Mode) -> Self {
        match Self::from_key(key) {
            Some(map) if map.is_diverging() == (mode == Mode::Em) => map,
            _ => Self::default_for_mode(mode),
        }
    }

    /// Returns `true` when the colormap's neutral background (`lut[128]` for diverging, `lut[0]`
    /// for sequential) is light/near-white (`Vik`, `PuOr`), requiring dark high-contrast overlays.
    pub const fn has_light_background(self) -> bool {
        matches!(self, Colormap::Vik | Colormap::PuOr)
    }

    /// Returns the 256-entry RGB lookup table for this colormap.
    pub const fn lut(self) -> &'static [[u8; 3]; 256] {
        match self {
            Colormap::Berlin => &BERLIN,
            Colormap::Vik => &VIK,
            Colormap::PuOr => &PUOR,
            Colormap::Viridis => &VIRIDIS,
            Colormap::Cividis => &CIVIDIS,
            Colormap::Inferno => &INFERNO,
            Colormap::Mako => &MAKO,
        }
    }

    /// Samples the colormap at normalized position `t` in `[0.0, 1.0]`.
    /// Non-finite inputs fall back to `0.5` for diverging maps and `0.0` for sequential maps.
    pub fn sample_rgb(self, t: f32) -> [u8; 3] {
        let clamped = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else if self.is_diverging() {
            0.5
        } else {
            0.0
        };
        let idx = (clamped * 255.0).round() as usize;
        self.lut()[idx.min(255)]
    }
}

/// Mapping from physical scalar values to normalized LUT coordinate `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldScale {
    /// Maps `[-max_abs, +max_abs]` symmetrically onto `[0.0, 1.0]` with `0.0 -> 0.5`.
    Symmetric { max_abs: f32 },
    /// Maps signed values with square-root compression, preserving zero at `0.5`.
    SignedSqrt { max_abs: f32 },
    /// Maps `[min, max]` linearly onto `[0.0, 1.0]`.
    MinMax { min: f32, max: f32 },
}

impl FieldScale {
    /// Normalizes a scalar value to `[0.0, 1.0]`. Non-finite or zero-span inputs are handled safely.
    pub fn normalize(self, value: f32) -> f32 {
        match self {
            FieldScale::Symmetric { max_abs } => {
                if !value.is_finite() || !max_abs.is_finite() || max_abs <= 0.0 {
                    return 0.5;
                }
                (0.5 + 0.5 * (value / max_abs)).clamp(0.0, 1.0)
            }
            FieldScale::SignedSqrt { max_abs } => {
                if !value.is_finite() || !max_abs.is_finite() || max_abs <= 0.0 {
                    return 0.5;
                }
                let normalized = (value / max_abs).clamp(-1.0, 1.0);
                (0.5 + 0.5 * normalized.signum() * normalized.abs().sqrt()).clamp(0.0, 1.0)
            }
            FieldScale::MinMax { min, max } => {
                let span = max - min;
                if !value.is_finite() || !span.is_finite() || span <= 0.0 {
                    return 0.0;
                }
                ((value - min) / span).clamp(0.0, 1.0)
            }
        }
    }
}

/// Errors returned by [`render_field_rgba`] when dimensions or buffer slices do not match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    /// Zero width, zero height, or dimension multiplication overflow.
    InvalidDimensions,
    /// `field.len()` did not equal `width * height`.
    FieldLengthMismatch { expected: usize, actual: usize },
    /// `material_mask.len()` did not equal `width * height`.
    MaskLengthMismatch { expected: usize, actual: usize },
    /// `eps_r.len()` did not equal `width * height`.
    EpsLengthMismatch { expected: usize, actual: usize },
    /// `out_rgba.len()` did not equal `width * height * 4`.
    OutputLengthMismatch { expected: usize, actual: usize },
}

/// Renders a lower-left-origin `width x height` scalar field and optional engine material views
/// into a caller-owned top-left-origin RGBA buffer with zero heap allocations.
///
/// Material semantics match `SimulationEngine::mask()` and `SimulationEngine::probe()`:
/// - In `Mode::Fluid`, `mask != 0` renders as an impermeable solid obstacle.
/// - In `Mode::Em`, `mask != 0` renders as a perfect electric conductor (PEC), and
///   `mask == 0` with `eps_r > 1.0` renders as a translucent dielectric medium.
///
/// Performs exactly one vertical flip (`screen_y = height - 1 - y`).
#[allow(clippy::too_many_arguments)]
pub fn render_field_rgba(
    mode: Mode,
    field: &[f32],
    width: usize,
    height: usize,
    colormap: Colormap,
    scale: FieldScale,
    material_mask: Option<&[u8]>,
    eps_r: Option<&[f32]>,
    out_rgba: &mut [u8],
) -> Result<(), RenderError> {
    if width == 0 || height == 0 {
        return Err(RenderError::InvalidDimensions);
    }
    let cells = width
        .checked_mul(height)
        .ok_or(RenderError::InvalidDimensions)?;
    let expected_rgba = cells.checked_mul(4).ok_or(RenderError::InvalidDimensions)?;

    if field.len() != cells {
        return Err(RenderError::FieldLengthMismatch {
            expected: cells,
            actual: field.len(),
        });
    }
    if let Some(mask) = material_mask {
        if mask.len() != cells {
            return Err(RenderError::MaskLengthMismatch {
                expected: cells,
                actual: mask.len(),
            });
        }
    }
    if let Some(eps) = eps_r {
        if eps.len() != cells {
            return Err(RenderError::EpsLengthMismatch {
                expected: cells,
                actual: eps.len(),
            });
        }
    }
    if out_rgba.len() != expected_rgba {
        return Err(RenderError::OutputLengthMismatch {
            expected: expected_rgba,
            actual: out_rgba.len(),
        });
    }

    let lut = colormap.lut();
    let light_bg = colormap.has_light_background();
    for y in 0..height {
        let screen_y = height - 1 - y;
        let phys_row = y * width;
        let out_row = screen_y * width * 4;
        for x in 0..width {
            let idx = phys_row + x;
            let t = scale.normalize(field[idx]);
            let lut_idx = ((t * 255.0).round() as usize).min(255);
            let mut rgb = lut[lut_idx];

            let kind = classify_cell(mode, material_mask, eps_r, idx);
            if matches!(
                kind,
                MaterialKind::Solid | MaterialKind::Pec | MaterialKind::Dielectric
            ) {
                let edge_ref = adjacent_background_rgb(
                    mode,
                    field,
                    scale,
                    lut,
                    material_mask,
                    eps_r,
                    width,
                    height,
                    x,
                    y,
                    kind,
                );
                let is_edge = edge_ref.is_some();
                rgb = apply_material_overlay(
                    edge_ref.unwrap_or(rgb),
                    kind,
                    is_edge,
                    light_bg,
                    x,
                    y,
                    eps_r.map(|e| e[idx]),
                );
            }

            let dst = out_row + x * 4;
            out_rgba[dst] = rgb[0];
            out_rgba[dst + 1] = rgb[1];
            out_rgba[dst + 2] = rgb[2];
            out_rgba[dst + 3] = 255;
        }
    }
    Ok(())
}

#[inline]
fn classify_cell(
    mode: Mode,
    mask: Option<&[u8]>,
    eps_r: Option<&[f32]>,
    idx: usize,
) -> MaterialKind {
    let solid = mask.is_some_and(|m| m[idx] != 0);
    match (mode, solid) {
        (Mode::Fluid, true) => MaterialKind::Solid,
        (Mode::Fluid, false) => MaterialKind::Fluid,
        (Mode::Em, true) => MaterialKind::Pec,
        (Mode::Em, false) if eps_r.is_some_and(|e| e[idx].is_finite() && e[idx] > 1.0) => {
            MaterialKind::Dielectric
        }
        (Mode::Em, false) => MaterialKind::Vacuum,
    }
}

/// Returns `Some(neighbor_rgb)` when `(x, y)` lies on a material boundary, picking the
/// contrasting background color from an adjacent non-material cell (or any differing neighbor
/// if surrounded by another material) so the 1 px edge stays high-contrast against live waves.
#[inline]
#[allow(clippy::too_many_arguments)]
fn adjacent_background_rgb(
    mode: Mode,
    field: &[f32],
    scale: FieldScale,
    lut: &[[u8; 3]; 256],
    mask: Option<&[u8]>,
    eps_r: Option<&[f32]>,
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    kind: MaterialKind,
) -> Option<[u8; 3]> {
    let mut fallback = None;
    let neighbors = [
        (x > 0).then(|| y * width + (x - 1)),
        (x + 1 < width).then(|| y * width + (x + 1)),
        (y > 0).then(|| (y - 1) * width + x),
        (y + 1 < height).then(|| (y + 1) * width + x),
    ];
    for n_idx in neighbors.into_iter().flatten() {
        let n_kind = classify_cell(mode, mask, eps_r, n_idx);
        if n_kind != kind {
            let t = scale.normalize(field[n_idx]);
            let rgb = lut[((t * 255.0).round() as usize).min(255)];
            if matches!(n_kind, MaterialKind::Fluid | MaterialKind::Vacuum) {
                return Some(rgb);
            }
            fallback.get_or_insert(rgb);
        }
    }
    fallback
}

/// WCAG 2.1 relative luminance for an sRGB triple.
#[inline]
fn relative_luminance(rgb: [u8; 3]) -> f64 {
    let lin = |c: u8| {
        let s = f64::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// Picks `#0F172A` or `#F8FAFC` per pixel so every sRGB background achieves >= 4.1:1 WCAG contrast.
#[inline]
fn contrasting_edge_rgb(bg: [u8; 3]) -> [u8; 3] {
    if relative_luminance(bg) > 0.193 {
        [0x0F, 0x17, 0x2A]
    } else {
        [0xF8, 0xFA, 0xFC]
    }
}

#[inline]
fn apply_material_overlay(
    base_rgb: [u8; 3],
    kind: MaterialKind,
    is_edge: bool,
    light_bg: bool,
    x: usize,
    y: usize,
    eps_r: Option<f32>,
) -> [u8; 3] {
    match kind {
        MaterialKind::Solid => {
            if is_edge {
                contrasting_edge_rgb(base_rgb)
            } else {
                [0x33, 0x41, 0x55]
            }
        }
        MaterialKind::Pec => {
            if is_edge {
                contrasting_edge_rgb(base_rgb)
            } else if (x + y).is_multiple_of(4) {
                if light_bg {
                    [0x0F, 0x17, 0x2A]
                } else {
                    [0xCB, 0xD5, 0xE1]
                }
            } else if light_bg {
                [0x33, 0x41, 0x55]
            } else {
                [0x47, 0x55, 0x69]
            }
        }
        MaterialKind::Dielectric => {
            if is_edge {
                contrasting_edge_rgb(base_rgb)
            } else {
                let eps = eps_r.filter(|v| v.is_finite()).unwrap_or(2.25);
                if light_bg {
                    let alpha = ((eps - 1.0) / 20.0).clamp(0.14, 0.42);
                    blend_rgb(base_rgb, [0x03, 0x69, 0xA1], alpha)
                } else {
                    let alpha = ((eps - 1.0) / 24.0).clamp(0.08, 0.35);
                    blend_rgb(base_rgb, [0xD8, 0xF3, 0xFF], alpha)
                }
            }
        }
        MaterialKind::Fluid | MaterialKind::Vacuum => base_rgb,
    }
}

#[inline]
fn blend_rgb(dst: [u8; 3], src: [u8; 3], alpha: f32) -> [u8; 3] {
    let inv = 1.0 - alpha;
    [
        (dst[0] as f32 * inv + src[0] as f32 * alpha).round() as u8,
        (dst[1] as f32 * inv + src[1] as f32 * alpha).round() as u8,
        (dst[2] as f32 * inv + src[2] as f32 * alpha).round() as u8,
    ]
}

#[cfg(test)]
#[path = "colormap_tests.rs"]
mod tests;
