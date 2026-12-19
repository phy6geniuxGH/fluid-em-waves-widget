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
mod tests {
    use super::*;
    use crate::command::{ResolutionTier, SimCommand, TickBatch};
    use crate::{Field, SimulationEngine};

    #[test]
    fn asymmetric_grid_performs_exactly_one_vertical_flip() {
        let (w, h) = (5usize, 3usize);
        let mut field = vec![0.25f32; w * h];
        field[0] = 0.0; // (0, 0) bottom-left
        field[2 * w + 4] = 1.0; // (4, 2) top-right
        field[2 * w + 1] = 0.5; // (1, 2)

        let mut rgba = vec![0u8; w * h * 4];
        render_field_rgba(
            Mode::Fluid,
            &field,
            w,
            h,
            Colormap::Viridis,
            FieldScale::MinMax { min: 0.0, max: 1.0 },
            None,
            None,
            &mut rgba,
        )
        .expect("render succeeds");

        let pixel = |sx: usize, sy: usize| -> [u8; 3] {
            let i = (sy * w + sx) * 4;
            assert_eq!(rgba[i + 3], 255);
            [rgba[i], rgba[i + 1], rgba[i + 2]]
        };

        assert_eq!(pixel(0, 2), Colormap::Viridis.lut()[0]);
        assert_eq!(pixel(4, 0), Colormap::Viridis.lut()[255]);
        assert_eq!(pixel(1, 0), Colormap::Viridis.sample_rgb(0.5));
        assert_eq!(pixel(4, 2), Colormap::Viridis.sample_rgb(0.25));
    }

    #[test]
    fn diverging_zero_maps_to_midpoint_and_handles_nonfinite() {
        for map in Colormap::DIVERGING {
            assert!(map.is_diverging());
            let mid = map.sample_rgb(FieldScale::Symmetric { max_abs: 2.0 }.normalize(0.0));
            assert_eq!(mid, map.lut()[128]);
            assert_eq!(map.sample_rgb(f32::NAN), map.lut()[128]);
        }
        for map in Colormap::SEQUENTIAL {
            assert!(!map.is_diverging());
            assert_eq!(map.sample_rgb(f32::NAN), map.lut()[0]);
        }
    }

    #[test]
    fn signed_sqrt_scale_compresses_signed_fields_around_zero() {
        let scale = FieldScale::SignedSqrt { max_abs: 1.0 };
        assert_eq!(scale.normalize(-1.0), 0.0);
        assert_eq!(scale.normalize(-0.25), 0.25);
        assert_eq!(scale.normalize(0.0), 0.5);
        assert_eq!(scale.normalize(0.25), 0.75);
        assert_eq!(scale.normalize(1.0), 1.0);
        assert_eq!(scale.normalize(-4.0), 0.0);
        assert_eq!(scale.normalize(4.0), 1.0);
        assert_eq!(FieldScale::SignedSqrt { max_abs: 0.0 }.normalize(0.5), 0.5);
        assert_eq!(scale.normalize(f32::NAN), 0.5);
    }

    #[test]
    fn renders_engine_fluid_solid_and_em_pec_and_dielectric_views() {
        // Fluid solid painted through SimulationEngine (`mask == 1`)
        let mut fluid = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
        fluid
            .apply_batch(&TickBatch {
                tick: 0,
                commands: vec![SimCommand::PaintFluidSolid {
                    x: 0.5,
                    y: 0.5,
                    radius_cells: 6,
                }],
            })
            .expect("paint fluid solid");
        let dye = fluid.field(Field::Dye).unwrap();
        let mask = fluid.mask();
        let mut rgba = vec![0u8; dye.w * dye.h * 4];
        render_field_rgba(
            fluid.mode(),
            dye.values,
            dye.w,
            dye.h,
            Colormap::Viridis,
            FieldScale::MinMax { min: 0.0, max: 1.0 },
            Some(mask.values),
            None,
            &mut rgba,
        )
        .expect("render fluid engine views");
        let center = fluid.probe(0.5, 0.5).unwrap();
        assert_eq!(center.material_kind, MaterialKind::Solid);
        let sy = dye.h - 1 - center.y;
        let idx = (sy * dye.w + center.x) * 4;
        assert_eq!(&rgba[idx..idx + 3], &[0x33, 0x41, 0x55]);

        // EM dielectric (`mask == 0`, `eps_r > 1`) and PEC (`mask == 1`) painted through SimulationEngine
        let mut em = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
        em.apply_batch(&TickBatch {
            tick: 0,
            commands: vec![
                SimCommand::PaintDielectric {
                    x: 0.35,
                    y: 0.5,
                    radius_cells: 6,
                    eps_r: 4.0,
                },
                SimCommand::PaintPec {
                    x: 0.65,
                    y: 0.5,
                    radius_cells: 6,
                },
            ],
        })
        .expect("paint EM materials");
        let ez = em.field(Field::Ez).unwrap();
        let eps = em.field(Field::EpsR).unwrap();
        let em_mask = em.mask();
        let mut em_rgba = vec![0u8; ez.w * ez.h * 4];
        render_field_rgba(
            em.mode(),
            ez.values,
            ez.w,
            ez.h,
            Colormap::Berlin,
            FieldScale::Symmetric { max_abs: 1.0 },
            Some(em_mask.values),
            Some(eps.values),
            &mut em_rgba,
        )
        .expect("render EM engine views");

        let diel = em.probe(0.35, 0.5).unwrap();
        assert_eq!(diel.material_kind, MaterialKind::Dielectric);
        let d_sy = ez.h - 1 - diel.y;
        let d_idx = (d_sy * ez.w + diel.x) * 4;
        let expected_diel = blend_rgb(
            Colormap::Berlin.lut()[128],
            [0xD8, 0xF3, 0xFF],
            ((4.0 - 1.0) / 24.0_f32).clamp(0.08, 0.35),
        );
        assert_eq!(&em_rgba[d_idx..d_idx + 3], &expected_diel);

        let pec = em.probe(0.65, 0.5).unwrap();
        assert_eq!(pec.material_kind, MaterialKind::Pec);
        let p_sy = ez.h - 1 - pec.y;
        let p_idx = (p_sy * ez.w + pec.x) * 4;
        let expected_pec = if (pec.x + pec.y).is_multiple_of(4) {
            [0xCB, 0xD5, 0xE1]
        } else {
            [0x47, 0x55, 0x69]
        };
        assert_eq!(&em_rgba[p_idx..p_idx + 3], &expected_pec);
    }

    #[test]
    fn colormap_key_round_trip_and_mode_family_fallback() {
        for &m in Colormap::DIVERGING
            .iter()
            .chain(Colormap::SEQUENTIAL.iter())
        {
            assert_eq!(Colormap::from_key(m.as_key()), Some(m));
            assert_eq!(Colormap::from_key(&m.as_key().to_uppercase()), Some(m));
        }
        assert_eq!(Colormap::from_key("unknown"), None);
        assert_eq!(Colormap::default_for_mode(Mode::Fluid), Colormap::Viridis);
        assert_eq!(Colormap::default_for_mode(Mode::Em), Colormap::Berlin);

        // Same-family keys resolve; cross-family and unknown keys fall back to mode default.
        assert_eq!(
            Colormap::from_key_for_mode("mako", Mode::Fluid),
            Colormap::Mako
        );
        assert_eq!(
            Colormap::from_key_for_mode("berlin", Mode::Fluid),
            Colormap::Viridis
        );
        assert_eq!(
            Colormap::from_key_for_mode("puor", Mode::Em),
            Colormap::PuOr
        );
        assert_eq!(
            Colormap::from_key_for_mode("viridis", Mode::Em),
            Colormap::Berlin
        );
        assert_eq!(
            Colormap::from_key_for_mode("bogus", Mode::Em),
            Colormap::Berlin
        );
    }

    #[test]
    fn material_overlays_pass_wcag_3_to_1_across_full_lut_for_every_colormap() {
        fn cr(a: [u8; 3], b: [u8; 3]) -> f64 {
            let (l1, l2) = (relative_luminance(a), relative_luminance(b));
            let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
            (hi + 0.05) / (lo + 0.05)
        }

        for &map in Colormap::DIVERGING
            .iter()
            .chain(Colormap::SEQUENTIAL.iter())
        {
            let light = map.has_light_background();
            for (idx, &bg) in map.lut().iter().enumerate() {
                let pec_edge =
                    apply_material_overlay(bg, MaterialKind::Pec, true, light, 0, 0, None);
                let solid_edge =
                    apply_material_overlay(bg, MaterialKind::Solid, true, light, 0, 0, None);
                let diel_edge = apply_material_overlay(
                    bg,
                    MaterialKind::Dielectric,
                    true,
                    light,
                    0,
                    0,
                    Some(2.25),
                );
                assert!(
                    cr(pec_edge, bg) >= 3.0,
                    "{map:?}[{idx}] PEC edge contrast {:.2}:1 < 3.0",
                    cr(pec_edge, bg)
                );
                assert!(
                    cr(solid_edge, bg) >= 3.0,
                    "{map:?}[{idx}] Solid edge contrast {:.2}:1 < 3.0",
                    cr(solid_edge, bg)
                );
                assert!(
                    cr(diel_edge, bg) >= 3.0,
                    "{map:?}[{idx}] Dielectric edge contrast {:.2}:1 < 3.0",
                    cr(diel_edge, bg)
                );
            }
            if light {
                let bg = map.lut()[128];
                let pec_fill =
                    apply_material_overlay(bg, MaterialKind::Pec, false, light, 1, 0, None);
                assert!(
                    cr(pec_fill, bg) >= 3.0,
                    "{map:?} light-bg PEC fill contrast {:.2}:1 < 3.0",
                    cr(pec_fill, bg)
                );
            }
        }

        // End-to-end render_field_rgba check: material edge next to bright Inferno peak (lut[255])
        // chooses dark rim and achieves >= 3.0:1 against the adjacent field pixel.
        let field = [1.0f32, 0.0, 1.0];
        let mask = [0u8, 1, 0];
        let mut rgba = [0u8; 3 * 4];
        render_field_rgba(
            Mode::Fluid,
            &field,
            3,
            1,
            Colormap::Inferno,
            FieldScale::MinMax { min: 0.0, max: 1.0 },
            Some(&mask),
            None,
            &mut rgba,
        )
        .unwrap();
        let bg_px = [rgba[0], rgba[1], rgba[2]];
        let edge_px = [rgba[4], rgba[5], rgba[6]];
        assert!(
            cr(edge_px, bg_px) >= 3.0,
            "Inferno bright-peak rendered solid edge contrast {:.2}:1 < 3.0",
            cr(edge_px, bg_px)
        );
    }

    #[test]
    fn rejects_invalid_dimensions_and_mismatched_buffers() {
        let mut buf = [0u8; 16];
        assert_eq!(
            render_field_rgba(
                Mode::Fluid,
                &[],
                0,
                4,
                Colormap::Viridis,
                FieldScale::MinMax { min: 0.0, max: 1.0 },
                None,
                None,
                &mut buf,
            ),
            Err(RenderError::InvalidDimensions)
        );
        assert_eq!(
            render_field_rgba(
                Mode::Fluid,
                &[0.0; 3],
                2,
                2,
                Colormap::Viridis,
                FieldScale::MinMax { min: 0.0, max: 1.0 },
                None,
                None,
                &mut buf,
            ),
            Err(RenderError::FieldLengthMismatch {
                expected: 4,
                actual: 3,
            })
        );
        let mut short_buf = [0u8; 12];
        assert_eq!(
            render_field_rgba(
                Mode::Fluid,
                &[0.0; 4],
                2,
                2,
                Colormap::Viridis,
                FieldScale::MinMax { min: 0.0, max: 1.0 },
                None,
                None,
                &mut short_buf,
            ),
            Err(RenderError::OutputLengthMismatch {
                expected: 16,
                actual: 12,
            })
        );
    }
}
