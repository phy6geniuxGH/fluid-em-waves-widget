# User Experience (UX) Design: fluid_em_waves_widget

Design specification for the desktop widget in `crates/few_app`, supporting two-dimensional (2D) fluid flow and electromagnetic (EM) waves. Every screen follows hard rule 2: no taglines, helper text, or secondary labels. Controls use icons plus tooltips only.

## 1. Window States and Layouts

The widget runs frameless, transparent-capable, and always-on-top by default, with a system tray icon for quick recovery. Users can drag the top bar (or hold `Alt` and drag anywhere) to move the window, resize from any of the 8 edges/corners (6 px hit zone), and snap to screen edges within 16 px.

### State Summary

| State | Default Size | Chrome | Simulation | Trigger |
|---|---|---|---|---|
| Compact | 360 x 360 px (min 240 x 240) | Auto-hiding 28 px top strip on hover | Active (60 Frames Per Second (FPS) focused, 30 FPS unfocused) | Default launch, or `E` / expand toggle |
| Expanded | 640 x 440 px (min 480 x 360) | Fixed 28 px top strip + 180 px right inspector rail | Active (60 FPS focused, 30 FPS unfocused) | Click expand icon or press `E` |
| Edge-peek | 10 px x 120 px tab on snapped screen edge | Accent-tinted vertical/horizontal handle only | Paused (idle target < 2% Central Processing Unit (CPU)) | Auto-hide after 1.5 s pointer leave when snapped and edge-peek is enabled |
| Hidden | 0 x 0 (tray icon only) | None | Paused (idle target < 2% CPU) | Close button (`X`), tray click, or `Esc` when idle (if tray available) |

### Compact State (360 x 360 px)

The simulation canvas fills 100% of the window. Hovering near the top 36 px (or tapping the top strip on touch) fades in a translucent floating icon bar (150 ms ease). Moving the pointer away hides it so the field stays unobstructed.

```text
+--------------------------------------------+
| [~|W] [>|] [>|] [R] [P]      [*] [<>] [X] |  <- 28 px floating strip (auto-hide)
|                                            |
|                                            |
|            Simulation Canvas               |
|            (100% viewport)                 |
|                                            |
|                                            |
| [(128,94) |v|=1.42 d=0.81]                 |  <- Hover probe chip (bottom-left)
+--------------------------------------------+
```

### Expanded State (640 x 440 px)

A fixed 180 px right inspector rail holds mode-specific sliders, presets, colormaps, resolution, and window controls without covering the simulation canvas.

```text
+-------------------------------------+-------------------+
| [~|W] [>|] [>|] [R]   [*] [><] [X]  | [P]               |  <- Grid-squares icon (no text heading)
+-------------------------------------+ [Von Karman     ] |
|                                     | [Jet            ] |
|                                     | [Two Vortices   ] |
|          Simulation Canvas          | [Lid Cavity     ] |
|          (fills left area)          +-------------------+
|                                     | [Spd] ====o---    |
|                                     | [Rad] ==o-----    |
|                                     | [Eps] ===o---- *  |  (* EM mode only)
|                                     | [Sin|Pls]      *  |  (* EM mode only)
|                                     +-------------------+
|                                     | [L|M|H]  [Map v]  |
| [(128,94) Ez=+0.74 eps=2.25]        | [Opa] ======o-    |
+-------------------------------------+ [Thm] [Edge]      |
```

### Edge-Peek State (Snapped to Left or Right Screen Edge)

When the window snaps to a screen edge and edge-peek is enabled, leaving the window for 1.5 s slides it off-screen, leaving a 10 px handle. Hovering or clicking the handle restores the previous state (Compact or Expanded) in 120 ms.

```text
Screen Edge
    |
    +--+
    |::|  <- 10 x 120 px handle (accent stripe indicates active mode)
    |::|     Hover or click to restore
    +--+
    |
```

### Hidden State (System Tray)

On Windows (FEW-19), closing the window or pressing `Esc` when idle hides it to the operating system (OS) system tray rather than exiting, keeping cold-resume instant (one left-click on the tray icon toggles visibility).

Platform fallback (FEW-19): for the minimum viable product (MVP), the system tray is enabled on Windows only; macOS and Linux report no tray host at startup, so the close button (`X`) quits the app directly instead of hiding, and `Esc` never hides the window.

Tray context menu (single-word verbs only, rule 2):
- `Show` / `Hide` (left-click tray icon toggles visibility)
- `Mode` (toggles between Fluid and EM Waves)
- `Pause` / `Play`
- `Reset`
- `Pin` (checkbox)
- `Quit`

## 2. Input Map

All pointer coordinates map from window pixel space (top-left origin) to normalized simulation grid coordinates `[0, 1] x [0, 1]` with Y flipped (`grid_y = 1.0 - screen_y`) to match `few_core`'s lower-left physics origin before creating core commands. No solver math runs in the user interface (UI) layer.

### Fluid Mode (Mode A)

| Input | Action |
|---|---|
| Left-drag | Inject velocity along stroke delta and deposit dye at cursor |
| Right-drag | Paint solid impermeable obstacle cells |
| `Shift` + Left-drag or Right-drag | Erase obstacle cells and damp local dye/velocity |
| Scroll wheel | Adjust brush radius (step +/- 2 cells, clamped to 2..32 cells) |
| Touch tap | Short dye + outward impulse burst at tap point |
| Touch drag | Same as Left-drag (velocity + dye) |
| Touch long-press (350 ms) then drag | Same as Right-drag (paint solid obstacle; circular ring cue at 350 ms) |

### Electromagnetic (EM) Waves Mode (Mode B)

| Input | Action |
|---|---|
| Left-click on empty cell | Place point source (uses active waveform: continuous sine or Gaussian pulse) |
| Left-drag on existing source (hit radius 14 px) | Move point source to new grid cell |
| Left-click on existing source (no drag) | Toggle that source between continuous sine and Gaussian pulse |
| Scroll wheel over a source (within 14 px) | Adjust that source's frequency (step +/- 5%, clamped to stable grid range) |
| Scroll wheel away from sources | Adjust brush radius for dielectric/conductor painting (2..32 cells) |
| Right-drag | Paint dielectric medium using current relative permittivity (`eps_r`, 1.0..12.0) |
| `Ctrl` + Right-drag | Paint perfect electric conductor (PEC) cells |
| `Shift` + Left-drag or Right-drag | Erase dielectric, PEC, or delete point source if cursor sweeps over it |
| Touch tap | Same as Left-click (place source or toggle waveform on existing source) |
| Touch drag | Same as Left-drag (move existing source within 14 px, or place and position a new source on release) |
| Touch long-press (350 ms) then drag | Same as Right-drag (paint dielectric with current `eps_r`; paints PEC instead when the EM PEC brush toggle is active; circular ring cue at 350 ms) |

### Shared Keyboard Shortcuts and Window Controls

| Input | Action |
|---|---|
| `M` | Switch between Fluid and EM Waves mode |
| `Space` | Pause / Play simulation |
| `.` or `Right Arrow` | Single step (when paused; if playing, pauses and advances 1 step) |
| `R` | Reset current simulation (reloads active preset or clears custom canvas) |
| `1` .. `5` | Load preset 1..4 (Fluid) or 1..5 (EM Waves) |
| `[` / `]` | Decrease / increase simulation speed multiplier (0.25x, 0.5x, 1x, 2x, 4x) |
| `E` | Toggle Compact / Expanded window state (`Tab` stays reserved for egui keyboard focus traversal) |
| `P` | Toggle Pin on Top |
| `I` | Toggle hover probe readout |
| `W` | Toggle EM source waveform (Sine / Gaussian pulse, EM mode only) |
| `C` | Cycle colormap for current mode |
| `T` | Toggle Dark / Light theme |
| `Alt` + Left-drag anywhere | Move frameless window |
| `Esc` | Cancel active drag or close open popover; if idle and system tray is available, hide to tray |

### Input Conflict Resolution

Conflicts are resolved by deterministic priority order (highest priority first):

1. **Window chrome and resize border:** Pointer within 6 px of window edge starts OS resize; pointer on top bar non-button area starts window drag (`Alt` + Left-drag works anywhere).
2. **Active UI popover or inspector rail:** Pointer over the inspector rail or an open popover (Preset picker, Colormap menu) is consumed by the UI and never reaches the canvas.
3. **Erase modifier (`Shift` + drag):** Overrides all draw, obstacle, dielectric, and source-move actions in both modes.
4. **PEC modifier (`Ctrl` + Right-drag in EM mode):** Overrides dielectric painting (`Right-drag`).
5. **EM source hit-test (14 px radius, nearest source wins):**
   - Scroll wheel over a source adjusts that source's frequency; scroll wheel elsewhere adjusts brush radius. A brief numeric pill (`f=0.08` or `r=8`) appears near the cursor for 600 ms.
   - Left-drag starting on a source moves the source instead of placing a new one. Left-click without moving > 4 px toggles its waveform (sine vs pulse).
6. **Touch long-press vs drag:** If touch moves > 8 px before 350 ms, it commits to Left-drag (velocity + dye in Fluid; move or place source in EM). If held stationary for 350 ms, an accent ring pulses and subsequent motion commits to Right-drag (obstacle in Fluid; dielectric in EM, or PEC when the EM PEC brush toggle is active). Tests verify crossing the 8 px threshold before and after the 350 ms hold deadline.
7. **Hover probe vs active drag:** Probe readout hides while any mouse button or touch is pressed so it never blocks brush visibility.
8. **`Esc` priority:** When a drag is active or a popover is open, `Esc` cancels the drag or closes the popover and stops there. `Esc` hides to the tray only when idle AND a system tray host is available; restoring is one left-click on the tray icon.

## 3. Toolbar and Control Inventory

Strict rule: icons and tooltips only. No taglines, helper text, or descriptive paragraphs anywhere in the UI. Numeric sliders show only their icon and compact value readout (for example `2.0x` or `e=2.5`) with full name in tooltip.

| Control | Icon | Tooltip | Compact | Expanded | Shortcut |
|---|---|---|---|---|---|
| Mode toggle | Droplet / Wave | `Mode: Fluid / EM Waves (M)` | Top bar | Top bar | `M` |
| Play / Pause | Play / Pause | `Play / Pause (Space)` | Top bar | Top bar | `Space` |
| Single step | Step-forward | `Single Step (.)` | Top bar | Top bar | `.` |
| Reset | Rotate counterclockwise | `Reset Field (R)` | Top bar | Top bar | `R` |
| Preset picker | Grid-squares | `Presets (1-5)` | Top bar (popover) | Inspector list | `1`-`5` |
| Pin on top | Pushpin | `Pin on Top (P)` | Top bar | Top bar | `P` |
| Expand / Collapse | Chevron-right / left | `Expand / Collapse (E)` | Top bar | Top bar | `E` |
| Hide to tray | Close (`X`) | `Hide to Tray (Esc)` | Top bar | Top bar | `Esc` |
| Speed slider | Gauge | `Simulation Speed ([ / ])` | Inspector only | Inspector | `[` / `]` |
| Brush radius | Circle-dot | `Brush Radius (Scroll)` | Visual ring on scroll | Inspector | Scroll |
| Permittivity (`eps_r`) | Prism | `Dielectric Permittivity` | Inspector only (EM) | Inspector (EM) | - |
| Source waveform | Sine / Pulse | `Source: Sine / Pulse (W)` | Inspector only (EM) | Inspector (EM) | `W` |
| Resolution tier | Grid-density | `Resolution: Low / Med / High` | Inspector only | Inspector (`L\|M\|H`) | - |
| Colormap picker | Palette | `Colormap (C)` | Inspector only | Inspector | `C` |
| Probe toggle | Crosshair | `Hover Probe (I)` | Inspector only | Inspector | `I` |
| Window opacity | Half-circle | `Window Opacity` | Inspector only | Inspector | - |
| Theme toggle | Sun / Moon | `Theme: Dark / Light (T)` | Inspector only | Inspector | `T` |
| Edge-peek toggle | Dock-right | `Auto-Hide Edge Peek` | Inspector only | Inspector | - |

Resolution tiers map cleanly to the performance targets:
- **Fluid:** Low = 128 x 128, Med = 256 x 256 (default, 60 FPS target), High = 384 x 384.
- **EM Waves:** Low = 256 x 256, Med = 512 x 512 (default, 60 FPS target), High = 768 x 768.

## 4. Colormaps and Material Overlays

All built-in colormaps are perceptually uniform and safe for color vision deficiency (CVD), including deuteranopia and protanopia. Each colormap is stored as a 256-entry Red-Green-Blue-Alpha (RGBA) lookup table (LUT) in `few_core`.

### Diverging Colormaps (EM Mode: Electric Field `Ez`)

| Name | Zero Center | Negative -> Positive Stops | Default For | CVD Safety |
|---|---|---|---|---|
| **Berlin** (Crameri) | Dark (`#11151C`) | Cyan `#6CD4FF` -> Dark -> Coral `#FF8A5B` | Dark theme | Safe (deuteranopia, protanopia, tritanopia) |
| **Vik** (Crameri) | Light (`#ECECE8`) | Deep Blue `#001260` -> Off-White -> Rust `#601200` | Light theme | Safe (deuteranopia, protanopia, tritanopia) |
| **PuOr** (ColorBrewer) | Neutral (`#F7F7F7`) | Purple `#542788` -> Neutral -> Orange `#B35806` | User option | Safe (deuteranopia, protanopia) |

*Why Berlin for Dark theme:* In a dark desktop widget, mapping `Ez = 0` to dark slate lets travelling wave crests glow cleanly without flooding the desktop with a bright white square.

### Sequential Colormaps (Fluid Mode: Dye and Speed Magnitude)

| Name | Low -> High Stops | Default For | CVD Safety |
|---|---|---|---|
| **Viridis** | `#440154` -> `#21918C` -> `#FDE725` | Default (all themes) | Safe (all major CVD types) |
| **Cividis** | `#00224E` -> `#7D7C78` -> `#FEE838` | High-CVD accessibility option | Optimized for red-green CVD |
| **Inferno** | `#000004` -> `#BB3754` -> `#FCFFA4` | High-contrast dark aesthetic | Safe (monotonically increasing luminance) |
| **Mako** | `#0B0405` -> `#357BA2` -> `#DEF5E5` | Cool fluid aesthetic | Safe (monotonically increasing luminance) |

### Material and Source Overlays

Material overlays render deterministically on top of the field LUT so geometry stays readable regardless of colormap:
- **Fluid solid obstacle:** Solid fill `#334155` with 1 px `#CBD5E1` contour on boundary cells.
- **EM dielectric (`eps_r > 1.0`):** Subtle white-cyan tint blended at `alpha = clamp((eps_r - 1.0) / 24.0, 0.08, 0.35)` plus a 1 px `#94A3B8` perimeter edge.
- **EM PEC:** Solid `#475569` with diagonal 4 px hatch in `#CBD5E1` and 1 px `#F8FAFC` border.
- **EM point source marker:** 5 px crisp circle in `accent_em` (`#F59E0B` dark / `#B45309` light) with 1 px contrasting outline; dashed ring for Gaussian pulse, solid ring for continuous sine.

## 5. Theme Tokens and WCAG 2.1 Contrast Verification

All contrast ratios are computed using the Web Content Accessibility Guidelines (WCAG) 2.1 relative luminance formula. Targets: >= 4.5:1 for normal text (AA), >= 7.0:1 for enhanced text (AAA), and >= 3.0:1 for non-text UI components and borders (SC 1.4.11).

### Dark Theme (Default)

| Token | Hex | Role |
|---|---|---|
| `bg_canvas` | `#0B0E14` | Canvas backdrop behind field |
| `bg_surface` | `#141922` | Top bar, inspector panel, tray/popover surface |
| `bg_elevated` | `#1E2532` | Controls, preset buttons, probe chip |
| `bg_hover` | `#283142` | Hovered button / preset row |
| `border` | `#6E7F99` | Interactive control borders, focus rings, dividers |
| `text_primary` | `#F1F5F9` | Numeric readouts, active tooltips, preset names |
| `text_secondary` | `#A7B4C7` | Muted numeric units, inactive preset names |
| `icon_default` | `#CBD5E1` | Default toolbar and inspector icons |
| `icon_active` | `#0B0E14` | Icon drawn on filled accent pill |
| `accent` | `#38BDF8` | Active state in Fluid mode, focus highlight |
| `accent_em` | `#F59E0B` | Active state in EM Waves mode, source markers |
| `danger` | `#F87171` | Close hover state, Courant/config error icon |

| Foreground / Background Pair | Contrast Ratio | WCAG 2.1 Status |
|---|---|---|
| `text_primary` (`#F1F5F9`) on `bg_surface` (`#141922`) | **16.08 : 1** | Pass AAA |
| `text_primary` (`#F1F5F9`) on `bg_elevated` (`#1E2532`) | **14.03 : 1** | Pass AAA |
| `text_primary` (`#F1F5F9`) on `bg_canvas` (`#0B0E14`) | **17.63 : 1** | Pass AAA |
| `text_secondary` (`#A7B4C7`) on `bg_surface` (`#141922`) | **8.39 : 1** | Pass AAA |
| `text_secondary` (`#A7B4C7`) on `bg_elevated` (`#1E2532`) | **7.32 : 1** | Pass AAA |
| `text_secondary` (`#A7B4C7`) on `bg_hover` (`#283142`) | **6.22 : 1** | Pass AA |
| `icon_default` (`#CBD5E1`) on `bg_surface` (`#141922`) | **11.87 : 1** | Pass AAA / 1.4.11 |
| `icon_default` (`#CBD5E1`) on `bg_elevated` (`#1E2532`) | **10.36 : 1** | Pass AAA / 1.4.11 |
| `icon_default` (`#CBD5E1`) on `bg_hover` (`#283142`) | **8.79 : 1** | Pass AAA / 1.4.11 |
| `icon_active` (`#0B0E14`) on `accent` (`#38BDF8`) | **9.02 : 1** | Pass AAA / 1.4.11 |
| `icon_active` (`#0B0E14`) on `accent_em` (`#F59E0B`) | **8.99 : 1** | Pass AAA / 1.4.11 |
| `accent` (`#38BDF8`) on `bg_surface` (`#141922`) | **8.22 : 1** | Pass AAA |
| `accent_em` (`#F59E0B`) on `bg_surface` (`#141922`) | **8.20 : 1** | Pass AAA |
| `danger` (`#F87171`) on `bg_surface` (`#141922`) | **6.37 : 1** | Pass AA |
| `border` (`#6E7F99`) on `bg_surface` (`#141922`) | **4.33 : 1** | Pass 1.4.11 (>= 3:1) |
| `border` (`#6E7F99`) on `bg_elevated` (`#1E2532`) | **3.78 : 1** | Pass 1.4.11 (>= 3:1) |
| `border` (`#6E7F99`) on `bg_hover` (`#283142`) | **3.21 : 1** | Pass 1.4.11 (>= 3:1) |
| `border` (`#6E7F99`) on `bg_canvas` (`#0B0E14`) | **4.75 : 1** | Pass 1.4.11 (>= 3:1) |

### Light Theme

| Token | Hex | Role |
|---|---|---|
| `bg_canvas` | `#F8FAFC` | Canvas backdrop behind field |
| `bg_surface` | `#FFFFFF` | Top bar, inspector panel, tray/popover surface |
| `bg_elevated` | `#F1F5F9` | Controls, preset buttons, probe chip |
| `bg_hover` | `#E2E8F0` | Hovered button / preset row |
| `border` | `#6E7F99` | Interactive control borders, focus rings, dividers |
| `text_primary` | `#0F172A` | Numeric readouts, active tooltips, preset names |
| `text_secondary` | `#475569` | Muted numeric units, inactive preset names |
| `icon_default` | `#1E293B` | Default toolbar and inspector icons |
| `icon_active` | `#FFFFFF` | Icon drawn on filled accent pill |
| `accent` | `#0369A1` | Active state in Fluid mode, focus highlight |
| `accent_em` | `#B45309` | Active state in EM Waves mode, source markers |
| `danger` | `#B91C1C` | Close hover state, Courant/config error icon |

| Foreground / Background Pair | Contrast Ratio | WCAG 2.1 Status |
|---|---|---|
| `text_primary` (`#0F172A`) on `bg_surface` (`#FFFFFF`) | **17.85 : 1** | Pass AAA |
| `text_primary` (`#0F172A`) on `bg_elevated` (`#F1F5F9`) | **16.30 : 1** | Pass AAA |
| `text_primary` (`#0F172A`) on `bg_canvas` (`#F8FAFC`) | **17.06 : 1** | Pass AAA |
| `text_secondary` (`#475569`) on `bg_surface` (`#FFFFFF`) | **7.58 : 1** | Pass AAA |
| `text_secondary` (`#475569`) on `bg_elevated` (`#F1F5F9`) | **6.92 : 1** | Pass AA |
| `text_secondary` (`#475569`) on `bg_hover` (`#E2E8F0`) | **6.15 : 1** | Pass AA |
| `icon_default` (`#1E293B`) on `bg_surface` (`#FFFFFF`) | **14.63 : 1** | Pass AAA / 1.4.11 |
| `icon_default` (`#1E293B`) on `bg_elevated` (`#F1F5F9`) | **13.35 : 1** | Pass AAA / 1.4.11 |
| `icon_default` (`#1E293B`) on `bg_hover` (`#E2E8F0`) | **11.87 : 1** | Pass AAA / 1.4.11 |
| `icon_active` (`#FFFFFF`) on `accent` (`#0369A1`) | **5.93 : 1** | Pass AA / 1.4.11 |
| `icon_active` (`#FFFFFF`) on `accent_em` (`#B45309`) | **5.02 : 1** | Pass AA / 1.4.11 |
| `accent` (`#0369A1`) on `bg_surface` (`#FFFFFF`) | **5.93 : 1** | Pass AA |
| `accent_em` (`#B45309`) on `bg_surface` (`#FFFFFF`) | **5.02 : 1** | Pass AA |
| `danger` (`#B91C1C`) on `bg_surface` (`#FFFFFF`) | **6.47 : 1** | Pass AA |
| `border` (`#64748B`) on `bg_surface` (`#FFFFFF`) | **4.76 : 1** | Pass 1.4.11 (>= 3:1) |
| `border` (`#64748B`) on `bg_elevated` (`#F1F5F9`) | **4.34 : 1** | Pass 1.4.11 (>= 3:1) |
| `border` (`#64748B`) on `bg_hover` (`#E2E8F0`) | **3.86 : 1** | Pass 1.4.11 (>= 3:1) |
| `border` (`#64748B`) on `bg_canvas` (`#F8FAFC`) | **4.55 : 1** | Pass 1.4.11 (>= 3:1) |

## 6. Probe Readout Design

A single monospace pill anchored 8 px from the bottom-left corner of the simulation canvas (pinned rather than cursor-following so it never flickers or obscures the brush). Background uses `bg_elevated` at 92% opacity with 1 px `border`, preserving full WCAG contrast.

- **Fluid mode:** `(128, 94) |v|=1.42 d=0.81 p=-0.04` (or `(128, 94) SOLID` on obstacle cells).
- **EM mode:** `(256, 180) Ez=+0.74 |H|=0.61 e=2.25` (or `PEC` on conductor cells; appends `f=0.08` when hovering a source).
- **Visibility:** Appears while pointer hovers inside the canvas and probe is enabled (`I`). Hides automatically during any drag or when pointer leaves the canvas.

## 7. Preset Picker

Presets are mode-scoped and load immediately on click (or shortcut `1`-`5`) with zero confirmation dialog. In Compact mode, clicking the Presets icon opens a compact anchored popover; in Expanded mode, presets appear directly at the top of the inspector rail.

- **Fluid Mode (4 presets):**
  1. `Von Karman` (uniform left inflow past a circular cylinder, shedding alternating vortices)
  2. `Jet` (continuous high-speed nozzle on left wall injecting dye into quiescent fluid)
  3. `Two Vortices` (pair of co-rotating vortices initialized for merger dynamics)
  4. `Lid Cavity` (enclosed box with moving top wall driving primary and corner eddies)
- **EM Waves Mode (5 presets):**
  1. `Double Slit` (plane-like line source facing a PEC barrier with two symmetric slits)
  2. `Convex Lens` (biconvex dielectric slab, `eps_r = 2.25`, focusing a point or plane wave)
  3. `Waveguide Bend` (90-degree PEC channel guiding a continuous wave around a corner)
  4. `Corner Reflector` (two orthogonal PEC walls reflecting an oblique pulse back toward source)
  5. `Phased Array` (4 point sources spaced at half-wavelength with adjustable phase offset steering the beam)

## 8. Persisted Settings

Stored as JavaScript Object Notation (JSON) in the OS user config directory (`%APPDATA%\fluid_em_waves_widget\config.json` on Windows, `~/.config/fluid_em_waves_widget/config.json` on Linux, `~/Library/Application Support/fluid_em_waves_widget/config.json` on macOS). Never committed to the repository.

```json
{
  "schema_version": 1,
  "window": {
    "x": 120.0,
    "y": 120.0,
    "width": 360.0,
    "height": 360.0,
    "expanded": false,
    "pin_on_top": true,
    "opacity": 0.96,
    "edge_peek": false,
    "snapped_edge": null
  },
  "appearance": {
    "theme": "dark",
    "fluid_colormap": "viridis",
    "em_colormap": "berlin",
    "probe_enabled": true
  },
  "simulation": {
    "mode": "fluid",
    "fluid_preset": "von_karman",
    "em_preset": "double_slit",
    "resolution": "med",
    "speed": 1.0,
    "brush_radius": 8,
    "em_waveform": "sine",
    "em_permittivity": 2.25
  }
}
```

Writes are debounced (500 ms after last change) and atomic (write temp file, rename) so a crash never corrupts settings. Missing or invalid fields fall back silently to defaults.

## 9. Throttling Behavior (User-Visible)

| Window Condition | Simulation | Render Rate | User-Visible Behavior |
|---|---|---|---|
| Focused or pointer hovered (active) | Running (unless user-paused) | Up to 60 FPS | Full interactive responsiveness; hovering an unfocused pinned widget counts as active |
| Visible, unfocused, pointer outside | Running (unless user-paused) | Capped at 30 FPS | Smooth ambient motion on desktop with lower CPU draw |
| Edge-peeked (auto-hidden) | Paused automatically | 0 FPS (event-driven repaint) | Resumes seamlessly on un-peek; CPU drops below 2% |
| Hidden to tray or minimized | Paused automatically | 0 FPS (no repaint) | Minimizing or hiding pauses stepping and stops repaints; resumes on restore; CPU < 2% |
| User-paused (`Space`) | Paused | Event-driven only (on input/UI change) | Play icon shown; single-step (`.` or `Right Arrow`) advances 1 frame; `R` resets |

Continuous `ctx.request_repaint()` is called only when the simulation is actively running and visible (not paused, minimized, hidden, or peeked). Otherwise the event loop sleeps until an OS window event, tray click, or hover wakes it.
