//! Data-driven preset definitions for Fluid and Electromagnetic (EM) modes (`docs/PRESETS.md`).

mod em_presets;
mod fluid_presets;

use crate::command::{Mode, SourceWaveform};
use crate::grid::Grid2D;

pub use em_presets::{
    build_phased_array_sources, build_pt_e05_double_slit, preset_em_sources, EM_DT, EM_PML_CELLS,
    PHASED_ARRAY_FREQ, PHASED_ARRAY_PHASE_STEP, PHASED_ARRAY_RAMP_STEPS,
    PHASED_ARRAY_SPACING_CELLS, PHASED_ARRAY_X, PHASED_ARRAY_Y,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PresetId {
    VonKarman,
    Jet,
    TwoVortices,
    LidCavity,
    DoubleSlit,
    ConvexLens,
    WaveguideBend,
    CornerReflector,
    PhasedArray,
}

impl PresetId {
    /// All four Fluid presets in UI display order (`docs/UX.md` section 7).
    pub const ALL_FLUID: [PresetId; 4] = [
        Self::VonKarman,
        Self::Jet,
        Self::TwoVortices,
        Self::LidCavity,
    ];

    /// All five EM Waves presets in UI display order (`docs/UX.md` section 7).
    pub const ALL_EM: [PresetId; 5] = [
        Self::DoubleSlit,
        Self::ConvexLens,
        Self::WaveguideBend,
        Self::CornerReflector,
        Self::PhasedArray,
    ];

    pub fn mode(self) -> Mode {
        match self {
            Self::VonKarman | Self::Jet | Self::TwoVortices | Self::LidCavity => Mode::Fluid,
            Self::DoubleSlit
            | Self::ConvexLens
            | Self::WaveguideBend
            | Self::CornerReflector
            | Self::PhasedArray => Mode::Em,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::VonKarman => "Von Karman",
            Self::Jet => "Jet",
            Self::TwoVortices => "Two Vortices",
            Self::LidCavity => "Lid Cavity",
            Self::DoubleSlit => "Double Slit",
            Self::ConvexLens => "Convex Lens",
            Self::WaveguideBend => "Waveguide Bend",
            Self::CornerReflector => "Corner Reflector",
            Self::PhasedArray => "Phased Array",
        }
    }
}

/// Errors returned when validating or rasterizing a preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetError {
    InvalidDimensions,
    WrongMode,
    CourantViolation,
    SourceInPml,
    BlockedOpening,
}

/// Continuous inflow forcing descriptor for Fluid presets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FluidInflow {
    pub x_min_norm: f32,
    pub x_max_norm: f32,
    pub y_min_norm: f32,
    pub y_max_norm: f32,
    pub u_speed: f32,
    pub v_amp: f32,
    pub v_period: f32,
    pub v_steps: Option<u32>,
    pub dye_value: f32,
    pub balanced_outlet: bool,
    pub outlet_x_min_norm: Option<f32>,
}

/// Continuous horizontal dye-refresh strip for Fluid presets (`lid_cavity`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FluidDyeBand {
    pub y_norm: f32,
    pub x_min_norm: f32,
    pub x_max_norm: f32,
    pub dye_value: f32,
}

/// Rasterized Fluid preset data ready for `SimulationEngine` and solver initialization.
#[derive(Debug)]
pub struct FluidPresetData {
    pub mask: Grid2D<u8>,
    pub dye: Grid2D<f32>,
    pub u: Grid2D<f32>,
    pub v: Grid2D<f32>,
    pub speed: Grid2D<f32>,
    pub dt: f32,
    pub vorticity_strength: f32,
    pub projection_sweeps: usize,
    pub inflow: Option<FluidInflow>,
    pub lid_speed: Option<f32>,
    pub lid_dye_refresh: Option<FluidDyeBand>,
}

/// Point-source descriptor for EM presets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmSourceSpec {
    pub norm_x: f32,
    pub norm_y: f32,
    pub waveform: SourceWaveform,
    pub freq: f32,
    pub phase_rad: f32,
    pub amplitude: f32,
    pub ramp_steps: u32,
    pub pulse_sigma_steps: Option<f32>,
    pub pulse_n0_steps: Option<u32>,
}

/// Line-source descriptor in lower-left grid cells for EM presets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmLineSourceSpec {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    pub waveform: SourceWaveform,
    pub freq: f32,
    pub amplitude: f32,
    pub ramp_steps: u32,
}

/// Rasterized EM preset data ready for `SimulationEngine` and FDTD initialization.
#[derive(Debug)]
pub struct EmPresetData {
    pub mask: Grid2D<u8>,
    pub eps_r: Grid2D<f32>,
    pub dt: f32,
    pub pml_cells: usize,
    pub sources: Vec<EmSourceSpec>,
    pub line_source: Option<EmLineSourceSpec>,
    pub pulse_sigma_steps: Option<f32>,
    pub pulse_n0_steps: Option<u32>,
    pub pulse_repeat_steps: Option<u32>,
}

/// Solver-ready driver descriptors preserved on `SimulationEngine` when a Fluid preset is loaded.
#[derive(Debug)]
pub struct FluidPresetDrivers {
    pub u: Grid2D<f32>,
    pub v: Grid2D<f32>,
    pub dt: f32,
    pub vorticity_strength: f32,
    pub projection_sweeps: usize,
    pub inflow: Option<FluidInflow>,
    pub lid_speed: Option<f32>,
    pub lid_dye_refresh: Option<FluidDyeBand>,
}

/// Solver-ready driver descriptors preserved on `SimulationEngine` when an EM preset is loaded.
#[derive(Debug)]
pub struct EmPresetDrivers {
    pub dt: f32,
    pub pml_cells: usize,
    pub line_source: Option<EmLineSourceSpec>,
    pub pulse_sigma_steps: Option<f32>,
    pub pulse_n0_steps: Option<u32>,
    pub pulse_repeat_steps: Option<u32>,
}

/// Active preset driver state retained by `SimulationEngine` for solver attachment.
#[derive(Debug, Default)]
pub enum PresetDrivers {
    #[default]
    None,
    Fluid(FluidPresetDrivers),
    Em(EmPresetDrivers),
}

/// Unified preset payload returned by [`build_preset`].
#[derive(Debug)]
pub enum PresetData {
    Fluid(FluidPresetData),
    Em(EmPresetData),
}

/// Builds and validates preset geometry, initial fields, and sources for `(width, height)`.
pub fn build_preset(id: PresetId, width: usize, height: usize) -> Result<PresetData, PresetError> {
    match id.mode() {
        Mode::Fluid => fluid_presets::build_fluid_preset(id, width, height).map(PresetData::Fluid),
        Mode::Em => em_presets::build_em_preset(id, width, height).map(PresetData::Em),
    }
}
