//! Tick-stamped edits shared by the app and bindings.
use crate::presets::PresetId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Fluid,
    Em,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolutionTier {
    Low,
    Medium,
    High,
}

impl ResolutionTier {
    pub fn side(self, mode: Mode) -> usize {
        let fluid = match self {
            Self::Low => 128,
            Self::Medium => 256,
            Self::High => 384,
        };
        match mode {
            Mode::Fluid => fluid,
            Mode::Em => fluid * 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceWaveform {
    Sine,
    GaussianPulse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmSource {
    pub id: u32,
    pub norm_x: f32,
    pub norm_y: f32,
    pub waveform: SourceWaveform,
    pub freq: f32,
    pub phase_rad: f32,
    pub amplitude: f32,
    pub ramp_steps: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialKind {
    Fluid,
    Solid,
    Vacuum,
    Dielectric,
    Pec,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeSample {
    pub x: usize,
    pub y: usize,
    pub speed: f32,
    pub dye: f32,
    pub pressure: f32,
    pub ez: f32,
    pub h_mag: f32,
    pub eps_r: f32,
    pub material_kind: MaterialKind,
    pub source_freq: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TickBatch {
    pub tick: u64,
    pub commands: Vec<SimCommand>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimCommand {
    // Fluid
    FluidStroke {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius_cells: u16,
        dye: f32,
    },
    FluidBurst {
        x: f32,
        y: f32,
        radius_cells: u16,
        impulse: f32,
        dye: f32,
    },
    PaintFluidSolid {
        x: f32,
        y: f32,
        radius_cells: u16,
    },
    EraseFluid {
        x: f32,
        y: f32,
        radius_cells: u16,
    },
    // Electromagnetic (EM)
    PlaceEmSource {
        x: f32,
        y: f32,
        waveform: SourceWaveform,
        freq: f32,
        phase_rad: f32,
    },
    MoveEmSource {
        id: u32,
        x: f32,
        y: f32,
    },
    RemoveEmSource {
        id: u32,
    },
    ToggleEmSourceWaveform {
        id: u32,
    },
    AdjustEmSourceFreq {
        id: u32,
        factor: f32,
    },
    SetEmSourcePhase {
        id: u32,
        phase_rad: f32,
    },
    SetPhasedArray {
        count: u8,
        phase_step_rad: f32,
    },
    PaintDielectric {
        x: f32,
        y: f32,
        radius_cells: u16,
        eps_r: f32,
    },
    PaintPec {
        x: f32,
        y: f32,
        radius_cells: u16,
    },
    EraseEm {
        x: f32,
        y: f32,
        radius_cells: u16,
    },
    // Shared
    SwitchMode(Mode),
    LoadPreset(PresetId),
    SetResolution(ResolutionTier),
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    WrongTick,
    InvalidValue,
    SourceIdExhausted,
}

impl SimCommand {
    pub(crate) fn validate(&self) -> Result<(), CommandError> {
        use SimCommand::*;
        let finite = |values: &[f32]| values.iter().all(|v| v.is_finite());
        let valid = match *self {
            FluidStroke {
                x0,
                y0,
                x1,
                y1,
                dye,
                ..
            } => finite(&[x0, y0, x1, y1, dye]),
            FluidBurst {
                x, y, impulse, dye, ..
            } => finite(&[x, y, impulse, dye]),
            PaintFluidSolid { x, y, .. }
            | EraseFluid { x, y, .. }
            | MoveEmSource { x, y, .. }
            | PaintPec { x, y, .. }
            | EraseEm { x, y, .. } => finite(&[x, y]),
            PaintDielectric { x, y, eps_r, .. } => finite(&[x, y]) && (1.0..=12.0).contains(&eps_r),
            PlaceEmSource {
                x,
                y,
                freq,
                phase_rad,
                ..
            } => finite(&[x, y, freq, phase_rad]) && freq > 0.,
            AdjustEmSourceFreq { factor, .. } => factor.is_finite() && factor > 0.,
            SetEmSourcePhase { phase_rad, .. } => phase_rad.is_finite(),
            SetPhasedArray { phase_step_rad, .. } => phase_step_rad.is_finite(),
            ToggleEmSourceWaveform { .. }
            | RemoveEmSource { .. }
            | SwitchMode(_)
            | LoadPreset(_)
            | SetResolution(_)
            | Reset => true,
        };
        valid.then_some(()).ok_or(CommandError::InvalidValue)
    }
}
