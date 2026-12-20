# Changelog

Format: `vMAJOR.INTERMEDIATE.FEATURE.PATCH`.

## v0.1.0.0 (2026-12-20)

- MVP milestone: real-time Stable Fluids and FDTD TMz desktop widget with nine presets, mouse and touch editing, tray, themes and a Python package with NumPy reference solvers.
- Measured on the release build: 95th percentile frame 3.1 ms fluid 256x256 and 4.2 ms FDTD 512x512, idle CPU 0.00%, 94 MB RAM, 5.89 MB exe, 229 ms start (`docs/RELEASE.md`, `docs/BENCH.md`, `docs/MVP_REPORT.md`).

## v0.0.15.0 (2026-12-20)

- Window opacity now applies once: the background is painted only beside the field, so 50 percent opacity composites to 50 percent.
- `--screenshot` captures no longer step past `--frames N` while waiting for the image; `--frames 0` is rejected.

## v0.0.14.0 (2026-12-20)

- Electromagnetic sources placed or switched to a pulse later in a run now start their own pulse and carrier, so late pulses radiate; preset pulse delays are kept.
- Fluid presets restart their inlet and perturbation schedule on load, reset and resolution change.

## v0.0.13.0 (2026-12-20)

- The Windows x86-64 exe links the C runtime statically and no longer imports the Visual C++ runtime DLL.
- Window and taskbar icon match the tray icon.

## v0.0.12.0 (2026-12-20)

- Added desktop frame measurements with `uv run fewpy-bench`. Reduced fluid pressure synchronization and interpolation overhead while retaining 100 projection sweeps.

## v0.0.11.0 (2026-12-20)

- Improved electromagnetic wave visualization with signed square-root scaling for electric-field display; the solver fields are unchanged.

## v0.0.10.0 (2026-12-20)

- Tuned lid-driven cavity circulation and dye visibility, narrowed the double-slit source to its aperture span, and corrected phased-array spacing and phase for a visible 20-degree steered beam.

## v0.0.9.0 (2026-12-20)

- Desktop widget: frameless window with drag, resize, compact and expanded sizes, opacity, pin on top, edge snap and peek; tray menu; settings saved in the user config folder.
- Live simulation loop for both modes: pause, single step, speed, reset, resolution tiers, presets, colormaps; mouse and touch painting of flow, dye, obstacles, sources, dielectrics and conductors; touch cancel no longer paints.
- Material edges contrast with every colormap value.
- `--frames N` runs exactly N steps; `--expanded` and `--theme` for captures; `scripts/capture.py` writes dark and light screenshots of every preset into `docs/media`.
- CI launches the app headless in both modes and fails on a crash or a blank or frozen image.

## v0.0.8.0 (2026-12-19)

- Electromagnetic waves: Rust TMz solver with absorbing edges, dielectrics, conductors, and point, line and pulsed sources; EM presets now propagate.

## v0.0.7.1 (2026-12-19)

- Fixed Von Karman freestream flow with x-periodic and y-wall boundaries; verified sustained inlet flow, low divergence and dye transport to the cylinder.

## v0.0.7.0 (2026-12-19)

- Added staggered fluid flow, dye transport, solid obstacles and Python access to simulation stages. Fluid presets now apply inlet, outlet, lid and dye-refresh drivers on every simulation step.

## v0.0.6.1 (2026-12-19)

- Presets: missing driver fields (inflow ramp and outlet band, lid dye refresh, pulse width and delay, source amplitude and ramp); corner reflector corners match the spec.

## v0.0.6.0 (2026-12-19)

- Presets: cylinder wake, jet, two vortices, lid-driven cavity, double slit, convex lens, waveguide bend, corner reflector, phased array; sources and drivers staged at load and reset.

## v0.0.5.0 (2026-12-19)

- Settings saved to the user config directory (config.json): window geometry, pin, opacity, edge-peek and simulation choices; debounced atomic writes, per-field fallback, corrupt file kept as config.json.bad.

## v0.0.4.0 (2026-12-19)

- Window shell: drag from the top strip or Alt+drag, resize from any edge, snap to screen edges and corners, edge-peek auto-hide, compact and expanded sizes (E), pin on top (P), single-layer window opacity.
- NumPy reference FDTD (TMz, split-field PML) with physics acceptance tests.

## v0.0.3.0 (2026-12-19)

- Colorblind-safe colormaps (Berlin, Vik, PuOr, Viridis, Cividis, Inferno, Mako) and WCAG 2.1 dark and light themes.

## v0.0.2.0 (2026-12-19)

- Added checked grids, ordered simulation commands, borrowed render fields and Python stage snapshots. Solver states are placeholders.

## v0.0.1.0 (2026-12-19)

- Walking skeleton: Cargo workspace (`few_core`, `few_app`, `few_py`), frameless always-on-top window showing a Rust test pattern, `fewpy` Python package importing the core through PyO3, CI on Windows and Ubuntu, release workflow for `v*` tags.
