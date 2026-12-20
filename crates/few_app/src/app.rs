//! Top-level app: wires the window shell and the simulation driver to egui.

use std::time::Duration;

use eframe::egui::{self, Color32, Rect, Sense, ViewportCommand};

use few_core::command::{Mode, ResolutionTier};

use crate::cli::Cli;
use crate::clock;
use crate::controller::{self, Controller, Effect};
use crate::settings::Store;
use crate::sim::SimDriver;
use crate::theme::ThemeTokens;
use crate::tray::{self, CloseOutcome, Tray, TrayAction};
use crate::ui_action::UiAction;
use crate::window::{self, Edge, Shell, ShellInput};
use crate::{ui_bar, ui_inspector};

const TOKENS: ThemeTokens = ThemeTokens::DARK;

pub struct FewApp {
    shell: Shell,
    store: Store,
    sim: SimDriver,
    ctrl: Controller,
    texture: Option<egui::TextureHandle>,
    frames: u32,
    max_frames: Option<u32>,
    screenshot: Option<std::path::PathBuf>,
    shot_requested_at: Option<u32>,
    shot: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
    tray: Option<Tray>,
    hidden: bool,
    quitting: bool,
}

impl FewApp {
    pub fn new(ctx: &egui::Context, store: Store, cli: Cli) -> Self {
        let w = &store.current.window;
        let mut shell = Shell::default();
        shell.expanded = w.expanded;
        shell.pinned = w.pin_on_top;
        shell.set_opacity(w.opacity);
        shell.edge_peek = w.edge_peek;
        let s = &store.current.simulation;
        let saved = if s.mode == "em" {
            Mode::Em
        } else {
            Mode::Fluid
        };
        let mode = cli.preset.map(|p| p.mode()).or(cli.mode).unwrap_or(saved);
        let tier = match s.resolution.as_str() {
            "low" => ResolutionTier::Low,
            "high" => ResolutionTier::High,
            _ => ResolutionTier::Medium,
        };
        let mut sim = SimDriver::new(mode, tier);
        sim.speed = clock::snap_speed(s.speed);
        (sim.fluid_map, sim.em_map) = controller::colormaps_from(&store.current);
        let mut ctrl = Controller::new(&store.current);
        let theme = cli.theme.unwrap_or(ctrl.theme);
        ctrl.set_theme(theme, ctx, &mut sim);
        if let Some(preset) = cli.preset {
            sim.push(few_core::command::SimCommand::LoadPreset(preset));
        }
        Self {
            shell,
            store,
            sim,
            ctrl,
            texture: None,
            frames: 0,
            max_frames: cli.frames,
            screenshot: cli.screenshot,
            shot_requested_at: None,
            shot: Default::default(),
            tray: Tray::new(
                ctx,
                TOKENS.accent.to_array()[..3].try_into().unwrap_or([0; 3]),
            ),
            hidden: false,
            quitting: false,
        }
    }

    /// Advance the simulation and schedule the next repaint (ARCHITECTURE.md section 4).
    /// Returns true when a new frame should be uploaded.
    fn sim_frame(&mut self, ctx: &egui::Context, now: f64, hidden: bool, active: bool) -> bool {
        let visible = !hidden;
        let smoke = self.max_frames.is_some();
        // Edits apply at once, whatever the presentation gate says.
        self.sim.apply_pending();
        // Hidden frames bypass the gate so the clock resets on entry and credits no
        // hidden time on restore.
        let gate = smoke || hidden || self.sim.present_gate(now, active);
        let ticks = if smoke {
            // Passes that wait for the screenshot callback must not advance the engine.
            if smoke_steps(self.frames, self.max_frames) {
                self.sim.frame_fixed()
            } else {
                0
            }
        } else if gate {
            self.sim.frame(now, visible)
        } else {
            0
        };
        let present = visible && gate && (ticks > 0 || self.sim.dirty());
        // Paused, hidden, minimized or peeked with nothing pending: no repaint request.
        // Pending paused work (edit, single step) wakes at the next permitted presentation.
        if visible && (!self.sim.paused || self.sim.pending() || smoke) {
            if active || smoke {
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(
                    self.sim
                        .until_present(now)
                        .max(clock::UNFOCUSED_PERIOD / 4.0),
                ));
            }
        }
        present
    }

    /// End of a `--frames` run: close, or capture the window first with `--screenshot`.
    fn finish_smoke(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        let slot = self.shot.clone();
        let requested = *self.shot_requested_at.get_or_insert_with(|| {
            let wake = ctx.clone();
            ctx.request_screenshot(move |img| {
                if let Ok(mut s) = slot.lock() {
                    *s = Some(img);
                }
                wake.request_repaint();
            });
            self.frames
        });
        let image = self.shot.lock().ok().and_then(|mut s| s.take());
        if let Some(img) = image {
            let [w, h] = img.resolution();
            let rgba: Vec<u8> = img
                .pixels()
                .iter()
                .flat_map(|c| c.to_srgba_unmultiplied())
                .collect();
            if let Err(e) = crate::png::save(&path, w as u32, h as u32, &rgba) {
                eprintln!("fluid_em_waves_widget: screenshot {}: {e}", path.display());
                std::process::exit(1);
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if self.frames > requested + 120 {
            eprintln!("fluid_em_waves_widget: screenshot never arrived");
            std::process::exit(1);
        }
    }

    fn set_hidden(&mut self, ctx: &egui::Context, hidden: bool) {
        self.hidden = hidden;
        ctx.send_viewport_cmd(ViewportCommand::Visible(!hidden));
        if !hidden {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let Some(actions) = self.tray.as_ref().map(Tray::poll) else {
            return;
        };
        for action in actions {
            match action {
                TrayAction::ToggleVisible => self.set_hidden(ctx, !self.hidden),
                TrayAction::Mode => {
                    let next = match self.sim.engine.mode() {
                        Mode::Fluid => Mode::Em,
                        Mode::Em => Mode::Fluid,
                    };
                    self.sim
                        .push(few_core::command::SimCommand::SwitchMode(next));
                }
                TrayAction::Pause => self.sim.toggle_pause(),
                TrayAction::Reset => self.sim.push(few_core::command::SimCommand::Reset),
                TrayAction::Pin => ctx.send_viewport_cmd(self.shell.toggle_pin()),
                TrayAction::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
        if let Some(t) = &self.tray {
            t.sync(!self.hidden, self.sim.paused, self.shell.pinned);
        }
    }

    /// Close hides to the tray when one exists (UX.md hidden state); otherwise quits.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        let smoke = self.max_frames.is_some_and(|n| self.frames + 1 >= n);
        match tray::close_outcome(self.tray.is_some(), self.quitting || smoke) {
            CloseOutcome::Hide => {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.set_hidden(ctx, true);
            }
            CloseOutcome::Quit => {}
        }
    }

    /// Mirror shell state and normal-state geometry into the settings store.
    fn record_settings(&mut self, outer: Option<Rect>, transition: bool) {
        let w = &mut self.store.current.window;
        w.expanded = self.shell.expanded;
        w.pin_on_top = self.shell.pinned;
        w.opacity = self.shell.opacity;
        w.edge_peek = self.shell.edge_peek;
        let s = &mut self.store.current.simulation;
        s.mode = match self.sim.engine.mode() {
            Mode::Fluid => "fluid",
            Mode::Em => "em",
        }
        .to_string();
        s.speed = self.sim.speed;
        let w = &mut self.store.current.window;
        if transition || self.shell.is_peeked() {
            return;
        }
        w.snapped_edge = self.shell.snapped().map(|e| match e {
            Edge::Left => "left".to_string(),
            Edge::Right => "right".to_string(),
        });
        if let Some(r) = outer {
            w.x = Some(r.min.x.round());
            w.y = Some(r.min.y.round());
            w.width = r.width().round();
            w.height = r.height().round();
        }
    }

    /// Resize border, then Alt+drag anywhere (the top-bar strip drags via its own response).
    /// Returns true when the pointer belongs to the window frame, not the canvas.
    fn window_interaction(ui: &mut egui::Ui, rect: Rect) -> bool {
        let ctx = ui.ctx().clone();
        let (hover, pressed, alt) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.modifiers.alt,
            )
        });
        let Some(pos) = hover else { return false };
        if let Some(dir) = window::resize_direction(pos, rect, window::BORDER) {
            ctx.set_cursor_icon(window::cursor_for(dir));
            if pressed {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
            return true;
        }
        if pressed && alt {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        alt
    }
}

impl eframe::App for FewApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.store.flush();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let inp = ctx.input(|i| ShellInput {
            now: i.time,
            outer: i.viewport().outer_rect,
            monitor: i.viewport().monitor_size,
            pointer_inside: i.pointer.hover_pos().is_some(),
            button_down: i.pointer.any_down(),
        });
        let was_peeked = self.shell.is_peeked();
        for cmd in self.shell.update(inp) {
            ctx.send_viewport_cmd(cmd);
        }
        self.handle_tray(&ctx);
        self.handle_close(&ctx);
        // Skip geometry on peek/restore transition frames: outer_rect is stale there.
        let transition = was_peeked != self.shell.is_peeked();

        let peeked = self.shell.is_peeked();
        let (focused, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (v.focused.unwrap_or(true), v.minimized.unwrap_or(false))
        });
        // Hovering an unfocused pinned widget counts as active (UX.md section 9).
        let active = focused || inp.pointer_inside;
        let hidden = peeked || minimized || self.hidden;
        let present = self.sim_frame(&ctx, inp.now, hidden, active);
        // Record after commands are applied so a paused mode switch is what gets saved.
        self.record_settings(inp.outer, transition);
        self.ctrl.record(&mut self.store.current, &self.sim);
        self.store.tick(inp.now);
        let id = present
            .then(|| self.sim.upload(&mut self.texture, &ctx))
            .or(self.texture.as_ref().map(|t| t.id()));
        let id = if peeked { None } else { id };
        let opacity = self.shell.opacity;
        let tray_ok = self.tray.is_some();
        let tokens = self.ctrl.theme.tokens();
        let mut actions: Vec<UiAction> = Vec::new();
        let mut canvas = Rect::NOTHING;
        let mut pointer_on_ui = false;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let full = ui.max_rect();
                let Some(id) = id else {
                    let accent = peek_accent(tokens, self.sim.engine.mode());
                    ui.painter()
                        .rect_filled(full, 0.0, accent.gamma_multiply(opacity));
                    return;
                };
                let rail = self.shell.expanded.then(|| {
                    Rect::from_min_max(
                        egui::pos2(full.max.x - ui_inspector::INSPECTOR_WIDTH, full.min.y),
                        full.max,
                    )
                });
                let right = rail.map_or(full.max.x, |r| r.min.x);
                // Expanded keeps the bar fixed above the canvas; compact overlays it.
                let top = full.min.y
                    + if self.shell.expanded {
                        ui_bar::TOP_BAR_HEIGHT
                    } else {
                        0.0
                    };
                let area =
                    Rect::from_min_max(egui::pos2(full.min.x, top), egui::pos2(right, full.max.y));
                canvas = letterbox(area);
                // Background only beside the field: one layer per pixel keeps the
                // composite alpha equal to the requested opacity.
                for m in margins(area, canvas) {
                    if m.width() > 0.0 && m.height() > 0.0 {
                        ui.painter()
                            .rect_filled(m, 0.0, tokens.bg_canvas.gamma_multiply(opacity));
                    }
                }
                // Canvas first: controls drawn later win egui's hit test.
                let canvas_resp = ui.interact(
                    canvas,
                    ui.scope_id().with("canvas"),
                    Sense::click_and_drag(),
                );
                // The field texture is opaque: draw it once with the window opacity so the
                // composite alpha equals the requested opacity (no backdrop layer underneath).
                let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(id, canvas, uv, canvas_tint(opacity));
                let view = self.ctrl.view(&self.sim, &self.shell, tray_ok, canvas);
                self.ctrl
                    .paint_overlays(ui.painter(), canvas, &self.sim, inp.now);
                ui_bar::show_probe_chip(ui, canvas, &view);

                let hover = ui.ctx().input(|i| i.pointer.hover_pos());
                // Resize border and Alt+drag take priority over the bar strip.
                let frame_owned = Self::window_interaction(ui, full);
                let in_top = hover.is_some_and(|p| p.y - full.min.y < window::TOP_ZONE);
                if self.shell.expanded || in_top || view.preset_popover_open {
                    let bar = Rect::from_min_size(
                        full.min,
                        egui::vec2(right - full.min.x, ui_bar::TOP_BAR_HEIGHT),
                    );
                    // Empty bar space drags the window; buttons drawn after it take clicks.
                    let strip = ui.interact(bar, ui.scope_id().with("drag"), Sense::drag());
                    if strip.drag_started() && !frame_owned {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    actions.extend(ui_bar::show_top_bar(ui, bar, &view));
                    let anchor = egui::pos2(bar.min.x + 4.0, bar.max.y + 2.0);
                    actions.extend(ui_bar::show_preset_popover(ui, anchor, &view));
                }
                if let Some(rail) = rail {
                    actions.extend(ui_inspector::show_inspector(ui, rail, &view));
                }
                pointer_on_ui = hover.is_some() && (frame_owned || !canvas_resp.hovered());
            });

        let mut effects: Vec<Effect> = Vec::new();
        if canvas != Rect::NOTHING {
            let resolved =
                self.ctrl
                    .route_input(&ctx, canvas, pointer_on_ui, &mut self.sim, tray_ok);
            for a in resolved {
                effects.extend(self.ctrl.apply_input(
                    a,
                    &ctx,
                    &mut self.sim,
                    &mut self.shell,
                    inp.now,
                ));
            }
        }
        for a in actions {
            effects.extend(self.ctrl.apply(a, &ctx, &mut self.sim, &mut self.shell));
        }
        for e in effects {
            match e {
                Effect::Hide if tray_ok => self.set_hidden(&ctx, true),
                Effect::Hide => {}
                Effect::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }

        self.frames = self.frames.wrapping_add(1);
        if self.max_frames.is_some_and(|n| self.frames >= n) {
            self.finish_smoke(&ctx);
        }
        if let Some(secs) = self.shell.next_deadline(inp.now) {
            ctx.request_repaint_after(Duration::from_secs_f64(secs));
        }
    }
}

/// Peek handle colour follows the mode accent (UX.md section 1).
fn peek_accent(tokens: ThemeTokens, mode: Mode) -> Color32 {
    match mode {
        Mode::Fluid => tokens.accent,
        Mode::Em => tokens.accent_em,
    }
}

/// Largest centred square in `area`: the grids are square, so cells stay square.
fn letterbox(area: Rect) -> Rect {
    let side = area.width().min(area.height()).max(0.0);
    Rect::from_center_size(area.center(), egui::vec2(side, side))
}

/// The strips of `area` outside the centred square `canvas` (left and right, or top and bottom).
fn margins(area: Rect, canvas: Rect) -> [Rect; 2] {
    if area.width() >= area.height() {
        [
            Rect::from_min_max(area.min, egui::pos2(canvas.min.x, area.max.y)),
            Rect::from_min_max(egui::pos2(canvas.max.x, area.min.y), area.max),
        ]
    } else {
        [
            Rect::from_min_max(area.min, egui::pos2(area.max.x, canvas.min.y)),
            Rect::from_min_max(egui::pos2(area.min.x, canvas.max.y), area.max),
        ]
    }
}

/// Under `--frames N`, pass `frames` (0-based) advances the engine only for the first N passes.
fn smoke_steps(frames: u32, max_frames: Option<u32>) -> bool {
    max_frames.is_some_and(|n| frames < n)
}

/// Premultiplied white tint applied to the opaque field texture.
fn canvas_tint(opacity: f32) -> Color32 {
    Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::{canvas_tint, letterbox, margins, peek_accent, smoke_steps, TOKENS};
    use eframe::egui::{self, Rect};
    use few_core::command::Mode;

    #[test]
    fn peek_handle_follows_mode_accent() {
        assert_eq!(peek_accent(TOKENS, Mode::Fluid), TOKENS.accent);
        assert_eq!(peek_accent(TOKENS, Mode::Em), TOKENS.accent_em);
    }

    #[test]
    fn letterbox_is_centred_square() {
        let r = super::letterbox(Rect::from_min_max(
            egui::pos2(0.0, 28.0),
            egui::pos2(460.0, 440.0),
        ));
        assert_eq!(r.width(), r.height());
        assert_eq!(r.width(), 412.0);
        assert_eq!(r.center(), egui::pos2(230.0, 234.0));
    }

    #[test]
    fn canvas_alpha_equals_requested_opacity() {
        for (opacity, alpha) in [(0.2, 51), (0.5, 128), (1.0, 255)] {
            let c = canvas_tint(opacity);
            // Opaque texel times premultiplied tint gives exactly `alpha` over a clear background.
            assert_eq!(c.a(), alpha);
            assert_eq!(c.r(), alpha);
        }
    }

    /// Source-over alpha of the layers covering `p`: margin background, then field tint.
    fn composite_alpha(area: Rect, p: egui::Pos2, opacity: f32) -> f32 {
        let canvas = letterbox(area);
        let mut layers = Vec::new();
        for m in margins(area, canvas) {
            if m.width() > 0.0 && m.height() > 0.0 && m.contains(p) {
                layers.push(TOKENS.bg_canvas.gamma_multiply(opacity).a());
            }
        }
        if canvas.contains(p) {
            layers.push(canvas_tint(opacity).a());
        }
        layers.into_iter().fold(0.0, |dst, a| {
            a as f32 / 255.0 + dst * (1.0 - a as f32 / 255.0)
        })
    }

    #[test]
    fn composite_alpha_equals_opacity_at_centre_and_margins() {
        assert_eq!(TOKENS.bg_canvas.a(), 255);
        let wide = Rect::from_min_max(egui::pos2(0.0, 28.0), egui::pos2(460.0, 440.0));
        let tall = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 500.0));
        for (area, margin) in [
            (wide, egui::pos2(5.0, 200.0)),
            (wide, egui::pos2(455.0, 200.0)),
            (tall, egui::pos2(150.0, 10.0)),
            (tall, egui::pos2(150.0, 490.0)),
        ] {
            for opacity in [0.2, 0.5, 1.0] {
                for p in [area.center(), margin] {
                    let a = composite_alpha(area, p, opacity);
                    assert!((a - opacity).abs() < 0.003, "{area:?} {p:?} {opacity}: {a}");
                }
            }
        }
    }

    #[test]
    fn margins_tile_the_area_outside_the_canvas() {
        for area in [
            Rect::from_min_max(egui::pos2(0.0, 28.0), egui::pos2(460.0, 440.0)),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(300.0, 500.0)),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(360.0, 360.0)),
        ] {
            let canvas = letterbox(area);
            let ms = margins(area, canvas);
            let covered: f32 = ms.iter().map(|m| m.area().max(0.0)).sum::<f32>() + canvas.area();
            assert!((covered - area.area()).abs() < 1e-3);
            for m in ms {
                assert!(m.intersect(canvas).area() <= 0.0);
            }
        }
    }

    #[test]
    fn delayed_screenshot_passes_do_not_step() {
        // N stepping passes, then 50 passes waiting for the screenshot callback.
        let n = 60;
        let steps = (0..n + 50).filter(|&f| smoke_steps(f, Some(n))).count();
        assert_eq!(steps, n as usize);
        assert!(!smoke_steps(0, None));
    }
}
