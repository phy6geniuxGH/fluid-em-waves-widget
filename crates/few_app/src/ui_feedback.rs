//! Canvas visual feedback overlays rendered via `egui::Painter` (`docs/UX.md` sections 2 & 4).
//!
//! Draws cursor pills (`r=8`, `f=0.05` with 600 ms fade), touch long-press progress rings,
//! brush-radius preview circles, and EM point-source handles (default, hover, selected).
//! Strict rule 2 compliance: compact numeric values only, zero helper text.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use few_core::command::{EmSource, SourceWaveform};

use crate::theme::ThemeTokens;

/// Total lifetime of a cursor scroll pill in seconds (`600 ms`, `docs/UX.md` conflict #5).
pub const PILL_DURATION_SECS: f64 = 0.60;
/// Fade-out tail at the end of `PILL_DURATION_SECS` (`150 ms`).
pub const PILL_FADE_SECS: f64 = 0.15;
/// Outer radius of the touch long-press progress ring in logical pixels.
pub const LONG_PRESS_RING_RADIUS_PX: f32 = 18.0;
/// Radius of an EM point-source handle circle (`docs/UX.md` section 4).
pub const SOURCE_HANDLE_RADIUS_PX: f32 = 5.0;

/// Returns pill opacity in `[0.0, 1.0]` for a pill shown at `shown_at` and drawn at `now`.
pub fn pill_alpha(shown_at: f64, now: f64) -> f32 {
    if !shown_at.is_finite() || !now.is_finite() {
        return 0.0;
    }
    let elapsed = now - shown_at;
    if !(0.0..=PILL_DURATION_SECS).contains(&elapsed) {
        return 0.0;
    }
    let fade_start = PILL_DURATION_SECS - PILL_FADE_SECS;
    if elapsed <= fade_start {
        1.0
    } else {
        ((PILL_DURATION_SECS - elapsed) / PILL_FADE_SECS).clamp(0.0, 1.0) as f32
    }
}

/// Returns seconds remaining until the pill fully fades out (for `request_repaint_after`).
pub fn pill_deadline(shown_at: f64, now: f64) -> Option<f64> {
    if !shown_at.is_finite() || !now.is_finite() {
        return None;
    }
    let rem = shown_at + PILL_DURATION_SECS - now;
    (rem > 0.0 && rem.is_finite()).then_some(rem)
}

/// Returns normalized touch long-press progress in `[0.0, 1.0]`.
pub fn long_press_progress(start_time: f64, now: f64, hold_secs: f64) -> f32 {
    if !start_time.is_finite() || !now.is_finite() || !hold_secs.is_finite() || hold_secs <= 0.0 {
        return 0.0;
    }
    ((now - start_time) / hold_secs).clamp(0.0, 1.0) as f32
}

/// Converts a brush radius in grid cells to logical screen pixels inside `canvas`.
pub fn brush_radius_px(radius_cells: u16, grid_side: usize, canvas: Rect) -> f32 {
    if grid_side == 0 {
        return 2.0;
    }
    let side = canvas.width().min(canvas.height()).max(0.0);
    (f32::from(radius_cells) / grid_side as f32 * side).max(2.0)
}

/// Maps normalized lower-left physics coordinates `[0, 1] x [0, 1]` to screen pixels inside `canvas`.
pub fn source_screen_pos(norm_x: f32, norm_y: f32, canvas: Rect) -> Pos2 {
    Pos2::new(
        canvas.min.x + norm_x.clamp(0.0, 1.0) * canvas.width(),
        canvas.min.y + (1.0 - norm_y.clamp(0.0, 1.0)) * canvas.height(),
    )
}

/// Positions a cursor pill near `anchor` (`+12 px` right, `-24 px` up) and clamps it inside `canvas`.
pub fn clamp_pill_rect(anchor: Pos2, size: Vec2, canvas: Rect) -> Rect {
    let bounds = canvas.shrink(4.0);
    let max_x = (bounds.max.x - size.x).max(bounds.min.x);
    let max_y = (bounds.max.y - size.y).max(bounds.min.y);
    let x = (anchor.x + 12.0).clamp(bounds.min.x, max_x);
    let y = (anchor.y - 24.0).clamp(bounds.min.y, max_y);
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// Compact rule-2 value readout for brush radius (`r=8`).
pub fn format_radius_pill(radius_cells: u16) -> String {
    format!("r={radius_cells}")
}

/// Compact rule-2 value readout for EM source frequency (`f=0.05`).
pub fn format_freq_pill(freq: f32) -> String {
    format!("f={freq:.2}")
}

/// Draws a fading numeric pill clamped inside `canvas`. Returns the drawn `Rect` when visible.
pub fn paint_cursor_pill(
    painter: &Painter,
    canvas: Rect,
    anchor: Pos2,
    text: String,
    alpha: f32,
    tokens: ThemeTokens,
) -> Option<Rect> {
    if alpha <= 0.001 {
        return None;
    }
    let a = alpha.clamp(0.0, 1.0);
    let fg = tokens.text_primary.gamma_multiply(a);
    let galley = painter.layout_no_wrap(text, FontId::monospace(11.0), fg);
    let pad = Vec2::new(6.0, 3.0);
    let rect = clamp_pill_rect(anchor, galley.size() + pad * 2.0, canvas);
    painter.rect_filled(
        rect,
        CornerRadius::same(4),
        tokens.bg_elevated.gamma_multiply(0.92 * a),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, tokens.border.gamma_multiply(a)),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, fg);
    Some(rect)
}

/// Convenience wrapper for a brush-radius scroll pill (`r=8`).
#[allow(clippy::too_many_arguments)]
pub fn paint_radius_pill(
    painter: &Painter,
    canvas: Rect,
    anchor: Pos2,
    radius_cells: u16,
    shown_at: f64,
    now: f64,
    tokens: ThemeTokens,
) -> Option<Rect> {
    let alpha = pill_alpha(shown_at, now);
    paint_cursor_pill(
        painter,
        canvas,
        anchor,
        format_radius_pill(radius_cells),
        alpha,
        tokens,
    )
}

/// Convenience wrapper for an EM source-frequency scroll pill (`f=0.05`).
#[allow(clippy::too_many_arguments)]
pub fn paint_freq_pill(
    painter: &Painter,
    canvas: Rect,
    anchor: Pos2,
    freq: f32,
    shown_at: f64,
    now: f64,
    tokens: ThemeTokens,
) -> Option<Rect> {
    let alpha = pill_alpha(shown_at, now);
    paint_cursor_pill(
        painter,
        canvas,
        anchor,
        format_freq_pill(freq),
        alpha,
        tokens,
    )
}

/// Draws a circular progress arc around `center` for touch long-press feedback (`0.0..=1.0`).
/// Uses a dual contrasting halo (`bg_canvas` + `text_primary`) so the ring stays >= 3:1 over any colormap.
pub fn paint_long_press_ring(
    painter: &Painter,
    center: Pos2,
    progress: f32,
    accent: Color32,
    tokens: ThemeTokens,
) {
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.0 {
        return;
    }
    let r = LONG_PRESS_RING_RADIUS_PX;
    painter.circle_stroke(center, r, Stroke::new(3.0, tokens.bg_canvas));
    painter.circle_stroke(center, r, Stroke::new(1.5, tokens.text_primary));
    let steps = ((p * 24.0).ceil() as usize).max(2);
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + TAU * p * (i as f32 / steps as f32);
            Pos2::new(center.x + r * a.cos(), center.y + r * a.sin())
        })
        .collect();
    let width = if p >= 1.0 { 2.5 } else { 2.0 };
    painter.add(Shape::line(pts, Stroke::new(width, accent)));
}

/// Draws a brush-radius preview circle at `center` (solid for draw, dashed for erase).
/// Uses a dual contrasting halo (`bg_canvas` + `text_primary`) so the circle stays >= 3:1 over any colormap.
pub fn paint_brush_circle(
    painter: &Painter,
    center: Pos2,
    radius_px: f32,
    color: Color32,
    dashed: bool,
    tokens: ThemeTokens,
) {
    let r = radius_px.max(2.0);
    if !dashed {
        painter.circle_stroke(center, r, Stroke::new(2.75, tokens.bg_canvas));
        painter.circle_stroke(center, r + 1.25, Stroke::new(1.0, tokens.text_primary));
        painter.circle_stroke(center, r, Stroke::new(1.25, color));
        return;
    }
    paint_dashed_circle(painter, center, r, 12, Stroke::new(2.75, tokens.bg_canvas));
    paint_dashed_circle(
        painter,
        center,
        r + 1.25,
        12,
        Stroke::new(1.0, tokens.text_primary),
    );
    paint_dashed_circle(painter, center, r, 12, Stroke::new(1.25, color));
}

/// Draws EM point-source markers (`docs/UX.md` section 4) with hover and selected halos.
///
/// Continuous sine sources use a solid outer ring; Gaussian pulse sources use a dashed ring.
pub fn paint_em_sources(
    painter: &Painter,
    canvas: Rect,
    sources: &[EmSource],
    hovered_id: Option<u32>,
    selected_id: Option<u32>,
    tokens: ThemeTokens,
) {
    let r = SOURCE_HANDLE_RADIUS_PX;
    for s in sources {
        let c = source_screen_pos(s.norm_x, s.norm_y, canvas);
        let is_selected = selected_id == Some(s.id);
        let is_hovered = hovered_id == Some(s.id);

        if is_selected {
            painter.circle_stroke(c, r + 6.0, Stroke::new(2.0, tokens.accent_em));
        } else if is_hovered {
            painter.circle_stroke(
                c,
                r + 4.0,
                Stroke::new(1.5, tokens.accent_em.gamma_multiply(0.75)),
            );
        }

        // Core filled dot with contrasting 1 px outline.
        painter.circle_filled(c, r, tokens.accent_em);
        painter.circle_stroke(c, r, Stroke::new(1.0, tokens.icon_active));

        // Waveform indicator ring: solid for Sine, dashed for GaussianPulse.
        match s.waveform {
            SourceWaveform::Sine => {
                painter.circle_stroke(c, r + 2.0, Stroke::new(1.0, tokens.text_primary));
            }
            SourceWaveform::GaussianPulse => {
                paint_dashed_circle(
                    painter,
                    c,
                    r + 2.5,
                    6,
                    Stroke::new(1.2, tokens.text_primary),
                );
            }
        }
    }
}

fn paint_dashed_circle(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    dashes: usize,
    stroke: Stroke,
) {
    let n = dashes.max(4);
    let step = TAU / n as f32;
    let dash_arc = step * 0.55;
    for i in 0..n {
        let a0 = i as f32 * step;
        let a1 = a0 + dash_arc;
        let p0 = Pos2::new(center.x + radius * a0.cos(), center.y + radius * a0.sin());
        let p1 = Pos2::new(center.x + radius * a1.cos(), center.y + radius * a1.sin());
        painter.line_segment([p0, p1], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    #[test]
    fn pill_alpha_and_deadline_curve() {
        assert_eq!(pill_alpha(1.0, 1.0), 1.0);
        assert_eq!(pill_alpha(1.0, 1.45), 1.0);
        assert!((pill_alpha(1.0, 1.525) - 0.5).abs() < 1e-4);
        assert_eq!(pill_alpha(1.0, 1.60), 0.0);
        assert_eq!(pill_alpha(1.0, 2.0), 0.0);
        assert_eq!(pill_alpha(1.0, 0.9), 0.0);
        assert_eq!(pill_alpha(f64::NAN, 1.0), 0.0);

        assert!((pill_deadline(1.0, 1.2).unwrap() - 0.4).abs() < 1e-6);
        assert_eq!(pill_deadline(1.0, 1.6), None);
    }

    #[test]
    fn long_press_progress_clamps_and_handles_invalid() {
        assert_eq!(long_press_progress(1.0, 0.5, 0.35), 0.0);
        assert!((long_press_progress(1.0, 1.175, 0.35) - 0.5).abs() < 1e-4);
        assert_eq!(long_press_progress(1.0, 2.0, 0.35), 1.0);
        assert_eq!(long_press_progress(1.0, 1.2, 0.0), 0.0);
        assert_eq!(long_press_progress(f64::NAN, 1.2, 0.35), 0.0);
    }

    #[test]
    fn clamp_pill_rect_stays_inside_240px_canvas_at_all_corners() {
        let c = Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 240.0));
        let sz = Vec2::new(48.0, 18.0);
        for anchor in [
            Pos2::new(0.0, 0.0),
            Pos2::new(240.0, 0.0),
            Pos2::new(0.0, 240.0),
            Pos2::new(240.0, 240.0),
        ] {
            let r = clamp_pill_rect(anchor, sz, c);
            assert!(r.min.x >= 4.0 && r.max.x <= 236.0, "{r:?}");
            assert!(r.min.y >= 4.0 && r.max.y <= 236.0, "{r:?}");
        }
    }

    #[test]
    fn brush_radius_px_source_pos_and_value_only_formatters() {
        let c = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(256.0, 256.0));
        assert!((brush_radius_px(8, 256, c) - 8.0).abs() < 1e-4);
        assert_eq!(brush_radius_px(8, 0, c), 2.0);
        assert_eq!(source_screen_pos(0.0, 0.0, c), Pos2::new(10.0, 276.0));
        assert_eq!(source_screen_pos(1.0, 1.0, c), Pos2::new(266.0, 20.0));
        assert_eq!(format_radius_pill(8), "r=8");
        assert_eq!(format_freq_pill(0.05), "f=0.05");
    }

    #[test]
    fn headless_painter_draws_all_feedback_overlays() {
        let ctx = egui::Context::default();
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 360.0));
        let tokens = Theme::Dark.tokens();
        let sources = [
            EmSource {
                id: 1,
                norm_x: 0.3,
                norm_y: 0.5,
                waveform: SourceWaveform::Sine,
                freq: 0.05,
                phase_rad: 0.0,
                amplitude: 1.0,
                ramp_steps: 0,
            },
            EmSource {
                id: 2,
                norm_x: 0.7,
                norm_y: 0.5,
                waveform: SourceWaveform::GaussianPulse,
                freq: 0.08,
                phase_rad: 0.0,
                amplitude: 1.0,
                ramp_steps: 0,
            },
        ];
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let p = ui.painter();
            assert!(
                paint_radius_pill(p, canvas, Pos2::new(100.0, 100.0), 8, 1.0, 1.2, tokens)
                    .is_some()
            );
            assert!(
                paint_freq_pill(p, canvas, Pos2::new(200.0, 100.0), 0.05, 1.0, 1.2, tokens)
                    .is_some()
            );
            assert!(
                paint_freq_pill(p, canvas, Pos2::new(200.0, 100.0), 0.05, 1.0, 2.0, tokens)
                    .is_none()
            );
            paint_long_press_ring(p, Pos2::new(180.0, 180.0), 0.75, tokens.accent, tokens);
            paint_brush_circle(
                p,
                Pos2::new(120.0, 220.0),
                12.0,
                tokens.accent,
                false,
                tokens,
            );
            paint_brush_circle(
                p,
                Pos2::new(160.0, 220.0),
                12.0,
                tokens.danger,
                true,
                tokens,
            );
            paint_em_sources(p, canvas, &sources, Some(1), Some(2), tokens);
        });
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty());
    }

    #[test]
    fn overlays_and_pills_pass_wcag_against_all_colormap_endpoints() {
        use crate::theme::contrast_ratio;
        use few_core::colormap::Colormap;

        fn blend(fg: Color32, bg: Color32, alpha: f32) -> Color32 {
            let inv = 1.0 - alpha;
            Color32::from_rgb(
                (fg.r() as f32 * alpha + bg.r() as f32 * inv).round() as u8,
                (fg.g() as f32 * alpha + bg.g() as f32 * inv).round() as u8,
                (fg.b() as f32 * alpha + bg.b() as f32 * inv).round() as u8,
            )
        }

        let all_maps: Vec<Colormap> = Colormap::DIVERGING
            .iter()
            .chain(Colormap::SEQUENTIAL.iter())
            .copied()
            .collect();

        for theme in [Theme::Dark, Theme::Light] {
            let t = theme.tokens();
            for &map in &all_maps {
                let lut = map.lut();
                for &idx in &[0usize, 128, 255] {
                    let [r, g, b] = lut[idx];
                    let bg = Color32::from_rgb(r, g, b);

                    // Dual-halo brush circle & long-press ring: max contrast >= 3.0:1.
                    let halo_cr =
                        contrast_ratio(t.bg_canvas, bg).max(contrast_ratio(t.text_primary, bg));
                    assert!(
                        halo_cr >= 3.0,
                        "{theme:?} {map:?}[{idx}] brush/ring contrast {halo_cr:.2}:1 < 3.0"
                    );

                    // EM source handle (icon_active outline + text_primary outer ring): >= 3.0:1.
                    let handle_cr =
                        contrast_ratio(t.icon_active, bg).max(contrast_ratio(t.text_primary, bg));
                    assert!(
                        handle_cr >= 3.0,
                        "{theme:?} {map:?}[{idx}] source handle contrast {handle_cr:.2}:1 < 3.0"
                    );

                    // Cursor pill text over 92%-alpha bg_elevated composited on colormap pixel: >= 4.5:1.
                    let pill_bg = blend(t.bg_elevated, bg, 0.92);
                    let pill_cr = contrast_ratio(t.text_primary, pill_bg);
                    assert!(
                        pill_cr >= 4.5,
                        "{theme:?} {map:?}[{idx}] pill text contrast {pill_cr:.2}:1 < 4.5"
                    );
                }
            }
        }
    }
}
