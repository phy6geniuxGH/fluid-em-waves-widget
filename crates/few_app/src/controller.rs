//! Integration glue: routes egui input through the pure resolver and the controls, applies
//! the resulting intents to the simulation driver and window shell, and paints overlays.
//! No solver logic (rule 3): everything reaching the engine is a `SimCommand`.

use eframe::egui::{self, Pos2, Rect};
use few_core::colormap::Colormap;
use few_core::command::{Mode, ResolutionTier, SimCommand, SourceWaveform};

use crate::input::{self, InputEvent, InputResolver};
use crate::input_bridge;
use crate::settings::Settings;
use crate::sim::SimDriver;
use crate::theme::Theme;
use crate::ui_action::{UiAction, UiView};
use crate::ui_feedback as fb;
use crate::window::Shell;

/// Side effects only the app can perform (window visibility, closing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Hide,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pill {
    Radius,
    Freq(u32),
}

pub struct Controller {
    pub resolver: InputResolver,
    pub probe_enabled: bool,
    pub popover_open: bool,
    pub theme: Theme,
    pill: Option<(Pill, f64, Pos2)>,
    touch_start: Option<f64>,
    hover: Option<Pos2>,
}

impl Controller {
    pub fn new(settings: &Settings) -> Self {
        let a = &settings.appearance;
        let s = &settings.simulation;
        let mut resolver = InputResolver::default();
        resolver.brush_radius = s.brush_radius.clamp(1, 32);
        if s.em_permittivity.is_finite() {
            resolver.em_permittivity = s.em_permittivity.clamp(1.0, 16.0);
        }
        resolver.em_waveform = if s.em_waveform == "pulse" {
            SourceWaveform::GaussianPulse
        } else {
            SourceWaveform::Sine
        };
        Self {
            resolver,
            probe_enabled: a.probe_enabled,
            popover_open: false,
            theme: Theme::from_key(&a.theme),
            pill: None,
            touch_start: None,
            hover: None,
        }
    }

    /// Mirror controller state into settings (window and mode are recorded by the app).
    pub fn record(&self, settings: &mut Settings, sim: &SimDriver) {
        let a = &mut settings.appearance;
        a.theme = self.theme.as_key().to_string();
        a.fluid_colormap = sim.fluid_map.as_key().to_string();
        a.em_colormap = sim.em_map.as_key().to_string();
        a.probe_enabled = self.probe_enabled;
        let s = &mut settings.simulation;
        s.brush_radius = self.resolver.brush_radius;
        s.em_permittivity = self.resolver.em_permittivity;
        s.em_waveform = match self.resolver.em_waveform {
            SourceWaveform::Sine => "sine",
            SourceWaveform::GaussianPulse => "pulse",
        }
        .to_string();
        s.resolution = match sim.engine.resolution() {
            ResolutionTier::Low => "low",
            ResolutionTier::Medium => "medium",
            ResolutionTier::High => "high",
        }
        .to_string();
    }

    pub fn view(&self, sim: &SimDriver, shell: &Shell, tray: bool, canvas: Rect) -> UiView {
        let mode = sim.engine.mode();
        let probe = self
            .hover
            .filter(|_| self.resolver.probe_visible(self.probe_enabled, true))
            .and_then(|p| input::screen_to_norm(p, canvas))
            .and_then(|(x, y)| sim.engine.probe(x, y));
        UiView {
            mode,
            paused: sim.paused,
            speed: sim.speed,
            brush_radius: self.resolver.brush_radius,
            em_permittivity: self.resolver.em_permittivity,
            em_waveform: self.resolver.em_waveform,
            em_pec_brush: self.resolver.em_pec_brush,
            tier: sim.engine.resolution(),
            colormap: match mode {
                Mode::Fluid => sim.fluid_map,
                Mode::Em => sim.em_map,
            },
            active_preset: sim.engine.preset(),
            theme: self.theme,
            opacity: shell.opacity,
            pinned: shell.pinned,
            expanded: shell.expanded,
            edge_peek: shell.edge_peek,
            probe_enabled: self.probe_enabled,
            probe,
            tray_available: tray,
            preset_popover_open: self.popover_open,
        }
    }

    /// Translate this frame's events and resolve them. Pointer events are consumed by the
    /// controls when `pointer_on_ui`; keys are consumed while a widget wants the keyboard.
    pub fn route_input(
        &mut self,
        ctx: &egui::Context,
        canvas: Rect,
        pointer_on_ui: bool,
        sim: &mut SimDriver,
        tray: bool,
    ) -> Vec<input::UiAction> {
        let (events, hover, now, mods, keyboard_busy) = ctx.input(|i| {
            (
                i.events.clone(),
                i.pointer.hover_pos(),
                i.time,
                i.modifiers,
                false,
            )
        });
        let keyboard_busy = keyboard_busy || ctx.egui_wants_keyboard_input();
        self.hover = hover.filter(|p| canvas.contains(*p) && !pointer_on_ui);
        let translated =
            input_bridge::translate_events(&events, canvas, hover, now, mods, self.touch_start);
        let mut actions = Vec::new();
        for event in translated {
            match event {
                InputEvent::TouchDown { time, .. } => self.touch_start = Some(time),
                InputEvent::TouchUp { .. } | InputEvent::TouchCancel => self.touch_start = None,
                _ => {}
            }
            let consumed = match event {
                InputEvent::Key(_) => keyboard_busy,
                _ => pointer_on_ui,
            };
            let mode = sim.engine.mode();
            let sources = sim.engine.em_sources().to_vec();
            let out = self.resolver.resolve(
                event,
                mode,
                canvas,
                &sources,
                consumed,
                self.popover_open,
                tray,
            );
            for c in out.commands {
                sim.push(c);
            }
            actions.extend(out.actions);
        }
        if !self.resolver.is_dragging() {
            self.touch_start = None;
        }
        // Long-press needs a tick while the finger rests without events.
        if let Some(wait) = input_bridge::touch_hold_deadline(self.touch_start, now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        actions
    }

    /// Apply resolver intents (keys, scroll pills).
    pub fn apply_input(
        &mut self,
        action: input::UiAction,
        ctx: &egui::Context,
        sim: &mut SimDriver,
        shell: &mut Shell,
        now: f64,
    ) -> Option<Effect> {
        use input::UiAction as A;
        match action {
            A::TogglePause => self.apply(UiAction::TogglePause, ctx, sim, shell),
            A::SingleStep => self.apply(UiAction::SingleStep, ctx, sim, shell),
            A::SpeedDown => {
                sim.speed_step(false);
                None
            }
            A::SpeedUp => {
                sim.speed_step(true);
                None
            }
            A::ToggleExpand => self.apply(UiAction::ToggleExpand, ctx, sim, shell),
            A::TogglePin => self.apply(UiAction::TogglePin, ctx, sim, shell),
            A::ToggleProbe => self.apply(UiAction::ToggleProbe, ctx, sim, shell),
            A::CycleColormap => self.apply(UiAction::CycleColormap, ctx, sim, shell),
            A::ToggleTheme => self.apply(UiAction::ToggleTheme, ctx, sim, shell),
            A::ClosePopover => {
                self.popover_open = false;
                None
            }
            A::HideToTray => Some(Effect::Hide),
            A::ShowBrushRadiusPill(_) => {
                self.show_pill(Pill::Radius, now, ctx);
                None
            }
            A::ShowSourceFreqPill(id) => {
                self.show_pill(Pill::Freq(id), now, ctx);
                None
            }
        }
    }

    fn show_pill(&mut self, pill: Pill, now: f64, ctx: &egui::Context) {
        if let Some(at) = self.hover.or_else(|| ctx.input(|i| i.pointer.hover_pos())) {
            self.pill = Some((pill, now, at));
            ctx.request_repaint();
        }
    }

    /// Apply a control intent from the bar, inspector or popover.
    pub fn apply(
        &mut self,
        action: UiAction,
        ctx: &egui::Context,
        sim: &mut SimDriver,
        shell: &mut Shell,
    ) -> Option<Effect> {
        match action {
            UiAction::SwitchMode(m) => sim.push(SimCommand::SwitchMode(m)),
            UiAction::TogglePause => sim.toggle_pause(),
            UiAction::SingleStep => sim.single_step(),
            UiAction::Reset => sim.push(SimCommand::Reset),
            UiAction::TogglePresetPopover => self.popover_open = !self.popover_open,
            UiAction::LoadPreset(id) => {
                sim.push(SimCommand::LoadPreset(id));
                self.popover_open = false;
            }
            UiAction::TogglePin => ctx.send_viewport_cmd(shell.toggle_pin()),
            UiAction::ToggleExpand => {
                let (outer, monitor) =
                    ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
                for cmd in shell.toggle_expanded(outer, monitor) {
                    ctx.send_viewport_cmd(cmd);
                }
                self.popover_open = false;
            }
            UiAction::HideOrClose => return Some(Effect::Close),
            UiAction::SetSpeed(s) => sim.speed = crate::clock::snap_speed(s),
            UiAction::SetBrushRadius(r) => self.resolver.brush_radius = r.clamp(1, 32),
            UiAction::SetEmPermittivity(e) if e.is_finite() => {
                self.resolver.em_permittivity = e.clamp(1.0, 16.0);
            }
            UiAction::SetEmPermittivity(_) => {}
            UiAction::SetEmWaveform(w) => self.resolver.em_waveform = w,
            UiAction::ToggleEmPecBrush => self.resolver.em_pec_brush = !self.resolver.em_pec_brush,
            UiAction::SetResolution(t) => sim.push(SimCommand::SetResolution(t)),
            UiAction::SetColormap(c) => sim.set_colormap(c),
            UiAction::CycleColormap => sim.cycle_colormap(),
            UiAction::ToggleProbe => self.probe_enabled = !self.probe_enabled,
            UiAction::SetOpacity(o) => shell.set_opacity(o),
            UiAction::ToggleTheme => self.set_theme(self.theme.toggle(), ctx, sim),
            UiAction::ToggleEdgePeek => shell.edge_peek = !shell.edge_peek,
        }
        None
    }

    /// Switch theme; the EM map follows when it is the other theme's default
    /// (Berlin for Dark, Vik for Light), so a user-picked map is kept.
    pub fn set_theme(&mut self, theme: Theme, ctx: &egui::Context, sim: &mut SimDriver) {
        if sim.em_map == em_default(self.theme) {
            sim.em_map = em_default(theme);
        }
        self.theme = theme;
        theme.apply(ctx);
        sim.mark_dirty();
    }

    /// Brush circle, EM source handles, scroll pills and the long-press ring.
    pub fn paint_overlays(&self, painter: &egui::Painter, canvas: Rect, sim: &SimDriver, now: f64) {
        let tokens = self.theme.tokens();
        let mode = sim.engine.mode();
        if mode == Mode::Em {
            let sources = sim.engine.em_sources();
            let hovered = self
                .hover
                .and_then(|p| input::hit_test_source(p, canvas, sources));
            fb::paint_em_sources(painter, canvas, sources, hovered, None, tokens);
        }
        if let Some(p) = self.hover {
            let side = sim.engine.mask().w;
            let r = fb::brush_radius_px(self.resolver.brush_radius, side, canvas);
            let erase = painter.ctx().input(|i| i.modifiers.shift);
            fb::paint_brush_circle(painter, p, r, tokens.text_primary, erase, tokens);
        }
        if let Some((pill, at, anchor)) = self.pill {
            match pill {
                Pill::Radius => {
                    fb::paint_radius_pill(
                        painter,
                        canvas,
                        anchor,
                        self.resolver.brush_radius,
                        at,
                        now,
                        tokens,
                    );
                }
                Pill::Freq(id) => {
                    if let Some(s) = sim.engine.em_sources().iter().find(|s| s.id == id) {
                        fb::paint_freq_pill(painter, canvas, anchor, s.freq, at, now, tokens);
                    }
                }
            }
            if let Some(wait) = fb::pill_deadline(at, now) {
                painter
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(wait));
            }
        }
        if let (Some(start), Some(p)) = (
            self.touch_start,
            painter.ctx().input(|i| i.pointer.hover_pos()),
        ) {
            let progress = if self.resolver.touch_long_press_active() {
                1.0
            } else {
                fb::long_press_progress(start, now, input::TOUCH_LONG_PRESS_SECS)
            };
            fb::paint_long_press_ring(painter, p, progress, tokens.accent, tokens);
        }
    }
}

/// Default EM colormap per theme (`colormap.rs` docs): dark-centred Berlin on Dark,
/// light-centred Vik on Light.
pub fn em_default(theme: Theme) -> Colormap {
    match theme {
        Theme::Dark => Colormap::Berlin,
        Theme::Light => Colormap::Vik,
    }
}

/// Colormap per mode from settings keys (unknown keys fall back to the mode default).
pub fn colormaps_from(settings: &Settings) -> (Colormap, Colormap) {
    let a = &settings.appearance;
    (
        Colormap::from_key_for_mode(&a.fluid_colormap, Mode::Fluid),
        Colormap::from_key_for_mode(&a.em_colormap, Mode::Em),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_through_controller() {
        let mut s = Settings::default();
        s.simulation.brush_radius = 12;
        s.simulation.em_waveform = "pulse".into();
        s.appearance.theme = "light".into();
        s.appearance.probe_enabled = false;
        let c = Controller::new(&s);
        assert_eq!(c.resolver.brush_radius, 12);
        assert_eq!(c.resolver.em_waveform, SourceWaveform::GaussianPulse);
        assert_eq!(c.theme, Theme::Light);
        let sim = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
        let mut out = Settings::default();
        c.record(&mut out, &sim);
        assert_eq!(out.simulation.brush_radius, 12);
        assert_eq!(out.simulation.em_waveform, "pulse");
        assert_eq!(out.simulation.resolution, "low");
        assert_eq!(out.appearance.theme, "light");
        assert!(!out.appearance.probe_enabled);
    }

    #[test]
    fn theme_switch_moves_default_em_map_only() {
        let ctx = egui::Context::default();
        let mut c = Controller::new(&Settings::default());
        let mut sim = SimDriver::new(Mode::Em, ResolutionTier::Low);
        c.set_theme(Theme::Light, &ctx, &mut sim);
        assert_eq!(sim.em_map, Colormap::Vik);
        sim.em_map = Colormap::PuOr;
        c.set_theme(Theme::Dark, &ctx, &mut sim);
        assert_eq!(sim.em_map, Colormap::PuOr, "user choice kept");
    }

    #[test]
    fn bad_settings_values_are_clamped() {
        let mut s = Settings::default();
        s.simulation.brush_radius = 0;
        s.simulation.em_permittivity = f32::NAN;
        let c = Controller::new(&s);
        assert_eq!(c.resolver.brush_radius, 1);
        assert!(c.resolver.em_permittivity.is_finite());
    }

    #[test]
    fn control_intents_reach_driver_and_shell() {
        let ctx = egui::Context::default();
        let mut c = Controller::new(&Settings::default());
        let mut sim = SimDriver::new(Mode::Fluid, ResolutionTier::Low);
        let mut shell = Shell::default();
        c.apply(UiAction::TogglePause, &ctx, &mut sim, &mut shell);
        assert!(sim.paused);
        c.apply(UiAction::SetBrushRadius(99), &ctx, &mut sim, &mut shell);
        assert_eq!(c.resolver.brush_radius, 32);
        c.apply(UiAction::SetSpeed(3.5), &ctx, &mut sim, &mut shell);
        assert_eq!(sim.speed, 4.0);
        c.apply(
            UiAction::SetColormap(Colormap::Inferno),
            &ctx,
            &mut sim,
            &mut shell,
        );
        assert_eq!(sim.fluid_map, Colormap::Inferno);
        c.apply(UiAction::TogglePresetPopover, &ctx, &mut sim, &mut shell);
        assert!(c.popover_open);
        c.apply(
            UiAction::LoadPreset(few_core::presets::PresetId::Jet),
            &ctx,
            &mut sim,
            &mut shell,
        );
        assert!(!c.popover_open);
        c.apply(UiAction::SetOpacity(0.1), &ctx, &mut sim, &mut shell);
        assert_eq!(shell.opacity, 0.2);
        assert_eq!(
            c.apply(UiAction::HideOrClose, &ctx, &mut sim, &mut shell),
            Some(Effect::Close)
        );
        assert_eq!(
            c.apply_input(input::UiAction::HideToTray, &ctx, &mut sim, &mut shell, 0.0),
            Some(Effect::Hide)
        );
    }
}
