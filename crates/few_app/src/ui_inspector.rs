//! Fixed 180 px right inspector rail for Expanded state (`docs/UX.md` sections 1 & 3).
//!
//! Strict rule 2 compliance: icon + tooltip + numeric value only (no helper text or section labels).

use eframe::egui::{self, CornerRadius, Pos2, Rect, Stroke, Vec2};
use few_core::command::{Mode, ResolutionTier, SourceWaveform};

use crate::icons::{icon_button, paint_icon, Icon};
use crate::ui_action::{
    colormap_name, colormaps_for_mode, preset_name, presets_for_mode, UiAction, UiView,
};

/// Width of the expanded right inspector rail in logical pixels (`docs/UX.md` section 1).
pub const INSPECTOR_WIDTH: f32 = 180.0;

/// Draws the right inspector rail into `rail_rect` and returns emitted [`UiAction`]s.
pub fn show_inspector(ui: &mut egui::Ui, rail_rect: Rect, view: &UiView) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let tokens = view.theme.tokens();
    let accent = match view.mode {
        Mode::Fluid => tokens.accent,
        Mode::Em => tokens.accent_em,
    };

    ui.painter().rect_filled(
        rail_rect,
        0.0,
        tokens.bg_surface.gamma_multiply(view.opacity),
    );
    ui.painter().line_segment(
        [
            Pos2::new(rail_rect.min.x, rail_rect.min.y),
            Pos2::new(rail_rect.min.x, rail_rect.max.y),
        ],
        Stroke::new(1.0, tokens.border),
    );

    let inner = rail_rect.shrink(6.0);
    let inner_w = inner.width();
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("inspector_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;

                    // Preset section: icon header only (no text heading per rule 2).
                    let (icon_rect, icon_resp) =
                        ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                    paint_icon(
                        ui.painter(),
                        icon_rect,
                        Icon::Presets,
                        tokens.icon_default,
                        false,
                    );
                    icon_resp.on_hover_text("Presets (1-5)");

                    for &id in presets_for_mode(view.mode) {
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
                        .min_size(Vec2::new(inner_w - 8.0, 19.0));
                        if ui.add(btn).clicked() {
                            actions.push(UiAction::LoadPreset(id));
                        }
                    }

                    ui.separator();

                    // Speed slider (`0.25x..4.0x`).
                    let mut speed = view.speed;
                    if icon_slider_f32(
                        ui,
                        Icon::Gauge,
                        "Simulation Speed ([ / ])",
                        &mut speed,
                        0.25..=4.0,
                        format!("{:.2}x", view.speed),
                        tokens,
                    ) {
                        actions.push(UiAction::SetSpeed(speed));
                    }

                    // Brush radius slider (`2..32`).
                    let mut radius = view.brush_radius;
                    if icon_slider_u16(
                        ui,
                        Icon::BrushRadius,
                        "Brush Radius (Scroll)",
                        &mut radius,
                        2..=32,
                        format!("{}", view.brush_radius),
                        tokens,
                    ) {
                        actions.push(UiAction::SetBrushRadius(radius));
                    }

                    // EM-only controls: permittivity slider, waveform toggle, PEC brush toggle.
                    if view.mode == Mode::Em {
                        let mut eps = view.em_permittivity;
                        if icon_slider_f32(
                            ui,
                            Icon::Prism,
                            "Dielectric Permittivity",
                            &mut eps,
                            1.0..=12.0,
                            format!("e={:.2}", view.em_permittivity),
                            tokens,
                        ) {
                            actions.push(UiAction::SetEmPermittivity(eps));
                        }

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if icon_button(
                                ui,
                                Icon::Sine,
                                "Source: Sine (W)",
                                view.em_waveform == SourceWaveform::Sine,
                                false,
                                view.mode,
                                tokens,
                            )
                            .clicked()
                            {
                                actions.push(UiAction::SetEmWaveform(SourceWaveform::Sine));
                            }
                            if icon_button(
                                ui,
                                Icon::Pulse,
                                "Source: Gaussian Pulse (W)",
                                view.em_waveform == SourceWaveform::GaussianPulse,
                                false,
                                view.mode,
                                tokens,
                            )
                            .clicked()
                            {
                                actions
                                    .push(UiAction::SetEmWaveform(SourceWaveform::GaussianPulse));
                            }
                            let pec_fill = if view.em_pec_brush {
                                accent
                            } else {
                                tokens.bg_elevated
                            };
                            let pec_col = if view.em_pec_brush {
                                tokens.icon_active
                            } else {
                                tokens.text_primary
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("PEC").color(pec_col).size(11.0),
                                    )
                                    .fill(pec_fill)
                                    .min_size(Vec2::new(38.0, 22.0)),
                                )
                                .on_hover_text("Perfect Conductor Brush (Ctrl+Right-drag)")
                                .clicked()
                            {
                                actions.push(UiAction::ToggleEmPecBrush);
                            }
                        });
                    }

                    ui.separator();

                    // Resolution tier (`L | M | H`) + Colormap picker.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let (g_rect, g_resp) =
                            ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                        paint_icon(
                            ui.painter(),
                            g_rect,
                            Icon::GridDensity,
                            tokens.icon_default,
                            false,
                        );
                        g_resp.on_hover_text("Resolution: Low / Med / High");

                        for (tier, tag) in [
                            (ResolutionTier::Low, "L"),
                            (ResolutionTier::Medium, "M"),
                            (ResolutionTier::High, "H"),
                        ] {
                            let sel = view.tier == tier;
                            let fill = if sel { accent } else { tokens.bg_elevated };
                            let col = if sel {
                                tokens.icon_active
                            } else {
                                tokens.text_primary
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(tag).color(col).size(11.0),
                                    )
                                    .fill(fill)
                                    .min_size(Vec2::new(22.0, 20.0)),
                                )
                                .on_hover_text("Resolution: Low / Med / High")
                                .clicked()
                            {
                                actions.push(UiAction::SetResolution(tier));
                            }
                        }
                    });

                    // Colormap cycle button + direct selector strip.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if icon_button(
                            ui,
                            Icon::Palette,
                            "Colormap (C)",
                            false,
                            false,
                            view.mode,
                            tokens,
                        )
                        .clicked()
                        {
                            actions.push(UiAction::CycleColormap);
                        }
                        let maps = colormaps_for_mode(view.mode);
                        let cur_idx = maps.iter().position(|&m| m == view.colormap).unwrap_or(0);
                        let next_map = maps[(cur_idx + 1) % maps.len()];
                        let chip = egui::Button::new(
                            egui::RichText::new(colormap_name(view.colormap))
                                .color(tokens.text_primary)
                                .size(11.0),
                        )
                        .fill(tokens.bg_elevated)
                        .corner_radius(CornerRadius::same(4))
                        .min_size(Vec2::new(inner_w - 30.0, 20.0));
                        if ui.add(chip).on_hover_text("Colormap (C)").clicked() {
                            actions.push(UiAction::SetColormap(next_map));
                        }
                    });

                    // Opacity slider (`0.20..1.00`).
                    let mut opacity = view.opacity;
                    if icon_slider_f32(
                        ui,
                        Icon::Opacity,
                        "Window Opacity",
                        &mut opacity,
                        0.20..=1.00,
                        format!("{}%", (view.opacity * 100.0).round() as u32),
                        tokens,
                    ) {
                        actions.push(UiAction::SetOpacity(opacity));
                    }

                    // Bottom utility icon row: Probe, Theme, Edge-Peek.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icon_button(
                            ui,
                            Icon::Crosshair,
                            "Hover Probe (I)",
                            view.probe_enabled,
                            false,
                            view.mode,
                            tokens,
                        )
                        .clicked()
                        {
                            actions.push(UiAction::ToggleProbe);
                        }

                        let theme_icon = match view.theme {
                            crate::theme::Theme::Dark => Icon::Moon,
                            crate::theme::Theme::Light => Icon::Sun,
                        };
                        if icon_button(
                            ui,
                            theme_icon,
                            "Theme: Dark / Light (T)",
                            false,
                            false,
                            view.mode,
                            tokens,
                        )
                        .clicked()
                        {
                            actions.push(UiAction::ToggleTheme);
                        }

                        if icon_button(
                            ui,
                            Icon::DockRight,
                            "Auto-Hide Edge Peek",
                            view.edge_peek,
                            false,
                            view.mode,
                            tokens,
                        )
                        .clicked()
                        {
                            actions.push(UiAction::ToggleEdgePeek);
                        }
                    });
                });
            });
    });

    actions
}

fn icon_slider_f32(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    readout: String,
    tokens: crate::theme::ThemeTokens,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
        paint_icon(ui.painter(), r, icon, tokens.icon_default, false);
        resp.on_hover_text(tooltip);

        ui.spacing_mut().slider_width = 88.0;
        let slider = egui::Slider::new(value, range).show_value(false);
        if ui.add(slider).on_hover_text(tooltip).changed() {
            changed = true;
        }
        ui.label(
            egui::RichText::new(readout)
                .monospace()
                .size(11.0)
                .color(tokens.text_secondary),
        );
    });
    changed
}

fn icon_slider_u16(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
    readout: String,
    tokens: crate::theme::ThemeTokens,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
        paint_icon(ui.painter(), r, icon, tokens.icon_default, false);
        resp.on_hover_text(tooltip);

        ui.spacing_mut().slider_width = 88.0;
        let slider = egui::Slider::new(value, range).show_value(false);
        if ui.add(slider).on_hover_text(tooltip).changed() {
            changed = true;
        }
        ui.label(
            egui::RichText::new(readout)
                .monospace()
                .size(11.0)
                .color(tokens.text_secondary),
        );
    });
    changed
}
