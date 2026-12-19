//! Fixed-step fluid simulation and wave staging state.
use crate::command::{
    CommandError, EmSource, MaterialKind, Mode, ProbeSample, ResolutionTier, SimCommand,
    SourceWaveform, TickBatch,
};
use crate::fdtd::Fdtd;
use crate::fluid::{Component, Fluid};
use crate::grid::{normalized_to_cell, FieldView, Grid2D, GridError};
use crate::presets::{
    self, EmPresetDrivers, FluidPresetDrivers, PresetData, PresetDrivers, PresetId,
    PHASED_ARRAY_FREQ, PHASED_ARRAY_RAMP_STEPS, PHASED_ARRAY_SPACING_CELLS, PHASED_ARRAY_X,
    PHASED_ARRAY_Y,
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
    Fluid(Box<Fluid>),
    Em {
        solver: Box<Fdtd>,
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
        let mut mask = Grid2D::new(w, h, 0u8)?;
        if mode == Mode::Em {
            mark_pml_pec(mask.as_mut_slice(), w, h);
        }
        let state = match mode {
            Mode::Fluid => {
                let mut fluid = Fluid::new(w, h, false).expect("validated tier");
                fluid.confinement = 0.2;
                State::Fluid(Box::new(fluid))
            }
            Mode::Em => {
                let eps_r = grid(1.)?;
                let solver = Fdtd::new(
                    w,
                    h,
                    crate::presets::EM_DT,
                    eps_r.view().values,
                    1.0,
                    true,
                    true,
                )
                .map_err(|_| GridError)?;
                State::Em {
                    solver: Box::new(solver),
                    eps_r,
                }
            }
        };
        Ok(Self { state, mask })
    }

    fn paint(&mut self, command: SimCommand) {
        use SimCommand::*;
        let eps_r = match &mut self.state {
            State::Fluid(fluid) => return fluid.edit(command, self.mask.as_mut_slice()),
            State::Em { eps_r, .. } => eps_r.as_mut_slice(),
        };
        let (x, y, r) = match command {
            PaintDielectric {
                x, y, radius_cells, ..
            }
            | PaintPec { x, y, radius_cells }
            | EraseEm { x, y, radius_cells } => (x, y, radius_cells),
            _ => return,
        };
        let n = self.mask.view().w;
        let (x, y, r) = disk(x, y, r, n);
        let rim = RIM;
        let range = |c: usize| c.saturating_sub(r).max(rim)..(c + r + 1).min(n - rim);
        let mask = self.mask.as_mut_slice();
        for j in range(y) {
            for i in range(x) {
                if !inside(i, j, x, y, r) {
                    continue;
                }
                let k = j * n + i;
                mask[k] = u8::from(matches!(command, PaintPec { .. }));
                eps_r[k] = if let PaintDielectric { eps_r: v, .. } = command {
                    v
                } else {
                    1.
                };
            }
        }
    }

    fn sync_em_materials(&mut self) {
        if let State::Em { solver, eps_r } = &mut self.state {
            solver
                .set_materials(eps_r.view().values, self.mask.view().values)
                .expect("validated EM material and conductor edits");
        }
    }
}

fn mark_pml_pec(mask: &mut [u8], w: usize, h: usize) {
    for y in 0..h {
        mask[y * w] = 1;
        mask[y * w + w - 1] = 1;
    }
    for x in 0..w {
        mask[x] = 1;
        mask[(h - 1) * w + x] = 1;
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod em_tests;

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
                                PHASED_ARRAY_RAMP_STEPS,
                            )?;
                        }
                        for (k, s) in self.sources.iter_mut().enumerate() {
                            s.norm_x = PHASED_ARRAY_X;
                            s.norm_y = PHASED_ARRAY_Y
                                + (k as f32 - (count - 1) as f32 / 2.) * PHASED_ARRAY_SPACING_CELLS
                                    / n as f32;
                            s.phase_rad = k as f32 * phase_step_rad;
                            s.amplitude = 1.0;
                            s.ramp_steps = PHASED_ARRAY_RAMP_STEPS;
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
                let periodic_x = f.inflow.is_some_and(|inflow| inflow.balanced_outlet);
                let mut fluid = Fluid::new_with_boundaries(w, h, periodic_x, false)
                    .expect("validated preset dimensions and boundary topology");
                fluid.confinement = f.vorticity_strength;
                fluid
                    .set_obstacles(f.mask.view().values)
                    .expect("preset obstacle dimensions match fields");
                fluid
                    .set_fields(f.u.view().values, f.v.view().values, f.dye.view().values)
                    .expect("preset initial fields are finite and match dimensions");
                let fields = Fields {
                    state: State::Fluid(Box::new(fluid)),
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
                let mut mask = e.mask;
                mark_pml_pec(mask.as_mut_slice(), w, h);
                let mut solver = Fdtd::new(w, h, e.dt, e.eps_r.view().values, 1.0, true, true)
                    .expect("preset Courant and dimensions validated");
                solver
                    .set_materials(e.eps_r.view().values, mask.view().values)
                    .expect("preset materials validated");
                let fields = Fields {
                    state: State::Em {
                        solver: Box::new(solver),
                        eps_r: e.eps_r,
                    },
                    mask,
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
            (State::Fluid(f), Field::Dye) => Some(f.field(Component::Dye)),
            (State::Fluid(f), Field::Speed) => Some(f.field(Component::Speed)),
            (State::Fluid(f), Field::Pressure) => Some(f.field(Component::Pressure)),
            (State::Em { solver, .. }, Field::Ez) => Some(solver.ez_view()),
            (State::Em { solver, .. }, Field::HMag) => Some(solver.h_mag_view()),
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
        self.fields.sync_em_materials();
        Ok(())
    }
    /// Advance the active fluid or transverse magnetic (TMz) solver.
    pub fn step(&mut self) {
        if let State::Fluid(f) = &mut self.fields.state {
            if let PresetDrivers::Fluid(drivers) = &self.drivers {
                f.drive(drivers, self.tick);
                f.step_with_sweeps(drivers.projection_sweeps);
            } else {
                f.step();
            }
        } else if let State::Em { solver, .. } = &mut self.fields.state {
            let drivers = match &self.drivers {
                PresetDrivers::Em(d) => Some(d),
                _ => None,
            };
            let (w, h) = solver.dimensions();
            let sources = crate::engine_fdtd::sources(&self.controls.sources, drivers, w, h);
            solver.step(&sources);
        }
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

#[cfg(test)]
mod fluid_preset_tests {
    use super::{Component, Field, SimulationEngine, State};
    use crate::command::{Mode, ResolutionTier, SimCommand, TickBatch};
    use crate::presets::PresetId;

    #[test]
    fn jet_inlet_is_applied_on_each_engine_step() {
        let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
        engine
            .apply_batch(&TickBatch {
                tick: 0,
                commands: vec![SimCommand::LoadPreset(PresetId::Jet)],
            })
            .unwrap();
        engine.step();
        let dye = engine.field(Field::Dye).expect("fluid dye");
        let x = crate::grid::normalized_to_cell(0.04, dye.w).unwrap();
        let y = crate::grid::normalized_to_cell(0.50, dye.h).unwrap();
        assert_eq!(dye.values[y * dye.w + x], 1.0);
    }

    #[test]
    fn lid_cavity_refresh_band_is_applied_on_each_engine_step() {
        let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
        engine
            .apply_batch(&TickBatch {
                tick: 0,
                commands: vec![SimCommand::LoadPreset(PresetId::LidCavity)],
            })
            .unwrap();
        engine.step();
        let dye = engine.field(Field::Dye).expect("fluid dye");
        let x = crate::grid::normalized_to_cell(0.20, dye.w).unwrap();
        let y = crate::grid::normalized_to_cell(0.96, dye.h).unwrap();
        assert!((dye.values[y * dye.w + x] - 0.8).abs() < 0.01);
    }

    #[test]
    fn von_karman_500_steps_preserve_freestream_and_low_divergence() {
        let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
        engine
            .apply_batch(&TickBatch {
                tick: 0,
                commands: vec![SimCommand::LoadPreset(PresetId::VonKarman)],
            })
            .unwrap();
        for _ in 0..500 {
            engine.step();
        }

        let State::Fluid(fluid) = &engine.fields.state else {
            panic!("expected fluid solver");
        };
        let u = fluid.field(Component::U);
        let dye = fluid.field(Component::Dye);
        let mask = engine.mask();
        let column = u.w / 2;
        let (mut sum_u, mut column_count) = (0.0f64, 0usize);
        let (mut div_sq_sum, mut max_div, mut fluid_count) = (0.0f64, 0.0f32, 0usize);
        let divergence = fluid.divergence();
        for y in 0..u.h {
            let k = y * u.w + column;
            if mask.values[k] == 0 {
                sum_u += u.values[k] as f64;
                column_count += 1;
            }
        }
        for (k, &div) in divergence.iter().enumerate() {
            if mask.values[k] == 0 {
                div_sq_sum += f64::from(div).powi(2);
                max_div = max_div.max(div.abs());
                fluid_count += 1;
            }
        }
        let mean_u = (sum_u / column_count as f64) as f32;
        let rms_div = (div_sq_sum / fluid_count as f64).sqrt();
        let cylinder_reached = (u.w / 5..u.w / 2).any(|x| {
            (0..u.h).any(|y| {
                let k = y * u.w + x;
                mask.values[k] == 0 && dye.values[k] > 0.1
            })
        });
        println!(
            "build {:?} measured Von Karman after 500 steps: mid-column mean u={mean_u}, RMS divergence={rms_div}, max divergence={max_div}, tracer reached cylinder zone={cylinder_reached}",
            std::env::current_exe()
        );
        // Targets: mean u within 5% of the 1.6 inlet and global divergence near zero.
        assert!((mean_u - 1.6).abs() / 1.6 < 0.05, "mean u={mean_u}");
        assert!(rms_div < 2e-3, "RMS divergence={rms_div}");
        assert!(max_div < 1e-2, "maximum divergence={max_div}");
        assert!(cylinder_reached, "dye did not reach the cylinder region");
    }
}
