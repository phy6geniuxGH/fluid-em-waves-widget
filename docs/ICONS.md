# Vector Icons Specification: fluid_em_waves_widget

Procedural icon definitions for `crates/few_app` (task `c0003-controls`). Every icon renders directly via `egui::Painter` primitives (line segments, polylines, circles, arcs, rectangles, convex polygons) with zero icon fonts or extra dependencies.

## 1. Coordinate System and Rendering Rules

- **Canvas:** 16 x 16 logical pixels (`[0.0, 16.0] x [0.0, 16.0]`, origin at top-left `(0, 0)` matching `egui::Painter`). Scale uniformly by `rect.width() / 16.0` around `rect.min`.
- **Safe area:** 12 x 12 centerline box (`[2.0, 14.0]`). All primitive centerlines stay inside `[2.0, 14.0]`, leaving at least `1.1 px` outer allowance for `1.5` to `1.8 px` strokes so strokes never clip at `16 x 16` bounds.
- **Default stroke:** `1.5 px` (scaled with icon size), round join/cap where supported. Accent/solid indicators use `fill` or `2.0 px` stroke.
- **Arc approximation:** Approximate circular arcs with `N = 8` to `12` polyline segments using `(cx + r * cos(a), cy + r * sin(a))`, angles in degrees clockwise from `+X` (0 deg = right, 90 deg = down).

## 2. State and Theme Token Mapping

Every icon uses tokens from `docs/UX.md` section 5 (all pairs verified >= 3.0:1 Web Content Accessibility Guidelines (WCAG) 2.1 Non-text Contrast):

| Control State | Background Fill | Icon Stroke / Fill Token |
|---|---|---|
| Default (inactive) | `bg_surface` or `bg_elevated` | `icon_default` |
| Hover (inactive) | `bg_hover` | `icon_default` |
| Active / Toggled (Fluid or shared) | `accent` | `icon_active` |
| Active / Toggled (Electromagnetic (EM) mode) | `accent_em` | `icon_active` |
| Close (`X`) hover | `bg_hover` | `danger` |
| Focus ring | 1.5 px outer stroke | `accent` (Fluid) or `accent_em` (EM) |

## 3. Icon Primitives (23 Glyphs for 18 Controls)

Format: `line(x1,y1 -> x2,y2)`, `poly[(x,y)...]` (closed if `fill`, open if `stroke`), `rect(x1,y1, x2,y2, r)`, `circle(cx,cy, r)`, `arc(cx,cy, r, start_deg..end_deg)`.

| # | Control / State | Glyph ID | Primitives (16 x 16 grid, stroke 1.5 px unless noted) |
|---|---|---|---|
| 1 | Mode: Fluid | `Droplet` | `poly_stroke[(8,2.2), (12.2,8.5)]`, `arc(8,9.8, 4.2, -18..198)`, `poly_stroke[(3.8,8.5), (8,2.2)]` (filled on active) |
| 2 | Mode: EM Waves | `Wave` | `poly_stroke[(2.0,8), (3.8,4), (6.2,12), (8.6,4), (11,12), (13.0,8), (14.0,8)]` |
| 3 | Play | `Play` | `poly_fill[(4.5,3), (13,8), (4.5,13)]` |
| 4 | Pause | `Pause` | `rect_fill(4,3, 6.8,13, 0.8)`, `rect_fill(9.2,3, 12,13, 0.8)` |
| 5 | Single Step | `StepForward` | `poly_fill[(3.5,3.5), (10,8), (3.5,12.5)]`, `rect_fill(11.2,3.5, 13,12.5, 0.6)` |
| 6 | Reset | `Reset` | `arc(8,8, 4.8, -145..135)`, `poly_fill[(3.2,3.2), (3.2,7.2), (7.2,5.6)]` |
| 7 | Presets | `Presets` | `rect_stroke(2.8,2.8, 6.8,6.8, 1.0)`, `rect_stroke(9.2,2.8, 13.2,6.8, 1.0)`, `rect_stroke(2.8,9.2, 6.8,13.2, 1.0)`, `rect_stroke(9.2,9.2, 13.2,13.2, 1.0)` |
| 8 | Pin on Top | `Pin` | `poly_stroke[(5.5,3), (10.5,3), (9.5,7), (12,9.5), (4,9.5), (6.5,7), (5.5,3)]` (closed; fill when pinned), `line(8,9.5 -> 8,13.8)` |
| 9 | Expand | `ChevronRight` | `poly_stroke[(6,3.2), (10.8,8), (6,12.8)]` (stroke 1.8 px) |
| 10 | Collapse | `ChevronLeft` | `poly_stroke[(10,3.2), (5.2,8), (10,12.8)]` (stroke 1.8 px) |
| 11 | Hide / Close | `Close` | `line(4,4 -> 12,12)`, `line(12,4 -> 4,12)` (stroke 1.8 px) |
| 12 | Speed | `Gauge` | `arc(8,10.5, 5.2, 180..360)`, `line(8,10.5 -> 11.4,6.5)`, `circle_fill(8,10.5, 1.3)` |
| 13 | Brush Radius | `BrushRadius` | `circle_stroke(8,8, 5.0)`, `circle_fill(8,8, 1.8)` |
| 14 | Permittivity | `Prism` | `poly_stroke[(8,2.5), (13.5,12.5), (2.5,12.5), (8,2.5)]` (closed), `line(2.0,8.5 -> 5.3,7.5)`, `line(10.7,7.5 -> 14.0,10.2)` (1.2 px rays) |
| 15 | Source: Sine | `Sine` | `poly_stroke[(2,8), (4,4.2), (6,4.2), (8,8), (10,11.8), (12,11.8), (14,8)]` |
| 16 | Source: Pulse | `Pulse` | `poly_stroke[(2,11.5), (4.8,11.5), (6.5,8.5), (8,3.2), (9.5,8.5), (11.2,11.5), (14,11.5)]` |
| 17 | Resolution | `GridDensity` | `rect_stroke(2.8,2.8, 13.2,13.2, 1.0)`, `line(6.3,2.8 -> 6.3,13.2)`, `line(9.7,2.8 -> 9.7,13.2)`, `line(2.8,6.3 -> 13.2,6.3)`, `line(2.8,9.7 -> 13.2,9.7)` (stroke 1.1 px) |
| 18 | Colormap | `Palette` | `arc(8,8, 5.2, 45..345)`, `line(11.7,11.7 -> 9.6,10.2)`, `circle_fill(5.8,6.2, 1.0)`, `circle_fill(8.8,5.0, 1.0)`, `circle_fill(5.2,9.4, 1.0)` |
| 19 | Hover Probe | `Crosshair` | `circle_stroke(8,8, 3.8)`, `line(8,2 -> 8,4.6)`, `line(8,11.4 -> 8,14)`, `line(2,8 -> 4.6,8)`, `line(11.4,8 -> 14,8)` |
| 20 | Opacity | `Opacity` | `circle_stroke(8,8, 5.0)`, `poly_fill` right semicircle `(8,3)` through `arc(8,8, 5.0, -90..90)` to `(8,13)` |
| 21 | Theme: Light | `Sun` | `circle_stroke(8,8, 2.8)`, 8 radial `line` rays at 45 deg intervals from `r = 4.5` to `r = 6.0` (1.3 px) |
| 22 | Theme: Dark | `Moon` | Outer `arc(8.0,8.0, 5.0, 26.1..272.0)` from `(12.49,10.20)` to `(8.17,3.00)`, then inner `arc(10.5,6.5, 4.2, 236.4..61.7)` traversed in reverse from `(8.17,3.00)` back to `(12.49,10.20)` (closed stroke; when active, triangulate into `N` quads between paired outer/inner samples so concave fill works in `egui::Painter`) |
| 23 | Edge-Peek | `DockRight` | `rect_stroke(2.5,3, 13.5,13, 1.2)`, `rect_fill(10.2,3, 13.5,13, 0.8)`, `line(4.8,8 -> 8.6,8)`, `poly_stroke[(7.0,6.2), (8.8,8), (7.0,9.8)]` (1.3 px) |

*(Note: 23 glyphs total, covering all 18 controls in `docs/UX.md` section 3 including dual-state icons for Mode, Play/Pause, Expand/Collapse, Source Waveform, and Theme.)*
