//! Simulation driver: owns the engine, queues commands per tick, advances fixed steps and
//! rasterizes the active field into a reusable RGBA buffer. No solver math lives here.

use std::time::Instant;

use eframe::egui;
use few_core::colormap::{render_field_rgba, Colormap, FieldScale};
use few_core::command::{Mode, ResolutionTier, SimCommand, TickBatch};
use few_core::{Field, SimulationEngine};

use crate::clock::{self, Clock};

/// Per-frame timings in milliseconds (hook for the b0008 benchmark).
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameTimes {
    pub ticks: u32,
    pub solver_ms: f64,
    pub render_ms: f64,
    pub upload_ms: f64,
}

pub struct SimDriver {
    pub engine: SimulationEngine,
    pub paused: bool,
    pub speed: f32,
    pub fluid_map: Colormap,
    pub em_map: Colormap,
    clock: Clock,
    queue: Vec<SimCommand>,
    rgba: Vec<u8>,
    em_scale: f32,
    dirty: bool,
    pub last: FrameTimes,
}

impl SimDriver {
    pub fn new(mode: Mode, tier: ResolutionTier) -> Self {
        Self {
            engine: SimulationEngine::new(mode, tier),
            paused: false,
            speed: 1.0,
            fluid_map: Colormap::Viridis,
            em_map: Colormap::Berlin,
            clock: Clock::default(),
            queue: Vec::new(),
            rgba: Vec::new(),
            em_scale: 1e-3,
            dirty: true,
            last: FrameTimes::default(),
        }
    }

    /// Queue a command for the current tick. Applied at the start of the next frame.
    pub fn push(&mut self, command: SimCommand) {
        self.queue.push(command);
        self.dirty = true;
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.clock.reset();
    }

    /// Single step: pauses if running, then advances exactly one tick.
    pub fn single_step(&mut self) {
        self.paused = true;
        self.clock.request_single_step();
    }

    pub fn speed_step(&mut self, up: bool) {
        self.speed = clock::step_speed(self.speed, up);
    }

    pub fn cycle_colormap(&mut self) {
        let (list, current): (&[Colormap], &mut Colormap) = match self.engine.mode() {
            Mode::Fluid => (&Colormap::SEQUENTIAL, &mut self.fluid_map),
            Mode::Em => (&Colormap::DIVERGING, &mut self.em_map),
        };
        let i = list.iter().position(|m| m == current).unwrap_or(0);
        *current = list[(i + 1) % list.len()];
        self.dirty = true;
    }

    /// Set the colormap of the active mode family; ignored if it belongs to the other family.
    pub fn set_colormap(&mut self, map: Colormap) {
        match (self.engine.mode(), map.is_diverging()) {
            (Mode::Fluid, false) => self.fluid_map = map,
            (Mode::Em, true) => self.em_map = map,
            _ => return,
        }
        self.dirty = true;
    }

    /// Force a re-render without a tick (theme change).
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// True when the displayed image is stale without a tick (edits, colormap change).
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Presentation gate: unfocused windows present at most 30 times per second.
    pub fn present_gate(&mut self, now: f64, focused: bool) -> bool {
        self.clock.should_present(now, focused)
    }

    pub fn until_present(&self, now: f64) -> f64 {
        self.clock.until_present(now)
    }

    /// Apply queued edits now, independent of the presentation gate (paused edits show at
    /// once). Invalid batches are dropped whole; the engine applies nothing on error.
    pub fn apply_pending(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let batch = TickBatch {
            tick: self.engine.tick(),
            commands: std::mem::take(&mut self.queue),
        };
        let _ = self.engine.apply_batch(&batch);
    }

    /// True while work is waiting for the next presented frame.
    pub fn pending(&self) -> bool {
        self.dirty || !self.queue.is_empty() || self.clock.step_pending()
    }

    /// Apply queued commands, then advance the ticks owed. `visible` is false when hidden
    /// or peeked. Returns the number of ticks advanced.
    pub fn frame(&mut self, now: f64, visible: bool) -> u32 {
        let start = Instant::now();
        self.apply_pending();
        let ticks = self.clock.advance(now, self.speed, visible && !self.paused);
        for _ in 0..ticks {
            self.engine.step();
        }
        self.last.ticks = ticks;
        self.last.solver_ms = start.elapsed().as_secs_f64() * 1e3;
        ticks
    }

    /// Smoke and capture runs: exactly one tick per frame (unless paused), independent of
    /// wall-clock time, so `--frames N` always means N simulation steps.
    pub fn frame_fixed(&mut self) -> u32 {
        let start = Instant::now();
        self.apply_pending();
        // A stopped clock consumes any single step and keeps no wall-time debt.
        let single = self.clock.advance(0.0, 0.0, false);
        let ticks = if self.paused { single } else { 1 };
        for _ in 0..ticks {
            self.engine.step();
        }
        self.last.ticks = ticks;
        self.last.solver_ms = start.elapsed().as_secs_f64() * 1e3;
        ticks
    }

    pub fn upload(
        &mut self,
        texture: &mut Option<egui::TextureHandle>,
        ctx: &egui::Context,
    ) -> egui::TextureId {
        let (rgba, size) = self.render();
        let start = std::time::Instant::now();
        let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba);
        match texture {
            Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
            None => *texture = Some(ctx.load_texture("field", image, egui::TextureOptions::LINEAR)),
        }
        // Texture conversion and submission, timed apart from rasterization.
        self.last.upload_ms = start.elapsed().as_secs_f64() * 1e3;
        texture.as_ref().map(|t| t.id()).unwrap_or_default()
    }

    /// Rasterize the displayed field. Returns the RGBA slice and its `[width, height]`.
    pub fn render(&mut self) -> (&[u8], [usize; 2]) {
        let start = Instant::now();
        self.dirty = false;
        let mode = self.engine.mode();
        let (field, map) = match mode {
            Mode::Fluid => (Field::Dye, self.fluid_map),
            Mode::Em => (Field::Ez, self.em_map),
        };
        let view = self.engine.field(field).expect("mode field exists");
        let (w, h) = (view.w, view.h);
        let scale = match mode {
            Mode::Fluid => FieldScale::MinMax { min: 0.0, max: 1.0 },
            Mode::Em => {
                // Slowly decaying peak keeps waves visible without flicker between frames.
                let peak = view.values.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                self.em_scale = (self.em_scale * 0.98).max(peak).max(1e-3);
                FieldScale::SignedSqrt {
                    max_abs: self.em_scale,
                }
            }
        };
        self.rgba.resize(w * h * 4, 0);
        let mask = self.engine.mask();
        let eps = self.engine.field(Field::EpsR).map(|v| v.values);
        let ok = render_field_rgba(
            mode,
            view.values,
            w,
            h,
            map,
            scale,
            Some(mask.values),
            eps,
            &mut self.rgba,
        );
        debug_assert!(ok.is_ok(), "engine views always match their grid");
        self.last.render_ms = start.elapsed().as_secs_f64() * 1e3;
        (&self.rgba, [w, h])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_frames_step_once_each_and_honour_pause() {
        let mut d = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
        d.speed = 4.0;
        assert_eq!((0..5).map(|_| d.frame_fixed()).sum::<u32>(), 5);
        d.paused = true;
        assert_eq!(d.frame_fixed(), 0);
        d.single_step();
        assert_eq!(d.frame_fixed(), 1);
        assert_eq!(d.frame_fixed(), 0);
    }

    #[test]
    fn paused_edits_apply_without_advancing() {
        let mut d = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
        d.paused = true;
        d.push(SimCommand::PaintFluidSolid {
            x: 0.5,
            y: 0.5,
            radius_cells: 4,
        });
        assert_eq!(d.frame(0.0, true), 0);
        assert_eq!(d.frame(1.0, true), 0);
        assert_eq!(d.engine.tick(), 0);
        assert!(d.engine.mask().values.iter().any(|&m| m != 0));
    }

    #[test]
    fn apply_pending_without_frame() {
        let mut d = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
        d.paused = true;
        d.push(SimCommand::PaintFluidSolid {
            x: 0.5,
            y: 0.5,
            radius_cells: 4,
        });
        assert!(d.pending());
        d.apply_pending();
        assert!(d.engine.mask().values.iter().any(|&m| m != 0));
        assert_eq!(d.engine.tick(), 0);
    }

    #[test]
    fn single_step_pauses_and_advances_one() {
        let mut d = SimDriver::new(Mode::Em, ResolutionTier::Low);
        d.frame(0.0, true);
        d.single_step();
        assert!(d.paused);
        assert_eq!(d.frame(0.016, true), 1);
        assert_eq!(d.frame(0.032, true), 0);
        assert_eq!(d.engine.tick(), 1);
    }

    #[test]
    fn hidden_does_not_advance() {
        let mut d = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
        d.frame(0.0, false);
        assert_eq!(d.frame(1.0, false), 0);
    }

    #[test]
    fn render_sizes_match_tier_and_reuse_buffer() {
        let mut d = SimDriver::new(Mode::Em, ResolutionTier::Low);
        let (rgba, [w, h]) = d.render();
        assert_eq!(rgba.len(), w * h * 4);
        let ptr = rgba.as_ptr();
        let (again, _) = d.render();
        assert_eq!(
            again.as_ptr(),
            ptr,
            "steady-state render must not reallocate"
        );
    }

    #[test]
    fn colormap_cycles_within_mode_family() {
        let mut d = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
        for _ in 0..4 {
            d.cycle_colormap();
            assert!(!d.fluid_map.is_diverging());
        }
        assert_eq!(d.fluid_map, Colormap::Viridis);
    }

    #[test]
    fn replay_equal_at_equal_ticks_across_render_rates() {
        let stroke = SimCommand::PaintFluidSolid {
            x: 0.3,
            y: 0.6,
            radius_cells: 3,
        };
        let run = |fps: f64| {
            let mut d = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
            d.push(stroke);
            let mut k = 0u32;
            while d.engine.tick() < 120 {
                d.frame(f64::from(k) / fps, true);
                k += 1;
            }
            (d.engine.tick(), d.engine.mask().values.to_vec())
        };
        let (t30, m30) = run(30.0);
        let (t60, m60) = run(60.0);
        assert_eq!(t30.min(t60), 120);
        assert_eq!(m30, m60);
    }
}
