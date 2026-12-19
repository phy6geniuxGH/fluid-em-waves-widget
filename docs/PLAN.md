# Plan: fluid_em_waves_widget

Task board. Owner letters: `a` Claude Code (app shell, integration, packaging, continuous integration (CI)), `b` Codex (solvers, bindings, reference solvers, physics tests, benchmarks), `c` Gemini (egui user interface (UI), interactions, themes, presets, user experience (UX) polish, docs, media). Reviews follow AGENTS.md section 1a: never self-review.

Branch for task `xNNNN-title` is `feature/fsdc-xNNNN-title`. Planned versions are a guide; a runtime branch takes the next free version at merge. Docs and test branches keep the current version.

Status: Done, Active, Ready (can start after "go"), Blocked (waiting on a dependency).

## Phase 0: Bootstrap (v0.0.1.0)

| ID | Task | Owner | Status | Version |
|---|---|---|---|---|
| a0000-bootstrap | git, AGENTS.md, hooks, walking skeleton, CI, tag | a | Done (Codex approved) | v0.0.1.0 |

## Phase 1: Design (no runtime change)

| ID | Task | Owner | Reviewers | Status | Acceptance |
|---|---|---|---|---|---|
| c0001-design | `docs/UX.md`, `docs/ARCHITECTURE.md` draft, proposed ADRs (architecture decision records) | c | b, a | Active | Every section 4 interaction mapped with conflicts resolved; WCAG 2.1 ratios for every token pair; module map keeps files under 600 lines |
| b0001-test_map | `docs/PHYSICS_TESTS.md`: PT-F01..04, PT-E01..06, PT-P01..04, PT-U01, PT-R01 | b | a | Active (round 1 changes: PT-F04, PT-E06) | Every hard rule 4 test has setup, metric, threshold, runtime, side |
| b0002-spike | Throwaway performance spike: 256x256 fluid step (Jacobi vs red-black Gauss-Seidel at matched divergence, serial vs rayon at 1/2/4/8/16 workers) and 512x512 FDTD step. Not merged; numbers go into FEW-17 | b | a | Done (b159d56) | Median and 95th percentile step times on the Ryzen 9 7945HX, build path printed, recommendation |
| c0009-presets_spec | `docs/PRESETS.md`: geometry, parameters, sources and expected visuals for all 9 presets; double slit reuses PT-E05 | c | b, a | Active (Codex changes round 1) | Every preset has grid per tier, normalized geometry, Courant-checked materials, linked physics test where one applies |
| a0001-plan | This board, `IMPROVEMENTS.md`, final ADRs in DECISIONS.md | a | b | Active | Francis says "go" |

>>> STOP: Phase 1 summary to Francis, wait for "go". <<<

## Phase 2: Solvers (track b)

| ID | Task | Depends | Reviewers | Version | Acceptance |
|---|---|---|---|---|---|
| b0010-core_api | Shared interfaces first: `few_core::grid` (checked Grid2D), `command` (SimCommand with tick stamps, ProbeSample), `SimulationEngine` facade with stub solvers, borrowed field views for rendering, Python stage-access hooks | b0001 | a, c | v0.0.2.0 | Compiles; c0002 and a0004 can build against it; checked-size exception tests |
| b0003-fluid_ref | NumPy reference Stable Fluids: semi-Lagrangian advection, projection, vorticity confinement, dye, obstacles | b0001 | a | none (Python reference) | PT-F01..04 pass in pytest |
| b0004-fluid_core | Rust Stable Fluids in `few_core::fluid` (FEW-17: red-black, 16-row bands), fixed step, seeded; ships its own minimal fluid bindings (stage access, field snapshots) | b0010, b0003 | a, c | v0.0.3.0 | PT-F01..04 in cargo test; PT-P01, PT-P02 parity via pytest; PT-R01 fluid half |
| b0005-fdtd_ref | NumPy reference FDTD TMz (Ez, Hx, Hy), Yee grid, graded split-field PML, sources | b0001 | a | none | PT-E01..06 pass in pytest (PT-E05 marked slow) |
| b0006-fdtd_core | Rust FDTD in `few_core::fdtd`, Courant check at config time, sine and Gaussian sources, dielectric and perfect conductor masks; ships its own minimal FDTD bindings | b0010, b0005 | a, c | v0.0.4.0 | PT-E03, PT-E04, PT-E06 in cargo test; PT-P03, PT-P04 parity; PT-E01, E02, E05 against Rust via fewpy; PT-R01 wave half |
| b0007-bindings | Public PyO3 API polish for both solvers: create, step, commands, owned field snapshots | b0004, b0006 | a | v0.0.5.0 | pytest drives both Rust solvers; size limits validated with exception tests |

## Phase 3: Interaction and UI

| ID | Task | Owner | Depends | Reviewers | Version | Acceptance |
|---|---|---|---|---|---|---|
| a0002-shell | Window shell: frameless, drag to move, resize from any edge, compact and expanded sizes, opacity, pin on top, snap to edges, edge-peek auto-hide | a | c0001 | b, c | v0.0.5.0 | Manual checklist in merge body; no flicker; double-buffered |
| a0003-settings | Settings JSON in the user config dir, load on start, save on change, schema version, corrupt-file fallback | a | a0002 | b | v0.0.6.0 | Unit tests for round trip and corrupt file; never written inside the repo |
| a0004-loop | Simulation loop integration: elapsed-time accumulator with fixed increments and catch-up cap, tick-stamped command batches, frame and upload timer hook for b0008, speed, pause, single step, reset, resolution presets, throttle (pause when hidden, minimized or peeked; cap FPS when unfocused), reusable pixel buffers | a | b0010, b0004, b0006, c0002 | b | v0.0.8.0 | Idle CPU below 2% paused or hidden (measured); replay at different render rates gives identical fields; quarter, 4x, pause, single-step tests |
| a0005-tray | Tray icon per UX.md: show/hide, mode, pause/play, reset, pin, quit, through a shell event interface; close quits when no tray host exists | a | a0002 | b, c | v0.0.8.0 | Works on Windows; builds on macOS and Linux |
| a0006-smoke | PT-U01 headless smoke: N frames per mode, nonuniform first and changed last frame (velocity or tracer, not divider dye), exit 0; native launch under xvfb on Linux | a | a0004 | b | none (test) | Green on windows-latest and ubuntu-latest |
| c0002-theme | Theme tokens, colormaps (diverging for Ez, sequential for dye and speed, colorblind-safe), field-to-RGBA mapping over borrowed slices, one vertical flip tested on an asymmetric grid | c | b0010 | b, a | v0.0.9.0 | WCAG 2.1 contrast test passes for every token pair |
| c0003-controls | Toolbar: mode switch, pause/play, step, reset, speed, resolution, colormap, presets; probe readout on hover. Icons + tooltips only | c | c0002, a0004 | b, a | v0.0.10.0 | Every control reachable by mouse and key; no helper text |
| c0004-fluid_input | Fluid input: left-drag velocity + dye along the stroke, right-drag obstacle, Shift+drag erase, scroll brush radius; touch: tap, drag, long-press | c | b0004, c0003 | b, a | v0.0.11.0 | Command-sequence tests for pointer and touch traces incl. modifier conflicts and hold threshold; GIF |
| c0005-em_input | EM input: click place source, drag to move, toggle sine or pulse, scroll over source for frequency, right-drag dielectric (permittivity slider), Ctrl+right-drag conductor, Shift+drag erase; touch: tap = click, drag = left-drag, long-press = right-drag | c | b0006, c0003 | b, a | v0.0.12.0 | Command-sequence tests for pointer and touch traces incl. modifier conflicts; GIF |
| c0006-presets | Presets as data in `few_core::presets`: cylinder wake, jet, two vortices, lid-driven cavity; double slit, convex lens, waveguide bend, corner reflector, phased array (2 to 4 sources with phase offset) | c | c0009, b0004, b0006 | b (code), a | v0.0.13.0 | Each preset loads at every resolution tier (geometry in normalized coordinates), runs 1,000 steps without NaN (not a number); double slit uses PT-E05 proportions (PT-E05 itself stays at 768x512) |
| c0007-media | Screenshot of each mode and preset into `docs/media/` | c | c0003, c0006 | a | none | One PNG per preset |

## Phase 4: Hardening and release

| ID | Task | Owner | Depends | Reviewers | Version | Acceptance |
|---|---|---|---|---|---|---|
| b0008-bench | `bench/` + `uv run fewpy-bench`: per-mode solver, colormap, upload and frame times (median, 95th percentile), build path, CPU | b | b0007, a0004 | a | none | Reproduces the target table |
| b0009-profile | Profile hot loops, optimize until 60 FPS at 256x256 fluid and 512x512 FDTD, physics tests still green | b | b0008 | a | v0.0.14.0 | Measured 95th percentile frame <= 16.67 ms |
| a0007-release | Exe size, cold start, RAM, icon, release workflow dry run, launch on a clean Windows host, CHANGELOG | a | all Phase 3 | b | v0.0.15.0 | Exe < 15 MB, RAM < 120 MB, cold start < 1 s (measured) |
| c0008-readme | README with GIFs, usage, controls table | c | c0007 | a | none | GIFs for both modes |
| a0008-mvp | Final Codex review of develop, local tag v0.1.0.0, ask Francis to ship the milestone | a | everything | b | v0.1.0.0 | No open high-severity findings; every target reported as measured |

## Gemini queue (hold until Francis says proceed, not before 2026-12-23)

Found while capturing `docs/media` on the release build (one step per frame, Medium tier). Shots live in a0007 `docs/media/`; the c0007 worktree shots (77576af) are superseded.

| ID | Task | Evidence | Acceptance |
|---|---|---|---|
| c0020-lid_cavity | Tune `lid_cavity` so the primary vortex reads clearly (lid speed, dye seeding) | At 3600 steps the circulation is faint | Visible primary circulation by 3600 steps; preset NaN test still green |
| c0021-double_slit | Make fringes readable: the source band below the barrier dominates the symmetric autoscale | Fringes at 830 steps are dim next to the saturated source band | Fringes clearly visible in `double_slit.png`; PT-E05 proportions kept |
| c0022-phased_array | Check emitter spacing and phase offset; emitters overlap near the center and no steered beam shows | `phased_array.png` at 660 steps | Beam steered about 20 degrees as in SHOTLIST; spacing stated in PRESETS.md |
| c0007-closeout | Review all 18 PNGs against SHOTLIST expectations; recapture with `uv run python scripts/capture.py` after c0020..c0022 | 9 presets x dark compact + light expanded | Every row of SHOTLIST matches its image |
| c0008-readme | README GIFs (SHOTLIST section 2) and fold the c0004 README Usage refresh (0ff29c7, not yet in a0007) | README has no media | GIFs for both modes, under 2 MB each |

## Backlog (do not build before MVP)

3D; coupled fluid-EM; GPU (graphics processing unit) compute; recording and export; Python scripting console. Proposals with effort and value go in `IMPROVEMENTS.md`.

## Parallel lanes after "go"

| Lane | First task | Then |
|---|---|---|
| a | a0002-shell (needs only the design) | a0003, a0005, a0004 once solvers land, a0006, a0007 |
| b | b0010-core_api, then b0003 and b0005 | b0004, b0006, b0007, b0008, b0009 |
| c | c0002-theme (after b0010) | c0003, c0006, c0004, c0005, c0007, c0008 |
