//! Procedural 16x16 vector glyphs rendered via `egui::Painter` (`docs/ICONS.md`).
//!
//! Zero icon fonts and zero extra dependencies. All primitive centerlines stay inside `[2.0, 14.0]`.

use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use few_core::command::Mode;

use crate::theme::ThemeTokens;

/// All 23 procedural vector glyphs from `docs/ICONS.md` section 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Droplet,
    Wave,
    Play,
    Pause,
    StepForward,
    Reset,
    Presets,
    Pin,
    ChevronRight,
    ChevronLeft,
    Close,
    Gauge,
    BrushRadius,
    Prism,
    Sine,
    Pulse,
    GridDensity,
    Palette,
    Crosshair,
    Opacity,
    Sun,
    Moon,
    DockRight,
}

impl Icon {
    /// Complete list of all 23 glyphs (used by rendering tests).
    #[cfg(test)]
    pub const ALL: [Icon; 23] = [
        Icon::Droplet,
        Icon::Wave,
        Icon::Play,
        Icon::Pause,
        Icon::StepForward,
        Icon::Reset,
        Icon::Presets,
        Icon::Pin,
        Icon::ChevronRight,
        Icon::ChevronLeft,
        Icon::Close,
        Icon::Gauge,
        Icon::BrushRadius,
        Icon::Prism,
        Icon::Sine,
        Icon::Pulse,
        Icon::GridDensity,
        Icon::Palette,
        Icon::Crosshair,
        Icon::Opacity,
        Icon::Sun,
        Icon::Moon,
        Icon::DockRight,
    ];
}

/// Draws `icon` inside `rect` using `color` (and filled variant when `active` where defined).
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32, active: bool) {
    let s = rect.width().min(rect.height()) / 16.0;
    let ox = rect.center().x - 8.0 * s;
    let oy = rect.center().y - 8.0 * s;
    let pt = |x: f32, y: f32| Pos2::new(ox + x * s, oy + y * s);
    let st = |w: f32| Stroke::new((w * s).max(1.0), color);
    let line = |x1, y1, x2, y2, w| painter.line_segment([pt(x1, y1), pt(x2, y2)], st(w));
    let poly_s = |pts: &[(f32, f32)], w| {
        painter.add(Shape::line(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            st(w),
        ));
    };
    let poly_f = |pts: &[(f32, f32)]| {
        painter.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            color,
            Stroke::NONE,
        ));
    };
    let rect_s = |x1, y1, x2, y2, r: f32, w| {
        painter.rect_stroke(
            Rect::from_min_max(pt(x1, y1), pt(x2, y2)),
            CornerRadius::same((r * s).round() as u8),
            st(w),
            egui::StrokeKind::Middle,
        );
    };
    let rect_f = |x1, y1, x2, y2, r: f32| {
        painter.rect_filled(
            Rect::from_min_max(pt(x1, y1), pt(x2, y2)),
            CornerRadius::same((r * s).round() as u8),
            color,
        );
    };

    match icon {
        Icon::Droplet => {
            let mut pts = vec![pt(8.0, 2.2), pt(12.2, 8.5)];
            pts.extend(arc_points(pt, 8.0, 9.8, 4.2, -18.0, 198.0, 12));
            pts.push(pt(3.8, 8.5));
            pts.push(pt(8.0, 2.2));
            if active {
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            } else {
                painter.add(Shape::line(pts, st(1.5)));
            }
        }
        Icon::Wave => poly_s(
            &[
                (2.0, 8.0),
                (3.8, 4.0),
                (6.2, 12.0),
                (8.6, 4.0),
                (11.0, 12.0),
                (13.0, 8.0),
                (14.0, 8.0),
            ],
            1.5,
        ),
        Icon::Play => poly_f(&[(4.5, 3.0), (13.0, 8.0), (4.5, 13.0)]),
        Icon::Pause => {
            rect_f(4.0, 3.0, 6.8, 13.0, 0.8);
            rect_f(9.2, 3.0, 12.0, 13.0, 0.8);
        }
        Icon::StepForward => {
            poly_f(&[(3.5, 3.5), (10.0, 8.0), (3.5, 12.5)]);
            rect_f(11.2, 3.5, 13.0, 12.5, 0.6);
        }
        Icon::Reset => {
            painter.add(Shape::line(
                arc_points(pt, 8.0, 8.0, 4.8, -145.0, 135.0, 12),
                st(1.5),
            ));
            poly_f(&[(3.2, 3.2), (3.2, 7.2), (7.2, 5.6)]);
        }
        Icon::Presets => {
            rect_s(2.8, 2.8, 6.8, 6.8, 1.0, 1.5);
            rect_s(9.2, 2.8, 13.2, 6.8, 1.0, 1.5);
            rect_s(2.8, 9.2, 6.8, 13.2, 1.0, 1.5);
            rect_s(9.2, 9.2, 13.2, 13.2, 1.0, 1.5);
        }
        Icon::Pin => {
            let head = [
                (5.5, 3.0),
                (10.5, 3.0),
                (9.5, 7.0),
                (12.0, 9.5),
                (4.0, 9.5),
                (6.5, 7.0),
                (5.5, 3.0),
            ];
            if active {
                poly_f(&[(5.5, 3.0), (10.5, 3.0), (9.5, 7.0), (6.5, 7.0)]);
                poly_f(&[(6.5, 7.0), (9.5, 7.0), (12.0, 9.5), (4.0, 9.5)]);
            } else {
                poly_s(&head, 1.5);
            }
            line(8.0, 9.5, 8.0, 13.8, 1.5);
        }
        Icon::ChevronRight => poly_s(&[(6.0, 3.2), (10.8, 8.0), (6.0, 12.8)], 1.8),
        Icon::ChevronLeft => poly_s(&[(10.0, 3.2), (5.2, 8.0), (10.0, 12.8)], 1.8),
        Icon::Close => {
            line(4.0, 4.0, 12.0, 12.0, 1.8);
            line(12.0, 4.0, 4.0, 12.0, 1.8);
        }
        Icon::Gauge => {
            painter.add(Shape::line(
                arc_points(pt, 8.0, 10.5, 5.2, 180.0, 360.0, 12),
                st(1.5),
            ));
            line(8.0, 10.5, 11.4, 6.5, 1.5);
            painter.circle_filled(pt(8.0, 10.5), 1.3 * s, color);
        }
        Icon::BrushRadius => {
            painter.circle_stroke(pt(8.0, 8.0), 5.0 * s, st(1.5));
            painter.circle_filled(pt(8.0, 8.0), 1.8 * s, color);
        }
        Icon::Prism => {
            poly_s(&[(8.0, 2.5), (13.5, 12.5), (2.5, 12.5), (8.0, 2.5)], 1.5);
            line(2.0, 8.5, 5.3, 7.5, 1.2);
            line(10.7, 7.5, 14.0, 10.2, 1.2);
        }
        Icon::Sine => poly_s(
            &[
                (2.0, 8.0),
                (4.0, 4.2),
                (6.0, 4.2),
                (8.0, 8.0),
                (10.0, 11.8),
                (12.0, 11.8),
                (14.0, 8.0),
            ],
            1.5,
        ),
        Icon::Pulse => poly_s(
            &[
                (2.0, 11.5),
                (4.8, 11.5),
                (6.5, 8.5),
                (8.0, 3.2),
                (9.5, 8.5),
                (11.2, 11.5),
                (14.0, 11.5),
            ],
            1.5,
        ),
        Icon::GridDensity => {
            rect_s(2.8, 2.8, 13.2, 13.2, 1.0, 1.1);
            line(6.3, 2.8, 6.3, 13.2, 1.1);
            line(9.7, 2.8, 9.7, 13.2, 1.1);
            line(2.8, 6.3, 13.2, 6.3, 1.1);
            line(2.8, 9.7, 13.2, 9.7, 1.1);
        }
        Icon::Palette => {
            painter.add(Shape::line(
                arc_points(pt, 8.0, 8.0, 5.2, 45.0, 345.0, 12),
                st(1.5),
            ));
            line(11.7, 11.7, 9.6, 10.2, 1.5);
            painter.circle_filled(pt(5.8, 6.2), 1.0 * s, color);
            painter.circle_filled(pt(8.8, 5.0), 1.0 * s, color);
            painter.circle_filled(pt(5.2, 9.4), 1.0 * s, color);
        }
        Icon::Crosshair => {
            painter.circle_stroke(pt(8.0, 8.0), 3.8 * s, st(1.5));
            line(8.0, 2.0, 8.0, 4.6, 1.5);
            line(8.0, 11.4, 8.0, 14.0, 1.5);
            line(2.0, 8.0, 4.6, 8.0, 1.5);
            line(11.4, 8.0, 14.0, 8.0, 1.5);
        }
        Icon::Opacity => {
            painter.circle_stroke(pt(8.0, 8.0), 5.0 * s, st(1.5));
            let mut semi = vec![pt(8.0, 3.0)];
            semi.extend(arc_points(pt, 8.0, 8.0, 5.0, -90.0, 90.0, 10));
            semi.push(pt(8.0, 13.0));
            painter.add(Shape::convex_polygon(semi, color, Stroke::NONE));
        }
        Icon::Sun => {
            painter.circle_stroke(pt(8.0, 8.0), 2.8 * s, st(1.5));
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                let (ca, sa) = (a.cos(), a.sin());
                line(
                    8.0 + 4.5 * ca,
                    8.0 + 4.5 * sa,
                    8.0 + 6.0 * ca,
                    8.0 + 6.0 * sa,
                    1.3,
                );
            }
        }
        Icon::Moon => {
            // Exact intersecting circles from `docs/ICONS.md`: outer (8.0,8.0) r=5.0,
            // inner (10.5,6.5) r=4.2 traversed in reverse so endpoints match with no crossing.
            let n = 10usize;
            let outer = arc_points(pt, 8.0, 8.0, 5.0, 26.1, 272.0, n);
            let inner_rev = arc_points(pt, 10.5, 6.5, 4.2, 236.4, 61.7, n);
            if active {
                for i in 0..n {
                    let quad = vec![
                        outer[i],
                        outer[i + 1],
                        inner_rev[n - 1 - i],
                        inner_rev[n - i],
                    ];
                    painter.add(Shape::convex_polygon(quad, color, Stroke::NONE));
                }
            } else {
                let mut closed = outer;
                closed.extend(inner_rev);
                if let Some(&first) = closed.first() {
                    closed.push(first);
                }
                painter.add(Shape::line(closed, st(1.5)));
            }
        }
        Icon::DockRight => {
            rect_s(2.5, 3.0, 13.5, 13.0, 1.2, 1.5);
            rect_f(10.2, 3.0, 13.5, 13.0, 0.8);
            line(4.8, 8.0, 8.6, 8.0, 1.3);
            poly_s(&[(7.0, 6.2), (8.8, 8.0), (7.0, 9.8)], 1.3);
        }
    }
}

/// Interactive icon-only button with tooltip and WCAG-verified state tokens (`docs/ICONS.md` section 2).
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    active: bool,
    danger_hover: bool,
    mode: Mode,
    tokens: ThemeTokens,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let accent = match mode {
        Mode::Fluid => tokens.accent,
        Mode::Em => tokens.accent_em,
    };
    let (bg, fg) = if active {
        (accent, tokens.icon_active)
    } else if response.hovered() {
        let fg = if danger_hover {
            tokens.danger
        } else {
            tokens.icon_default
        };
        (tokens.bg_hover, fg)
    } else {
        (Color32::TRANSPARENT, tokens.icon_default)
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.5, accent),
            egui::StrokeKind::Outside,
        );
    }
    let icon_rect = rect.shrink(3.0);
    paint_icon(ui.painter(), icon_rect, icon, fg, active);
    response.on_hover_text(tooltip)
}

fn arc_points(
    pt: impl Fn(f32, f32) -> Pos2,
    cx: f32,
    cy: f32,
    r: f32,
    start_deg: f32,
    end_deg: f32,
    steps: usize,
) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let rad = (start_deg + (end_deg - start_deg) * t).to_radians();
            pt(cx + r * rad.cos(), cy + r * rad.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_23_icons_paint_in_active_and_inactive_states() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(16.0));
            for icon in Icon::ALL {
                paint_icon(ui.painter(), rect, icon, Color32::WHITE, false);
                paint_icon(ui.painter(), rect, icon, Color32::WHITE, true);
            }
        });
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty());
    }
}
