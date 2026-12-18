//! Top-level app: wires the window shell to egui and draws the field texture.

use std::time::Duration;

use eframe::egui::{self, Color32, Key, Rect, Sense, ViewportCommand};

use crate::settings::Store;
use crate::theme::ThemeTokens;
use crate::window::{self, Edge, Shell, ShellInput};

const GRID: usize = 256;
const TOKENS: ThemeTokens = ThemeTokens::DARK;

pub struct FewApp {
    shell: Shell,
    store: Store,
    texture: Option<egui::TextureHandle>,
    rgba: Vec<u8>,
    step: u32,
    frames: u32,
    max_frames: Option<u32>,
}

impl FewApp {
    pub fn new(store: Store, max_frames: Option<u32>) -> Self {
        let w = &store.current.window;
        let mut shell = Shell::default();
        shell.expanded = w.expanded;
        shell.pinned = w.pin_on_top;
        shell.set_opacity(w.opacity);
        shell.edge_peek = w.edge_peek;
        Self {
            shell,
            store,
            texture: None,
            rgba: Vec::new(),
            step: 0,
            frames: 0,
            max_frames,
        }
    }

    fn upload(&mut self, ctx: &egui::Context) -> egui::TextureId {
        self.rgba = few_core::pattern::test_pattern(GRID, GRID, self.step);
        let image = egui::ColorImage::from_rgba_unmultiplied([GRID, GRID], &self.rgba);
        match &mut self.texture {
            Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.texture = Some(ctx.load_texture("field", image, egui::TextureOptions::LINEAR))
            }
        }
        self.texture.as_ref().map(|t| t.id()).unwrap_or_default()
    }

    /// Mirror shell state and normal-state geometry into the settings store.
    fn record_settings(&mut self, outer: Option<Rect>, transition: bool) {
        let w = &mut self.store.current.window;
        w.expanded = self.shell.expanded;
        w.pin_on_top = self.shell.pinned;
        w.opacity = self.shell.opacity;
        w.edge_peek = self.shell.edge_peek;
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

    fn handle_keys(
        &mut self,
        ctx: &egui::Context,
        outer: Option<Rect>,
        monitor: Option<egui::Vec2>,
    ) {
        let (expand, pin) = ctx.input(|i| {
            let plain = i.modifiers.is_none();
            (
                plain && i.key_pressed(Key::E),
                plain && i.key_pressed(Key::P),
            )
        });
        if expand {
            for cmd in self.shell.toggle_expanded(outer, monitor) {
                ctx.send_viewport_cmd(cmd);
            }
        }
        if pin {
            ctx.send_viewport_cmd(self.shell.toggle_pin());
        }
    }

    /// Resize border first, then window drag (top strip or Alt anywhere).
    fn window_interaction(&self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let (hover, pressed, alt) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.modifiers.alt,
            )
        });
        let Some(pos) = hover else { return };
        if let Some(dir) = window::resize_direction(pos, rect, window::BORDER) {
            ctx.set_cursor_icon(window::cursor_for(dir));
            if pressed {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
            return;
        }
        let in_top = pos.y - rect.min.y < window::TOP_ZONE;
        if in_top {
            let strip = Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.min.y + 28.0));
            let fill = TOKENS.bg_surface.gamma_multiply(0.85 * self.shell.opacity);
            ui.painter().rect_filled(strip, 0.0, fill);
        }
        if pressed && (in_top || alt) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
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
        self.handle_keys(&ctx, inp.outer, inp.monitor);
        // Skip geometry on peek/restore transition frames: outer_rect is stale there.
        let transition = was_peeked != self.shell.is_peeked();
        self.record_settings(inp.outer, transition);
        self.store.tick(inp.now);

        let peeked = self.shell.is_peeked();
        let id = (!peeked).then(|| self.upload(&ctx));
        let opacity = self.shell.opacity;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.interact(rect, ui.scope_id().with("canvas"), Sense::click_and_drag());
                if let Some(id) = id {
                    // The field texture is opaque: draw it once with the window opacity so the
                    // composite alpha equals the requested opacity (no backdrop layer underneath).
                    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(id, rect, uv, canvas_tint(opacity));
                    self.window_interaction(ui, rect);
                } else {
                    ui.painter()
                        .rect_filled(rect, 0.0, TOKENS.accent.gamma_multiply(opacity));
                }
            });

        self.frames = self.frames.wrapping_add(1);
        if self.max_frames.is_some_and(|n| self.frames >= n) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if peeked {
            return;
        }
        self.step = self.step.wrapping_add(1);
        // Continuous while animating; a0004 replaces this with the throttled scheduler.
        // While peeked nothing is requested: OS pointer events wake the loop.
        ctx.request_repaint();
        if let Some(secs) = self.shell.next_deadline(inp.now) {
            ctx.request_repaint_after(Duration::from_secs_f64(secs));
        }
    }
}

/// Premultiplied white tint applied to the opaque field texture.
fn canvas_tint(opacity: f32) -> Color32 {
    Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::canvas_tint;

    #[test]
    fn canvas_alpha_equals_requested_opacity() {
        for (opacity, alpha) in [(0.2, 51), (0.5, 128), (1.0, 255)] {
            let c = canvas_tint(opacity);
            // Opaque texel times premultiplied tint gives exactly `alpha` over a clear background.
            assert_eq!(c.a(), alpha);
            assert_eq!(c.r(), alpha);
        }
    }
}
