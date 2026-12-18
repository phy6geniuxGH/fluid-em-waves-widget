# Architecture Draft: fluid_em_waves_widget

System architecture for the desktop widget, Rust compute core, and Python test/benchmark harness. Designed to keep every source file under 600 lines, preserve strict separation between physics and User Interface (UI), and meet the 60 Frames Per Second (FPS) and < 15 MB binary targets.

## 1. Stack Decision: Keep Rust `eframe`/`egui`

The default stack from FEW-03 (`eframe` 0.38 with the `glow` OpenGL backend and `App::ui(ui)`) is retained over the PySide6 + PyO3 alternative:

| Criterion | Target | Rust `eframe`/`egui` | PySide6 + PyO3 (bundled) |
|---|---|---|---|
| Release executable size | < 15 MB | 4.52 MB (measured, Phase 0 skeleton) | ~50 to 80 MB (cited: Qt6 Core/Gui/Widgets + Python runtime) |
| Cold start | < 1 s | Not measured yet (target < 1 s); skeleton 120-frame run: 1.82 s wall (measured) | ~1.5 to 2.5 s (assumed: unpack + Qt plugin load) |
| Idle Random Access Memory (RAM) | < 120 MB | ~30 to 60 MB (assumed) | ~100 to 160 MB (assumed: Python + NumPy + Qt6) |
| 60 FPS texture path | 16.67 ms/frame | In-process slice upload to OpenGL texture | Crosses Python Global Interpreter Lock (GIL) + Qt pixmap copy |

PySide6 cannot meet the < 15 MB executable target without an external Python installation and adds marshaling overhead on every frame. Keeping `eframe`/`egui` wins on binary size, startup latency, memory footprint, and single-binary distribution while keeping `python/fewpy` focused on reference solvers, physics tests, and benchmarks.

## 2. Crate and Module Structure

Every module has a single responsibility and a soft cap of 400 lines (hard cap 600 lines per rule 6). `unsafe_code = "forbid"` applies workspace-wide. Build tracks follow FEW-07: `(a)` Claude Code (shell, integration, packaging, CI), `(b)` Codex (solvers, bindings, reference solvers, physics tests, benchmarks), `(c)` Gemini (egui UI, interactions, themes, colormaps, presets, UX polish, docs, media).

```text
crates/
  few_core/                      # Zero UI dependencies; deterministic, seeded physics
    src/
      lib.rs                     # Public Application Programming Interface (API), APP_VERSION, SimulationEngine facade (b/a)
      grid.rs                    # Flat row-major Grid2D<f32>, checked size limits, indexing (b)
      command.rs                 # SimCommand enum, ProbeSample, Mode, ResolutionTier (a/b/c shared contract)
      colormap.rs                # 256-entry Red-Green-Blue-Alpha (RGBA) lookup tables (LUTs) + overlay rasterizer (c)
      fluid/                     # Track b (Codex)
        mod.rs                   # FluidConfig, FluidState, fixed-step driver
        advect.rs                # Semi-Lagrangian velocity and dye advection
        project.rs               # Red-black Gauss-Seidel (or Jacobi) pressure projection
        vorticity.rs             # Vorticity confinement and brush/obstacle application
      fdtd/                      # Track b (Codex)
        mod.rs                   # Finite-Difference Time-Domain (FDTD) config (Courant check), Transverse Magnetic z-polarized (TMz) Yee step
        pml.rs                   # Graded split-field Perfectly Matched Layer (PML)
        sources.rs               # Continuous sine and Gaussian pulse point/line sources
      presets/                   # Track c (Gemini, data-driven; reviewed by b and a)
        mod.rs                   # PresetId enum, fractional geometry descriptors, and dispatch
        fluid_presets.rs         # Von Karman, Jet, Two Vortices, Lid Cavity
        em_presets.rs            # Double Slit (reuses PT-E05 proportions), Convex Lens, Waveguide, Corner, Phased Array
      pattern.rs                 # Phase 0 test pattern (retained for smoke/bench parity)

  few_app/                       # Native desktop widget (eframe 0.38 / egui)
    src/
      main.rs                    # Entry point, Command-Line Interface (CLI) flags (--frames, --headless-smoke), NativeOptions (a)
      app.rs                     # FewApp struct, App::ui(ui), frame timing, throttling state machine (a)
      window.rs                  # Frameless drag, 8-edge resize, edge snap, edge-peek timer, opacity (a)
      input.rs                   # Mouse/touch/scroll/key conflict resolver -> Vec<SimCommand> (c)
      render.rs                  # Two reusable RGBA pixel buffers, single TextureHandle upload, overlays (a/c)
      ui_bar.rs                  # Auto-hiding top icon bar, preset popover, hover probe chip (c)
      ui_inspector.rs            # Expanded right inspector rail (sliders, presets, colormaps) (c)
      theme.rs                   # Dark/Light theme tokens (Web Content Accessibility Guidelines (WCAG) 2.1 verified) and egui Visuals (c)
      settings.rs                # Debounced atomic JavaScript Object Notation (JSON) persistence in Operating System (OS) user config dir (a)
      tray.rs                    # System tray icon and menu events (show/hide, pin, mode, pause, reset, quit) (a)

  few_py/                        # PyO3 + maturin bindings (abi3-py311)
    src/
      lib.rs                     # Module registration (_core)
      fluid_py.rs                # FluidSim Python wrapper returning NumPy views/arrays
      fdtd_py.rs                 # FdtdSim Python wrapper returning NumPy views/arrays

python/fewpy/
  __init__.py                    # Public Python exports
  ref_fluid.py                   # NumPy Stable Fluids reference solver (tests only)
  ref_fdtd.py                    # NumPy 2D TMz FDTD + PML reference solver (tests only)
  bench.py                       # Release benchmark CLI (fewpy-bench)
```

### Key Data Layout Choices

- **Coordinate convention (`docs/PHYSICS_TESTS.md`):** Physics grids use a lower-left origin (`h = 1`, zero-based). `few_app::input` flips screen Y (`grid_y = 1.0 - screen_norm_y`) when emitting `SimCommand` and `probe` calls, and `few_core::colormap` writes RGBA rows from `y = height - 1` down to `0` so OpenGL displays the field upright.
- **Flat row-major `Vec<f32>` (`grid.rs`):** Each field (`u`, `v`, `p`, `div`, `dye`, `solid` in Fluid; `ez`, `hx`, `hy`, `eps_r`, `pec`, PML split arrays in FDTD) lives in its own contiguous `Vec<f32>` (or `Vec<u8>` for masks) with explicit staggered extents. Checked multiplication (`checked_mul`) and a hard dimension cap (max 2048 x 2048) prevent unchecked allocations from Python or malformed configs.
- **Two reusable RGBA pixel buffers (`colormap.rs` + `render.rs`):** `few_app::render` owns two pre-allocated `Vec<u8>` buffers sized `w * h * 4` (ping-pong front/back staging). `few_core::colormap::render_rgba(&state, palette, &mut back_buf)` writes into the back buffer with zero per-frame heap allocation, then uploads once per displayed frame to `egui::TextureHandle`.

## 3. Per-Frame Data Flow

```text
  OS / egui Events (mouse, touch, scroll, keys, tray)
                         |
                         v
            [few_app::input & window]
    - Resolve conflicts (chrome > UI > Shift > Ctrl > source hit)
    - Map window pixels -> normalized [0, 1] grid coordinates
    - Emit Vec<SimCommand> + WindowAction
                         |
                         v
              [few_core::SimulationEngine]
    1. Stamp incoming Vec<SimCommand> as a TickBatch { tick, commands }
    2. Apply TickBatch in deterministic FIFO order (validate before mutation)
    3. Elapsed-time accumulator advances 0..=max_steps_per_frame fixed-dt steps
       - Internal Rayon parallel row bands (16-row bands; serial if <= 128x128)
       - Deterministic barriers (H before E; red before black)
    4. Evaluate hover probe(norm_x, norm_y) -> Option<ProbeSample>
    5. Pure colormap/material rasterizer -> reusable &mut [u8] RGBA back buffer
                         |
                         v
               [few_app::render & ui_*]
    1. Single egui::TextureHandle::set() upload per displayed frame
    2. Draw canvas quad + crisp vector overlays (EM sources, brush ring)
    3. Draw top bar / inspector rail / bottom-left probe chip
    4. Schedule next repaint (immediate 60 FPS, 30 FPS unfocused, or sleep)
```

## 4. Threading, Scheduler, and Throttling Model

- **Simulation vs render:** The simulation runs synchronously inside `App::ui` before the texture upload, using `rayon` inside `few_core` for data-parallel row bands.
  - Spike evidence (`b0002-spike`, build `fsdc-b0002-spike/spike/target/release/step-spike.exe` at `b159d56`, AMD Ryzen 9 7945HX, 8 workers, 16-row bands, excluding rendering): measured 95th percentile step times are 2.8381 ms for 256 x 256 fluid (100 sweeps) and 0.3396 ms for 512 x 512 FDTD.
  - Scope: 60 FPS is a Medium-tier target (High tiers have 2.25x more cells and must be measured end-to-end with rendering before claiming). Synchronous stepping simplifies single-step and deterministic replay without promising zero latency or tear-free presentation from scheduling alone.
  - Escape hatch: because `few_app` communicates with `few_core` solely through `TickBatch` commands and a reusable RGBA staging buffer, moving `SimulationEngine` to a dedicated worker thread is a localized `few_app` refactor if Phase 4 full-frame profiling requires it.
- **Elapsed-time accumulator scheduler (`a0004-loop`):** Simulation speed must stay independent of monitor refresh rate, focus changes, and extra egui layout passes:
  - Nominal step period `base_step_period = 1 / 60 s`, scaled by `speed` (`0.25x`, `0.5x`, `1x`, `2x`, `4x`).
  - Measure `wall_dt = (now - last_frame_time).min(0.05 s)` (catch-up cap) and add `wall_dt * speed` to `accumulator`.
  - Advance at most `max_steps_per_frame = 8` fixed-`dt` ticks per displayed frame while `accumulator >= base_step_period` (covering full `4x` = 240 ticks/s even at the 30 FPS unfocused presentation cap). Under overload (when frame time exceeds `max_steps_per_frame` capacity), excess debt is dropped (`accumulator = accumulator.min(base_step_period)`) so the UI stays responsive; simulation speed degrades gracefully only under overload.
  - Enforce a `next_present_time` gate (`33.3 ms` when unfocused) so frequent input events waking `App::ui` do not cause extra simulation steps or bypass the 30 FPS unfocused cap.
  - On resume from pause, hide, or edge-peek: reset `last_frame_time = now` and `accumulator = 0.0`. While paused, apply incoming `SimCommand` edits immediately and re-render without advancing the tick counter. Single-step (`.`) consumes a one-shot flag once, advancing exactly 1 tick.
  - Required scheduler unit tests: `0.25x` speed, `4x` speed at both 30 FPS and 60 FPS, replay equality at equal tick counts across render rates, pause with live edits, resume clock reset, and single-step.
- **Rayon determinism:** Workers write only to disjoint output slices from immutable input slices within each pass. Diagnostic reductions (such as max divergence or total field energy) reduce partial sums in fixed row-index order and never use parallel floating-point sums to trigger early loop exit.
- **Idle throttling:**
  - Focused / hovered + playing: `ctx.request_repaint()`.
  - Unfocused + visible + playing: `ctx.request_repaint_after(Duration::from_millis(33))` plus the `next_present_time` gate (30 FPS cap).
  - Paused, minimized, hidden to tray, or edge-peeked: no repaint requested. The event loop sleeps until OS input or a tray event wakes it, meeting the < 2% idle CPU target.
- **Window transparency and opacity (`a0002-shell`):** Opacity control requires configuring `ViewportBuilder::with_transparent(true)` in `NativeOptions` and returning an alpha-premultiplied clear color from `eframe::App::clear_color` (for example `[0.0, 0.0, 0.0, 0.0]`), then scaling panel and canvas tint alpha by the user's `opacity` setting.

## 5. UI-to-Core Command Boundary (Rule 3)

`few_app` never inspects solver internals, computes derivatives, or mutates field arrays directly. Every user interaction becomes a typed `SimCommand` in `few_core::command`, stamped into a `TickBatch { tick: u64, commands: Vec<SimCommand> }` applied in FIFO order at the start of `tick`:

```rust
pub struct TickBatch {
    pub tick: u64,
    pub commands: Vec<SimCommand>,
}

pub enum SimCommand {
    // Fluid
    FluidStroke { x0: f32, y0: f32, x1: f32, y1: f32, radius_cells: u16, dye: f32 },
    FluidBurst { x: f32, y: f32, radius_cells: u16, impulse: f32, dye: f32 },
    PaintFluidSolid { x: f32, y: f32, radius_cells: u16 },
    EraseFluid { x: f32, y: f32, radius_cells: u16 },
    // Electromagnetic (EM)
    PlaceEmSource { x: f32, y: f32, waveform: SourceWaveform, freq: f32, phase_rad: f32 },
    MoveEmSource { id: u32, x: f32, y: f32 },
    RemoveEmSource { id: u32 },
    ToggleEmSourceWaveform { id: u32 },
    AdjustEmSourceFreq { id: u32, factor: f32 },
    SetEmSourcePhase { id: u32, phase_rad: f32 },
    SetPhasedArray { count: u8, phase_step_rad: f32 },
    PaintDielectric { x: f32, y: f32, radius_cells: u16, eps_r: f32 },
    PaintPec { x: f32, y: f32, radius_cells: u16 },
    EraseEm { x: f32, y: f32, radius_cells: u16 },
    // Shared
    SwitchMode(Mode),
    LoadPreset(PresetId),
    SetResolution(ResolutionTier),
    Reset,
}
```

### Command Validation and Replay Rules

- **Normalized endpoints:** `x, y` are validated finite, clamped to `[0.0, 1.0]`, and mapped to `min(floor(norm * N as f32) as usize, N - 1)` so every cell has uniform width `1 / N`, `0.0` maps to cell `0`, and `1.0` maps to `N - 1`. Unit tests verify the last-cell center (`1.0 - 0.5 / N -> N - 1`) and `y = 0.09375` mapping to row `24` (outside the 24-cell PML) on a `256` grid.
- **Zero-displacement stroke and touch tap:** Touch tap emits `FluidBurst` (radial outward impulse + dye). A `FluidStroke` with `(x0, y0) == (x1, y1)` injects dye only with zero velocity (never `NaN` from dividing by zero length).
- **Radius units:** `radius_cells` is in grid cells, clamped to `2..=32`.
- **Protected absorbing cells:** EM source placement and dielectric/PEC painting clip or reject cells inside the 24-cell PML rim (`[pml, W - pml) x [pml, H - pml)`) so interactive edits never corrupt absorbing layers.
- **Stable source IDs and phased array:** Sources receive monotonic `u32` IDs; `SetPhasedArray` clamps `count` to `2..=4` while preserving IDs of retained slots. Commands targeting stale or deleted source IDs are ignored cleanly without panic or mutation.
- **Validation before mutation:** `eps_r` is validated finite and within `[1.0, 12.0]` (preserving Courant stability) before modifying any grid cell; non-finite coordinates, frequencies, or phases are rejected before mutation.
- **Render-rate-independent replay test:** Replaying one recorded `Vec<TickBatch>` at 30 FPS vs 60 FPS (different wall-clock render intervals) must produce bit-identical field arrays.

Similarly, hover readouts call `engine.probe(norm_x, norm_y) -> Option<ProbeSample>`, returning pre-formatted physical scalars (`speed`, `dye`, `pressure`, `ez`, `h_mag`, `eps_r`, `material_kind`, `source_freq`). EM source hit-testing in `few_app::input` reads only the lightweight `engine.em_sources()` coordinate list (`id`, `norm_x`, `norm_y`, `waveform`, `freq`, `phase_rad`). One asymmetric-grid test verifies exactly one vertical Y flip across both rasterization and `probe`.

## 6. Headless and Native Smoke Verification

To satisfy rule 4 and `PT-U01` in `docs/PHYSICS_TESTS.md` on display-less Continuous Integration (CI) runners:
- `--headless-smoke N` (`PT-U01`): runs `few_app`'s frame driver with an offscreen pixel buffer (no physical display or input), initializes Fluid from `PT-F03` with a localized nonuniform dye tracer in the driven compartment (`x < 32`, or velocity magnitude visualization so first and last frames cannot be identical) and EM from `PT-E03`, steps once per frame for `N = 8` completed frames per mode, asserts nonuniform first frame and changed last pixel buffer, and exits 0.
- `--frames N`: launches the real native `eframe` window, renders N frames in each mode, and exits 0. Runs locally on Windows and under Xvfb on Linux CI to verify window creation and OpenGL texture upload.

## Proposed ADRs

Proposed Architecture Decision Records (ADRs) for Phase 1 review and adoption into `docs/reviews/DECISIONS.md` (numbered `FEW-09` onward, following accepted `FEW-07` and `FEW-08`).

### FEW-09: Retain Rust `eframe`/`egui` over PySide6 + PyO3
Decision: keep `eframe` 0.38 (`glow` backend) for `crates/few_app` instead of building a PySide6 shell. Why: the measured Rust skeleton binary is 4.52 MB against the < 15 MB target, whereas a bundled PySide6 + Qt6 + Python distribution is 50 to 80 MB, has slower cold start, higher idle RAM, and crosses the Python GIL on every 60 FPS frame.

### FEW-10: Flat row-major `Vec<f32>` grids in `few_core` (no `ndarray`)
Decision: implement a small checked `Grid2D<T>` wrapper over flat `Vec<T>` in `few_core::grid` rather than adding `ndarray`, using lower-left origin (`h = 1`) matching `docs/PHYSICS_TESTS.md`. Why: separate contiguous field vectors minimize dependencies, compile faster, enforce checked dimension arithmetic against untrusted Python inputs, and allow safe zero-unsafe row-band slicing for `rayon` parallelism.

### FEW-11: Colormap LUTs and RGBA rasterization in `few_core` with two reusable buffers
Decision: place the 256-entry colorblind-safe colormap LUTs and material overlay rasterizer in `few_core::colormap` (track `c`), writing into a caller-provided `&mut [u8]` from a pair of reusable ping-pong buffers in `few_app::render`. Why: both `few_app` and `python/fewpy` (for verification renders and documentation media) produce identical visuals without per-frame heap allocations, and `few_core` retains zero UI dependencies.

### FEW-12: Typed `SimCommand` queue and `ProbeSample` boundary
Decision: restrict all UI-to-solver interaction to `few_core::command::SimCommand` values applied in fixed tick order and read-only `ProbeSample` / source-list queries. Why: enforces hard rule 3 (zero solver logic in `few_app`), guarantees deterministic command application order for `PT-R01` replay tests, and decouples input mapping from solver data structures.

### FEW-13: Synchronous frame loop with internal `rayon` row-band parallelism
Decision: run `SimulationEngine::step()` synchronously inside `App::ui` using `rayon` row bands (16 or 32 rows, serial fallback for <= 128 x 128 grids) and deterministic pass barriers, subject to `b0002-spike` benchmark confirmation on worker count and projection solver. Why: eliminates inter-thread latency and frame tearing, makes single-step and `PT-U01` tests deterministic, and preserves a clean boundary to move stepping to a worker thread if Phase 4 profiling requires it.

### FEW-14: Minimal new dependencies for parallelism, persistence, and system tray (needs Francis's OK)
Decision: add `rayon` in `few_core` (parallel row-band solver loops), and `serde`, `serde_json` (JSON settings serialization), `directories` (standard OS user config path), and `tray-icon` (cross-platform OS system tray) in `few_app`. Why: each crate replaces error-prone platform-specific boilerplate with a focused, widely audited Rust crate while keeping the release binary well under the 15 MB target; flagged for Francis's Phase 1 approval per FEW-07 and rule 8.

### FEW-15: Event-driven idle throttling and auto-pause on hide or edge-peek
Decision: call `ctx.request_repaint()` only when focused and running, `ctx.request_repaint_after(33 ms)` when visible but unfocused, and request no repaints (with simulation auto-paused) when user-paused, minimized, hidden to tray, or edge-peeked. Why: directly achieves the < 2% idle CPU target without polling loops while keeping unfocused desktop visibility smooth at 30 FPS.
