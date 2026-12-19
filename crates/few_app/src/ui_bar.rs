//! Top icon bar (28 px), compact preset popover, and bottom-left hover probe chip (`docs/UX.md`).
//!
//! Strict rule 2 compliance: icons + tooltips only; probe shows concise numeric values only.

use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Pos2, Rect, Stroke, Vec2};
use few_core::command::{MaterialKind, Mode, ProbeSample};

use crate::icons::{icon_button, Icon};
use crate::ui_action::{preset_name, presets_for_mode, UiAction, UiView};

#[cfg(test)]
#[path = "ui_controls_tests.rs"]
mod tests;

/// Height of the top strip in logical pixels (`docs/UX.md` section 1).
pub const TOP_BAR_HEIGHT: f32 = 28.0;

/// Draws the 28 px top icon bar into `bar_rect` and returns emitted [`UiAction`]s.
///
/// In Compact mode, call only when the pointer is within the top hover zone (`TOP_ZONE`) or
/// `view.preset_popover_open` is true. In Expanded mode, always draw.
pub fn show_top_bar(ui: &mut egui::Ui, bar_rect: Rect, view: &UiView) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let tokens = view.theme.tokens();
    let bg = tokens.bg_surface.gamma_multiply(0.92 * view.opacity);
    ui.painter().rect_filled(bar_rect, 0.0, bg);
    ui.painter().line_segment(
        [
            Pos2::new(bar_rect.min.x, bar_rect.max.y),
            Pos2::new(bar_rect.max.x, bar_rect.max.y),
        ],
        Stroke::new(1.0, tokens.border),
    );

    let inner = bar_rect.shrink2(Vec2::new(4.0, 3.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let (mode_icon, next_mode) = match view.mode {
                Mode::Fluid => (Icon::Droplet, Mode::Em),
                Mode::Em => (Icon::Wave, Mode::Fluid),
            };
            if icon_button(
                ui,
                mode_icon,
                "Mode: Fluid / EM Waves (M)",
                true,
                false,
                view.mode,
                tokens,
            )
            .clicked()
            {
                actions.push(UiAction::SwitchMode(next_mode));
            }

            let play_icon = if view.paused { Icon::Play } else { Icon::Pause };
            if icon_button(
                ui,
                play_icon,
                "Play / Pause (Space)",
                view.paused,
                false,
                view.mode,
                tokens,
            )
            .clicked()
            {
                actions.push(UiAction::TogglePause);
            }

            if icon_button(
                ui,
                Icon::StepForward,
                "Single Step (.)",
                false,
                false,
                view.mode,
                tokens,
            )
            .clicked()
            {
                actions.push(UiAction::SingleStep);
            }

            if icon_button(
                ui,
                Icon::Reset,
                "Reset Field (R)",
                false,
                false,
                view.mode,
                tokens,
            )
            .clicked()
            {
                actions.push(UiAction::Reset);
            }

            if !view.expanded
                && icon_button(
                    ui,
                    Icon::Presets,
                    "Presets (1-5)",
                    view.preset_popover_open,
                    false,
                    view.mode,
                    tokens,
                )
                .clicked()
            {
                actions.push(UiAction::TogglePresetPopover);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let close_tip = if view.tray_available {
                    "Hide to Tray (Esc)"
                } else {
                    "Quit"
                };
                if icon_button(ui, Icon::Close, close_tip, false, true, view.mode, tokens).clicked()
                {
                    actions.push(UiAction::HideOrClose);
                }

                let exp_icon = if view.expanded {
                    Icon::ChevronLeft
                } else {
                    Icon::ChevronRight
                };
                if icon_button(
                    ui,
                    exp_icon,
                    "Expand / Collapse (E)",
                    view.expanded,
                    false,
                    view.mode,
                    tokens,
                )
                .clicked()
                {
                    actions.push(UiAction::ToggleExpand);
                }

                if icon_button(
                    ui,
                    Icon::Pin,
                    "Pin on Top (P)",
                    view.pinned,
                    false,
                    view.mode,
                    tokens,
                )
                .clicked()
                {
                    actions.push(UiAction::TogglePin);
                }
            });
        });
    });

    actions
}

/// Draws the anchored preset popover in Compact mode when `view.preset_popover_open` is true.
pub fn show_preset_popover(ui: &mut egui::Ui, anchor: Pos2, view: &UiView) -> Vec<UiAction> {
    let mut actions = Vec::new();
    if !view.preset_popover_open || view.expanded {
        return actions;
    }
    let tokens = view.theme.tokens();
    let presets = presets_for_mode(view.mode);
    let pop_w = 152.0;
    let pop_h = presets.len() as f32 * 24.0 + 10.0;
    let rect = Rect::from_min_size(anchor, Vec2::new(pop_w, pop_h));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), tokens.bg_surface);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, tokens.border),
        egui::StrokeKind::Inside,
    );

    let accent = match view.mode {
        Mode::Fluid => tokens.accent,
        Mode::Em => tokens.accent_em,
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(5.0)), |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for &id in presets {
                let selected = view.active_preset == Some(id);
                let fill = if selected { accent } else { tokens.bg_elevated };
                let text_col = if selected {
                    tokens.icon_active
                } else {
                    tokens.text_primary
                };
                let btn = egui::Button::new(
                    egui::RichText::new(preset_name(id))
                        .color(text_col)
                        .size(12.0),
                )
                .fill(fill)
                .min_size(Vec2::new(pop_w - 10.0, 22.0));
                if ui.add(btn).clicked() {
                    actions.push(UiAction::LoadPreset(id));
                }
            }
        });
    });

    actions
}

/// Formats a [`ProbeSample`] as a concise monospace readout (`docs/UX.md` section 6).
pub fn format_probe(mode: Mode, sample: &ProbeSample) -> String {
    match mode {
        Mode::Fluid => match sample.material_kind {
            MaterialKind::Solid => format!("({}, {}) SOLID", sample.x, sample.y),
            _ => format!(
                "({}, {}) |v|={:.2} d={:.2} p={:+.2}",
                sample.x, sample.y, sample.speed, sample.dye, sample.pressure
            ),
        },
        Mode::Em => {
            let base = match sample.material_kind {
                MaterialKind::Pec => format!("({}, {}) PEC", sample.x, sample.y),
                _ => format!(
                    "({}, {}) Ez={:+.2} |H|={:.2} e={:.2}",
                    sample.x, sample.y, sample.ez, sample.h_mag, sample.eps_r
                ),
            };
            if let Some(freq) = sample.source_freq {
                format!("{base} f={freq:.2}")
            } else {
                base
            }
        }
    }
}

/// Draws the bottom-left hover probe chip inside `canvas_rect` when enabled and hovering.
/// Wraps cleanly within `canvas_rect` (8 px outer margin) so long EM samples never overflow at 240 px.
/// Returns the drawn chip `Rect` when visible.
pub fn show_probe_chip(ui: &mut egui::Ui, canvas_rect: Rect, view: &UiView) -> Option<Rect> {
    if !view.probe_enabled {
        return None;
    }
    let sample = view.probe.as_ref()?;
    let tokens = view.theme.tokens();
    let text = format_probe(view.mode, sample);
    let pad = Vec2::new(6.0, 3.0);
    let max_text_w = (canvas_rect.width() - 16.0 - pad.x * 2.0).max(40.0);
    let galley = ui.painter().layout(
        text,
        FontId::monospace(11.0),
        tokens.text_primary,
        max_text_w,
    );
    let size = galley.size() + pad * 2.0;
    let min = Pos2::new(canvas_rect.min.x + 8.0, canvas_rect.max.y - 8.0 - size.y);
    let chip = Rect::from_min_size(min, size);
    let bg = tokens.bg_elevated.gamma_multiply(0.92 * view.opacity);
    ui.painter().rect_filled(chip, CornerRadius::same(4), bg);
    ui.painter().rect_stroke(
        chip,
        CornerRadius::same(4),
        Stroke::new(1.0, tokens.border),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(min + pad, galley, tokens.text_primary);
    Some(chip)
}
