# fluid_em_waves_widget

A desktop widget for real-time two-dimensional fluid flow and electromagnetic waves. The Rust core runs Stable Fluids and finite-difference time-domain (FDTD) simulations; the native Rust window renders the fields and accepts mouse, touch, scroll, and keyboard input.

## Run

```sh
cargo run -p few_app --release
```

### Command-line flags

| Flag | Values | Purpose |
|---|---|---|
| `--frames N` | Integer, at least 1 | Advance exactly N simulation steps, render, and exit |
| `--mode` | `fluid` or `em` | Start in Fluid or Electromagnetic Waves mode |
| `--preset` | `von_karman`, `jet`, `two_vortices`, `lid_cavity`, `double_slit`, `convex_lens`, `waveguide_bend`, `corner_reflector`, `phased_array` | Load a built-in preset |
| `--theme` | `dark` or `light` | Select the theme; Electromagnetic Waves defaults to Berlin in dark mode and Vik in light mode; switching themes changes the colormap only when it is the previous theme's default |
| `--expanded` | None | Start with the inspector rail open |
| `--screenshot` | PNG path | Save a screenshot after `--frames N` |

Exit codes are 0 for normal exit or a completed capture, 1 for runtime or screenshot failure, and 2 for invalid command-line arguments.

## Controls

### Canvas interactions

| Mode | Input | Action |
|---|---|---|
| Fluid | Left-drag or touch drag | Inject velocity and dye along the stroke |
| Fluid | Right-drag or touch long-press (350 ms) | Paint an impermeable obstacle |
| Fluid | Touch tap | Add a short radial impulse and dye burst |
| Fluid | Shift + drag | Erase an obstacle and damp the local field |
| Fluid | Scroll | Change brush radius from 2 to 32 cells |
| Electromagnetic Waves | Left-click or touch tap | Place a point source, or toggle its sine or Gaussian pulse waveform |
| Electromagnetic Waves | Left-drag or touch drag on a source | Move the source |
| Electromagnetic Waves | Scroll over a source | Change its frequency by 5 percent |
| Electromagnetic Waves | Right-drag or touch long-press | Paint dielectric material using the relative permittivity setting |
| Electromagnetic Waves | Ctrl + right-drag | Paint a perfect electric conductor (PEC) |
| Electromagnetic Waves | Shift + drag | Erase material or a point source |
| Window | Drag the top strip or Alt + left-drag | Move the frameless window; it snaps near screen edges |
| Window | Drag an edge or corner | Resize the window |

### Keyboard shortcuts

| Key | Action |
|---|---|
| `M` | Switch between Fluid and Electromagnetic Waves |
| `Space` | Pause or resume |
| `.` or `Right Arrow` | Step once; when running, pause then step |
| `R` | Reset the active simulation or reload its preset |
| `1` to `4` (Fluid), `1` to `5` (Electromagnetic Waves) | Load a preset for the active mode |
| `[` and `]` | Decrease or increase simulation speed |
| `E` | Expand or collapse the window |
| `P` | Pin the window on top |
| `I` | Toggle the hover probe |
| `W` | Toggle the Electromagnetic Waves source waveform |
| `C` | Cycle the colormap |
| `T` | Switch between dark and light themes |
| `Esc` | Cancel a drag or close a popover; when idle, hide to the system tray if available |

### Window and settings

- Compact mode opens at 360 x 360 pixels. The top toolbar appears when the pointer enters the top strip.
- Expanded mode adds a 180-pixel inspector rail for presets, simulation speed, brush size, material settings, resolution, colormap, theme, and opacity.
- On Windows, closing hides the widget to the system tray. On macOS and Linux, closing exits because a tray host is not enabled.
- Preferences are stored as JSON in the operating system user configuration folder. Set `FEW_CONFIG_DIR` to override it. `--frames` runs do not read or write user settings unless this variable is set.

## Presets

| Mode | Presets |
|---|---|
| Fluid | Von Karman cylinder wake, Jet, Two Vortices, Lid Cavity |
| Electromagnetic Waves | Double Slit, Convex Lens, Waveguide Bend, Corner Reflector, Phased Array |

### Demonstrations

Fluid flow around the cylinder:

![Fluid flow demonstration](docs/media/fluid_demo.gif)

Electromagnetic double-slit interference:

![Double-slit wave demonstration](docs/media/em_demo.gif)

Static preset captures are listed in [the media shot list](docs/media/SHOTLIST.md). Regenerate the PNG captures with:

```sh
uv run python scripts/capture.py
```

Regenerate both GIFs with `uv run python scripts/capture_gifs.py`. This uses FFmpeg from `PATH` and captures the step ranges in the shot list. No Python package is added.

## Project layout

| Path | Purpose |
|---|---|
| `crates/few_core` | Rust solvers, presets, and field rendering. No user interface dependencies |
| `crates/few_app` | Native desktop window and user interface |
| `crates/few_py` | PyO3 bindings exposed as `fewpy._core` |
| `python/fewpy` | NumPy reference solvers and benchmarks |
| `scripts/capture.py` | Preset screenshot capture driver |
| `scripts/capture_gifs.py` | Deterministic README GIF capture and FFmpeg encoding |
| `tests/python` | Python tests |

## Python development

```sh
uv sync
uv run pytest
uv run fewpy-bench
```

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
uv run ruff check
```

All simulation runs locally. The app makes no network calls and sends no telemetry.
