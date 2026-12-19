//! Renderable staging state. Dynamics and preset geometry arrive with the solvers.
//! Fluid edits currently stamp dye at the endpoint only. No forces are integrated.
use crate::command::{
    CommandError, EmSource, MaterialKind, Mode, ProbeSample, ResolutionTier, SimCommand,
    SourceWaveform, TickBatch,
};
use crate::grid::{normalized_to_cell, FieldView, Grid2D, GridError};
use crate::presets::{
    self, EmPresetDrivers, FluidPresetDrivers, PresetData, PresetDrivers, PresetId,
    PHASED_ARRAY_FREQ, PHASED_ARRAY_SPACING_CELLS, PHASED_ARRAY_X, PHASED_ARRAY_Y,
};

const RIM: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Dye,
    Speed,
    Pressure,
    Ez,
    HMag,
    EpsR,
}

enum State {
    Fluid {
        dye: Grid2D<f32>,
        speed: Grid2D<f32>,
        pressure: Grid2D<f32>,
    },
    Em {
        ez: Grid2D<f32>,
        h_mag: Grid2D<f32>,
        eps_r: Grid2D<f32>,
    },
}

struct Fields {
    state: State,
    mask: Grid2D<u8>,
}

impl Fields {
    fn new(mode: Mode, w: usize, h: usize) -> Result<Self, GridError> {
        let grid = |v| Grid2D::new(w, h, v);
        let state = match mode {
            Mode::Fluid => State::Fluid {
                dye: grid(0.)?,
                speed: grid(0.)?,
                pressure: grid(0.)?,
            },
            Mode::Em => State::Em {
                ez: grid(0.)?,
                h_mag: grid(0.)?,
                eps_r: grid(1.)?,
            },
        };
        Ok(Self {
            state,
            mask: Grid2D::new(w, h, 0)?,
        })
    }

    fn paint(&mut self, command: SimCommand) {
        use SimCommand::*;
        let (x, y, r) = match command {
            FluidStroke {
                x1,
                y1,
                radius_cells,
                ..
            } => (x1, y1, radius_cells),
            FluidBurst {
                x, y, radius_cells, ..
            }
            | PaintFluidSolid { x, y, radius_cells }
            | EraseFluid { x, y, radius_cells }
            | PaintDielectric {
                x, y, radius_cells, ..
            }
            | PaintPec { x, y, radius_cells }
            | EraseEm { x, y, radius_cells } => (x, y, radius_cells),
            _ => return,
        };
        let n = self.mask.view().w;
        let (x, y, r) = disk(x, y, r, n);
        let rim = if matches!(self.state, State::Em { .. }) {
            RIM
        } else {
            0
        };
        let range = |c: usize| c.saturating_sub(r).max(rim)..(c + r + 1).min(n - rim);
        let mask = self.mask.as_mut_slice();
        for j in range(y) {
            for i in range(x) {
                if !inside(i, j, x, y, r) {
                    continue;
                }
                let k = j * n + i;
                match (&mut self.state, command) {
                    (
                        State::Fluid { dye, .. },
                        FluidStroke { dye: v, .. } | FluidBurst { dye: v, .. },
                    ) if mask[k] == 0 => dye.as_mut_slice()[k] = v,
                    (State::Fluid { dye, .. }, PaintFluidSolid { .. } | EraseFluid { .. }) => {
                        mask[k] = u8::from(matches!(command, PaintFluidSolid { .. }));
                        dye.as_mut_slice()[k] = 0.;
                    }
                    (
                        State::Em { eps_r, .. },
                        PaintDielectric { .. } | PaintPec { .. } | EraseEm { .. },
                    ) => {
                        mask[k] = u8::from(matches!(command, PaintPec { .. }));
                        eps_r.as_mut_slice()[k] = if let PaintDielectric { eps_r: v, .. } = command
                        {
                            v
                        } else {
                            1.
                        };
                    }
                    _ => {}
                }
            }
        }
    }
}

// Only called with validated positions and dimensions.
fn cell(v: f32, n: usize) -> usize {
    normalized_to_cell(v, n).expect("validated grid coordinate")
}
fn disk(x: f32, y: f32, r: u16, n: usize) -> (usize, usize, usize) {
    (cell(x, n), cell(y, n), r.clamp(2, 32) as usize)
}
fn inside(i: usize, j: usize, x: usize, y: usize, r: usize) -> bool {
    i.abs_diff(x).pow(2) + j.abs_diff(y).pow(2) <= r * r
}

#[derive(Clone)]
struct Controls {
    mode: Mode,
    tier: ResolutionTier,
    preset: Option<PresetId>,
    sources: Vec<EmSource>,
    next_id: u32,
}

impl Controls {
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        x: f32,
        y: f32,
        waveform: SourceWaveform,
        freq: f32,
        phase_rad: f32,
        amplitude: f32,
        ramp_steps: u32,
    ) -> Result<(), CommandError> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or(CommandError::SourceIdExhausted)?;
        self.sources.push(EmSource {
            id,
            norm_x: x,
            norm_y: y,
            waveform,
            freq,
            phase_rad,
            amplitude,
            ramp_steps,
        });
        Ok(())
    }

    // Return true when the grid must be replaced. Source edits are staged
    // separately so a bad frequency product cannot partially paint a batch.
    fn apply(&mut self, c: SimCommand) -> Result<bool, CommandError> {
        use SimCommand::*;
        c.validate()?;
        let n = self.tier.side(self.mode);
        let clip = |v: f32| v.clamp(RIM as f32 / n as f32, ((n - RIM) as f32 - 0.5) / n as f32);
        match c {
            SwitchMode(m) if self.mode == m => return Ok(false),
            SwitchMode(m) => {
                self.mode = m;
                self.preset = None;
            }
            SetResolution(t) if self.tier == t => return Ok(false),
            SetResolution(t) => self.tier = t,
            LoadPreset(id) => {
                self.mode = id.mode();
                self.preset = Some(id);
            }
            Reset => {}
            _ if self.mode != Mode::Em => return Ok(false),
            _ => {
                match c {
                    PlaceEmSource {
                        x,
                        y,
                        waveform,
                        freq,
                        phase_rad,
                    } => self.place(clip(x), clip(y), waveform, freq, phase_rad, 1.0, 0)?,
                    RemoveEmSource { id } => self.sources.retain(|s| s.id != id),
                    EraseEm { x, y, radius_cells } => {
                        let (x, y, r) = disk(x, y, radius_cells, n);
                        self.sources
                            .retain(|s| !inside(cell(s.norm_x, n), cell(s.norm_y, n), x, y, r));
                    }
                    SetPhasedArray {
                        count,
                        phase_step_rad,
                    } => {
                        let count = count.clamp(2, 4) as usize;
                        self.sources.truncate(count);
                        while self.sources.len() < count {
                            self.place(
                                PHASED_ARRAY_X,
                                PHASED_ARRAY_Y,
                                SourceWaveform::Sine,
                                PHASED_ARRAY_FREQ,
                                0.,
                                1.0,
                                120,
                            )?;
                        }
                        for (k, s) in self.sources.iter_mut().enumerate() {
                            s.norm_x = PHASED_ARRAY_X;
                            s.norm_y = PHASED_ARRAY_Y
                                + (k as f32 - (count - 1) as f32 / 2.) * PHASED_ARRAY_SPACING_CELLS
                                    / n as f32;
                            s.phase_rad = k as f32 * phase_step_rad;
                            s.amplitude = 1.0;
                            s.ramp_steps = 120;
                            if !s.phase_rad.is_finite() {
                                return Err(CommandError::InvalidValue);
                            }
                        }
                    }
                    MoveEmSource { id, .. }
                    | ToggleEmSourceWaveform { id }
                    | AdjustEmSourceFreq { id, .. }
                    | SetEmSourcePhase { id, .. } => {
                        let Some(s) = self.sources.iter_mut().find(|s| s.id == id) else {
                            return Ok(false);
                        };
                        match c {
                            MoveEmSource { x, y, .. } => {
                                s.norm_x = clip(x);
                                s.norm_y = clip(y);
                            }
                            ToggleEmSourceWaveform { .. } => {
                                s.waveform = match s.waveform {
                                    SourceWaveform::Sine => SourceWaveform::GaussianPulse,
                                    SourceWaveform::GaussianPulse => SourceWaveform::Sine,
                                }
                            }
                            AdjustEmSourceFreq { factor, .. } => {
                                s.freq *= factor;
                                if !s.freq.is_finite() || s.freq <= 0. {
                                    return Err(CommandError::InvalidValue);
                                }
                            }
                            SetEmSourcePhase { phase_rad, .. } => s.phase_rad = phase_rad,
                            _ => unreachable!(),
                        }
                    }
                    _ => {}
                }
                return Ok(false);
            }
        }
        self.sources.clear();
        if let Some(id) = self.preset {
            let n = self.tier.side(self.mode);
            for s in presets::preset_em_sources(id, n) {
                self.place(
                    s.norm_x,
                    s.norm_y,
                    s.waveform,
                    s.freq,
                    s.phase_rad,
                    s.amplitude,
                    s.ramp_steps,
                )?;
            }
        }
        Ok(true)
    }
}

pub struct SimulationEngine {
    controls: Controls,
    fields: Fields,
    drivers: PresetDrivers,
    tick: u64,
}

impl SimulationEngine {
    pub fn new(mode: Mode, tier: ResolutionTier) -> Self {
        let controls = Controls {
            mode,
            tier,
            preset: None,
            sources: Vec::new(),
            next_id: 0,
        };
        Self {
            controls,
            fields: Self::empty(mode, tier),
            drivers: PresetDrivers::None,
            tick: 0,
        }
    }
    fn empty(mode: Mode, tier: ResolutionTier) -> Fields {
        let n = tier.side(mode);
        Fields::new(mode, n, n).expect("resolution tiers are within grid limits")
    }

    fn from_preset(data: PresetData) -> (Fields, PresetDrivers) {
        match data {
            PresetData::Fluid(f) => {
                let w = f.mask.view().w;
                let h = f.mask.view().h;
                let pressure = Grid2D::new(w, h, 0.).expect("validated preset dimensions");
                let fields = Fields {
                    state: State::Fluid {
                        dye: f.dye,
                        speed: f.speed,
                        pressure,
                    },
                    mask: f.mask,
                };
                let drivers = PresetDrivers::Fluid(FluidPresetDrivers {
                    u: f.u,
                    v: f.v,
                    dt: f.dt,
                    vorticity_strength: f.vorticity_strength,
                    projection_sweeps: f.projection_sweeps,
                    inflow: f.inflow,
                    lid_speed: f.lid_speed,
                    lid_dye_refresh: f.lid_dye_refresh,
                });
                (fields, drivers)
            }
            PresetData::Em(e) => {
                let w = e.mask.view().w;
                let h = e.mask.view().h;
                let ez = Grid2D::new(w, h, 0.).expect("validated preset dimensions");
                let h_mag = Grid2D::new(w, h, 0.).expect("validated preset dimensions");
                let fields = Fields {
                    state: State::Em {
                        ez,
                        h_mag,
                        eps_r: e.eps_r,
                    },
                    mask: e.mask,
                };
                let drivers = PresetDrivers::Em(EmPresetDrivers {
                    dt: e.dt,
                    pml_cells: e.pml_cells,
                    line_source: e.line_source,
                    pulse_sigma_steps: e.pulse_sigma_steps,
                    pulse_n0_steps: e.pulse_n0_steps,
                    pulse_repeat_steps: e.pulse_repeat_steps,
                });
                (fields, drivers)
            }
        }
    }
    pub fn mode(&self) -> Mode {
        self.controls.mode
    }
    pub fn resolution(&self) -> ResolutionTier {
        self.controls.tier
    }
    pub fn preset(&self) -> Option<PresetId> {
        self.controls.preset
    }
    pub fn preset_drivers(&self) -> &PresetDrivers {
        &self.drivers
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn em_sources(&self) -> &[EmSource] {
        &self.controls.sources
    }
    /// One means solid in fluid mode or perfect conductor in wave mode.
    pub fn mask(&self) -> FieldView<'_, u8> {
        self.fields.mask.view()
    }
    pub fn field(&self, field: Field) -> Option<FieldView<'_>> {
        match (&self.fields.state, field) {
            (State::Fluid { dye, .. }, Field::Dye) => Some(dye.view()),
            (State::Fluid { speed, .. }, Field::Speed) => Some(speed.view()),
            (State::Fluid { pressure, .. }, Field::Pressure) => Some(pressure.view()),
            (State::Em { ez, .. }, Field::Ez) => Some(ez.view()),
            (State::Em { h_mag, .. }, Field::HMag) => Some(h_mag.view()),
            (State::Em { eps_r, .. }, Field::EpsR) => Some(eps_r.view()),
            _ => None,
        }
    }
    /// Apply an ordered batch at the current tick without advancing time.
    /// Mode changes, preset loads, resolution changes and resets discard earlier paint.
    pub fn apply_batch(&mut self, batch: &TickBatch) -> Result<(), CommandError> {
        if batch.tick != self.tick {
            return Err(CommandError::WrongTick);
        }
        let mut staged = self.controls.clone();
        let mut start = 0;
        for (i, &c) in batch.commands.iter().enumerate() {
            if staged.apply(c)? {
                start = i + 1;
            }
        }
        if start > 0 {
            if let Some(id) = staged.preset {
                let n = staged.tier.side(staged.mode);
                let data = presets::build_preset(id, n, n)
                    .expect("built-in presets are valid at all resolution tiers");
                let (fields, drivers) = Self::from_preset(data);
                self.fields = fields;
                self.drivers = drivers;
            } else {
                self.fields = Self::empty(staged.mode, staged.tier);
                self.drivers = PresetDrivers::None;
            }
        }
        self.controls = staged;
        for &c in &batch.commands[start..] {
            self.fields.paint(c);
        }
        Ok(())
    }
    /// Stub fixed step. Only the clock advances until solver integration.
    pub fn step(&mut self) {
        self.tick += 1;
    }
    pub fn probe(&self, norm_x: f32, norm_y: f32) -> Option<ProbeSample> {
        let mask = self.mask();
        let x = normalized_to_cell(norm_x, mask.w)?;
        let y = normalized_to_cell(norm_y, mask.h)?;
        let k = y * mask.w + x;
        let value = |f, default| self.field(f).map_or(default, |v| v.values[k]);
        let eps_r = value(Field::EpsR, 1.);
        let material_kind = match (self.mode(), mask.values[k] != 0) {
            (Mode::Fluid, true) => MaterialKind::Solid,
            (Mode::Fluid, false) => MaterialKind::Fluid,
            (Mode::Em, true) => MaterialKind::Pec,
            (Mode::Em, false) if eps_r > 1. => MaterialKind::Dielectric,
            _ => MaterialKind::Vacuum,
        };
        let source_freq = self
            .em_sources()
            .iter()
            .find(|s| cell(s.norm_x, mask.w) == x && cell(s.norm_y, mask.h) == y)
            .map(|s| s.freq);
        Some(ProbeSample {
            x,
            y,
            material_kind,
            eps_r,
            source_freq,
            dye: value(Field::Dye, 0.),
            speed: value(Field::Speed, 0.),
            pressure: value(Field::Pressure, 0.),
            ez: value(Field::Ez, 0.),
            h_mag: value(Field::HMag, 0.),
        })
    }
}
