# Presets Specification: fluid_em_waves_widget

Data-driven preset definitions for `crates/few_core/src/presets/` (task `c0006-presets`). All geometry uses normalized coordinates `(x, y) in [0, 1] x [0, 1]` with the lower-left physics origin and grid spacing `h = 1` defined in `docs/PHYSICS_TESTS.md`.

## 1. Resolution Tiers and Stability Contract

| Mode | Low | Med (Default) | High | Step `dt` | Boundary |
|---|---|---|---|---|---|
| Fluid (Mode A) | 128 x 128 | 256 x 256 | 384 x 384 | 0.10 | Free-slip closed walls (unless inflow/outflow noted) |
| Electromagnetic (EM, Mode B) | 256 x 256 | 512 x 512 | 768 x 768 | 0.50 | 24-cell graded split-field Perfectly Matched Layer (PML) + Perfect Electric Conductor (PEC) rim |

### Courant Stability Verification (EM Presets)

Per `docs/PHYSICS_TESTS.md` (`PT-E04`), Finite-Difference Time-Domain (FDTD) requires:

`S = max(1 / sqrt(eps_r * mu_r)) * dt / h <= 1 / sqrt(2) = 0.707107`

All EM presets use vacuum background (`eps_r = 1.0`, `mu_r = 1.0`), `h = 1.0`, `dt = 0.50`, and dielectrics with `eps_r >= 1.0` (`mu_r = 1.0`). Therefore `max(1 / sqrt(eps_r * mu_r)) = 1.0` in vacuum, giving global Courant number `S = 0.50 <= 0.707107` (29.3% stability margin) for every preset and resolution tier. Inside `Convex Lens` (`eps_r = 2.25`, refractive index `n = 1.5`), local `S_local = 0.333`, and wavelength `lambda_d = lambda_0 / 1.5 >= 10` cells at Med resolution to keep numerical dispersion low.

All presets must run 1,000 steps with zero Not-a-Number (NaN) or infinite values (`c0006` acceptance) and validate rasterized openings and source PML clearance after rounding at every tier. Arrival estimates below give nominal step counts per resolution tier (at 60 Frames Per Second (FPS), 1.0x speed = 60 steps/s, 4.0x speed = 240 steps/s; presets that need > 300 steps at Med may also run an optional deterministic warm-up or default speed 2x..4x).

## 2. Fluid Presets (Mode A)

Common defaults unless overridden: initial pressure `p = 0`, zero viscosity, 100 red-black Gauss-Seidel projection sweeps (reconciled with the `b0002-spike` production fixture: 2.8381 ms p95 at 256 x 256, 8 workers, 16-row bands), vorticity confinement strength `vort = 0.20`, sequential colormap `Viridis` (dye magnitude).

### F1. Cylinder Wake (`von_karman`)
- **Geometry:** Circular solid obstacle centered at `(0.25, 0.50)` with radius `r = 0.06` (cells: `7.7` Low, `15.4` Med, `23.0` High).
- **Initial fields:** Uniform horizontal velocity `u = 1.6`, `v = 0.0` outside obstacle; `dye = 0.0` outside the inlet strip, with `dye = 1.0` pre-seeded along the inlet strip (`x <= 0.02`, `y in [0.43, 0.57]`) so the inlet is visible on frame 0.
- **Sources and forcing:** Mass-balanced inlet/outlet: left-wall inflow (`x <= 0.02`) enforces `u = 1.6`, `v = 0.0` (with symmetry-breaking `v = 0.08 * sin(2 * pi * t / 4.0)` for the first 30 steps) and injects dye `dye = 1.0` along `y in [0.43, 0.57]`; right-wall outlet (`x >= 0.98`) enforces matching normal outflow `u = 1.6` (zero-gradient `dv/dx = 0`, total outflow flux equal to total inflow flux so global divergence sums to zero) and sets `dye = 0.0`.
- **Parameters:** `dt = 0.10`, `vort = 0.25`.
- **Tier arrival estimates (nominal advection `0.16` cells/step):** Dye reaches the cylinder (`0.25 * W`) in ~200 steps (Low), ~400 steps (Med), ~600 steps (High); alternating vortex street spans the right half by ~450 (Low), ~900 (Med), ~1,350 (High) steps (~3.8 s at Med with 4x speed, or use 300-step warm-up).
- **Shared physics test:** Exercises the solid-obstacle impermeability clamp and boundary dye zero-leakage from `PT-F03`.

### F2. Jet (`jet`)
- **Geometry:** Solid nozzle collar on left wall: two horizontal barrier segments at `x in [0.0, 0.06]` for `y in [0.40, 0.44]` and `y in [0.56, 0.60]`, framing an open nozzle at `y in (0.44, 0.56)`.
- **Initial fields:** Quiescent fluid (`u = 0`, `v = 0`, `dye = 0`) outside the nozzle emitter, with `u = 2.6` and `dye = 1.0` pre-seeded inside the emitter (`x in [0.01, 0.05]`, `y in [0.45, 0.55]`) so the jet is visible on frame 0.
- **Sources and forcing:** Continuous nozzle emitter at `x in [0.01, 0.05]`, `y in [0.45, 0.55]` injecting `u = 2.6`, `v = 0.05 * sin(2 * pi * t / 3.0)`, and `dye = 1.0` every step (closed walls; compensating return flow circulates cleanly around the upper and lower halves).
- **Parameters:** `dt = 0.10`, `vort = 0.28`.
- **Tier arrival estimates (nominal head advection `~0.26` cells/step):** Mushroom-head vortex dipole crosses mid-canvas (`x = 0.50`) by ~220 (Low), ~450 (Med), ~670 (High) steps, with Kelvin-Helmholtz shear roll-up visible by ~250 steps at Med.
- **Shared physics test:** Shares high-speed continuous injection and stability bounds with `PT-F02` (stress) and solid nozzle faces with `PT-F03`.

### F3. Two Vortices (`two_vortices`)
- **Geometry:** Open interior (no internal solid obstacles; closed free-slip outer walls).
- **Initial fields:** Two co-rotating Lamb-Oseen Gaussian vortices centered at `c1 = (0.38, 0.50)` and `c2 = (0.62, 0.50)`, core radius `sigma = 0.07`, peak tangential speed `v_max = 2.2` (counterclockwise):
  - For each center `c_k` with offset `(dx, dy)` and `r = sqrt(dx^2 + dy^2)`: tangential velocity `v_theta = v_max * (r / sigma) * exp(0.5 * (1 - (r / sigma)^2))`, projected onto `(u, v) = (-v_theta * dy / r, v_theta * dx / r)`.
  - Initial dye: `dye = exp(-(r1 / sigma)^2) + exp(-(r2 / sigma)^2)` clamped to `[0, 1]` so both cores glow brightly.
- **Sources and forcing:** None (free decay and merger).
- **Parameters:** `dt = 0.10`, `vort = 0.18`.
- **Tier arrival estimates:** Visible quarter-orbit and spiral filament stretching by ~150 (Low), ~300 (Med), ~450 (High) steps; merger into a single compound vortex completes by ~400 (Low), ~800 (Med), ~1,200 (High) steps.
- **Shared physics test:** Exercises smooth incompressible advection and projection accuracy (complementing `PT-F01` and `PT-P01`).

### F4. Lid-Driven Cavity (`lid_cavity`)
- **Geometry:** Enclosed square cavity with fixed 2-cell solid walls on left (`x < 2`), right (`x >= W - 2`), and bottom (`y < 2`) at every tier, and a moving top lid at `y >= 0.98` across the interior (`x in [2, W - 2)`).
- **Initial fields:** Quiescent interior (`u = 0`, `v = 0`) with initial top-lid speed `u = 4.0` at `y >= 0.98`, plus four horizontal dye tracers seeded at `y = 0.25, 0.50, 0.75, 0.92` (`dye = 1.0` in 4-cell bands) so circulation is immediately visible.
- **Sources and forcing:** Top lid (`y >= 0.98`, `x in [2, W - 2)`) enforces `u = 4.0`, `v = 0.0` every step; subtle dye refresh (`dye = 0.8`) along `y = 0.96`, `x in [0.10, 0.30]` keeps streaks crisp.
- **Parameters:** `dt = 0.10`, `vort = 0.25`.
- **Measured arrival:** On the Medium 256 x 256 release build (`target/release/fluid_em_waves_widget.exe`, v0.0.10.0), the upper tracer sweeps the right wall and the primary clockwise vortex with lower corner eddies is visible by 3,600 steps. Low and High tier arrival counts are unmeasured.
- **Shared physics test:** Closed-box boundary projection and wall clamping (`PT-P02`, `PT-F03`).

## 3. Electromagnetic (EM) Waves Presets (Mode B)

Common defaults unless overridden: initial fields `Ez = 0`, `Hx = 0`, `Hy = 0`; background `eps_r = 1.0`, `mu_r = 1.0`; `dt = 0.50` (`S = 0.50 <= 0.707107`, vacuum propagation `0.5` cells/step); 24-cell PML on all four edges; diverging colormap `Berlin` (dark theme) or `Vik` (light theme). All source positions sit strictly inside the non-PML interior (`[24, W - 24) x [24, H - 24)`).

### E1. Double Slit (`double_slit`)
- **Geometry (square display tiers; `PT-E05` 768 x 512 fixture stays independent):**
  - PEC barrier horizontal row at `y = 0.15625` (`80 / 512`) spanning `x in [0, 1]`, with two symmetric open slits centered at `x1 = 0.4375` (`336 / 768`) and `x2 = 0.5625` (`432 / 768`).
  - Slit separation `d = 0.125 * W`; slit opening width `w_slit = max(3, round(5 * W / 768))` cells (`3` Low, `3` Med from `3.33 -> 3`, `5` High).
  - The `PT-E05` physics test instantiates its own independent `768 x 512` fixture (`y_bar = 80`, `x = 336, 432`, `w_slit = 5`, `y_src = 48`) via the same checked builder.
- **Initial fields:** Vacuum (`eps_r = 1.0`, `mu_r = 1.0`) everywhere outside PEC barrier.
- **Sources:** Horizontal line source at `y = 0.09375` (`48 / 512`, mapping via `min(floor(norm * H), H - 1)` to row `24` on Low `256`, `48` on Med `512`, `72` on High `768`, strictly outside the 24-cell PML), spanning `x in [0.30, 0.70]` so it feeds both slits without bright source pixels at the outer edges. Continuous sine wave, period `T = 24` steps (vacuum wavelength `lambda = 12` cells), linear amplitude ramp over 8 periods (`192` steps), peak amplitude `1.0`, phase `0.0`. The independent PT-E05 fixture retains its full interior-width line source and exact `768 x 512` geometry.
- **Parameters:** `dt = 0.50`, `eps_r = 1.0`, `S = 0.50` (valid).
- **Tier arrival estimates (vacuum `0.5` cells/step):** Wavefront reaches mid-domain (`y = 0.50`) in ~210 (Low), ~420 (Med), ~630 (High) steps; crisp hyperbolic fringes reach `y = 0.90` by ~420 (Low), ~830 (Med), ~1,250 (High) steps (~3.5 s at Med with 4x speed).
- **Shared physics test:** Shares proportions and builder with `PT-E05` (double-slit fringe spacing within 5% of `lambda * L / d`).

### E2. Convex Lens (`convex_lens`)
- **Geometry (verified exact disk intersection):** Vertical biconvex dielectric lens centered at `(0.42, 0.50)` formed by the intersection of two disks of radius `R = 0.29` centered at `(0.42 - 0.21, 0.50) = (0.21, 0.50)` and `(0.42 + 0.21, 0.50) = (0.63, 0.50)`. Exact aperture height `2 * sqrt(0.29^2 - 0.21^2) = 0.400` (`y in [0.30, 0.70]`) and exact center thickness `2 * (0.29 - 0.21) = 0.160` (`x in [0.34, 0.50]`).
- **Initial fields:** `eps_r = 2.25` (`n = 1.5`) inside the lens, `eps_r = 1.0` outside; `mu_r = 1.0` everywhere.
- **Sources:** Vertical line source at `x = 0.20`, `y in [0.28, 0.72]`, continuous sine wave, period `T = 36` steps (`lambda_0 = 18` cells in vacuum, `lambda_d = 12` cells inside lens), ramp over 4 periods (`144` steps), amplitude `1.0`.
- **Parameters:** `dt = 0.50`, `eps_r = 2.25` (lens), global `S = 0.50`, local `S_lens = 0.333` (valid). Thick-lens focal length `f = 0.319`, placing the focal spot near `(0.74, 0.50)`.
- **Tier arrival estimates (source `x = 0.20` to focus `x = 0.74`, including `n = 1.5` lens delay):** Wavefront reaches focus in ~300 (Low), ~600 (Med), ~900 (High) steps (~2.5 s at Med with 4x speed, or ~10 s at 1x).
- **Shared physics test:** Exercises dielectric phase-speed slowing (`1 / sqrt(eps_r)`) validated in `PT-E01` and `PT-P03`.

### E3. Waveguide Bend (`waveguide_bend`)
- **Geometry:** 90-degree PEC rectangular waveguide channel of inner width `w_ch = 0.11` (`~56` cells at Med, supporting the fundamental mode with `lambda = 16` cells) and 3-cell PEC walls:
  - Horizontal leg from `x = 0.14` to `x = 0.555`, centered at `y = 0.32` (`y in [0.265, 0.375]`).
  - Vertical leg from `y = 0.265` to `y = 0.86`, centered at `x = 0.50` (`x in [0.445, 0.555]`).
  - Outer corner includes a 45-degree PEC miter bevel across `(0.50, 0.265)` to `(0.555, 0.32)` to reduce back-reflection and guide energy cleanly upward.
- **Initial fields:** Vacuum (`eps_r = 1.0`) inside and outside channel; PEC walls as above.
- **Sources:** Point source inside left entrance at `(0.20, 0.32)`, continuous sine wave, period `T = 32` steps (`lambda = 16` cells), ramp over 3 periods (`96` steps), amplitude `1.2`.
- **Parameters:** `dt = 0.50`, `eps_r = 1.0`, `S = 0.50` (valid).
- **Tier arrival estimates (path length `0.30 + 0.54 = 0.84 * W`):** Wavefront reaches miter bend in ~160 (Low), ~310 (Med), ~460 (High) steps and exits the top opening at `y = 0.86` by ~430 (Low), ~860 (Med), ~1,290 (High) steps.
- **Shared physics test:** Exercises tangential-E PEC boundaries (`PT-P04`) and open-end PML absorption (`PT-E02`).

### E4. Corner Reflector (`corner_reflector`)
- **Geometry:** Two orthogonal 3-cell-thick PEC mirrors meeting at a 90-degree vertex at `(0.76, 0.76)`:
  - Vertical mirror along `x = 0.76`, `y in [0.36, 0.76]`.
  - Horizontal mirror along `y = 0.76`, `x in [0.36, 0.76]`.
- **Initial fields:** Vacuum (`eps_r = 1.0`, `mu_r = 1.0`) outside PEC mirrors.
- **Sources:** Single point source at `(0.48, 0.44)` emitting a repeating modulated Gaussian pulse (center period `T = 28` steps, `lambda = 14` cells, pulse width `sigma_t = 18` steps, initial peak at `n0 = 40`, per-tier repetition interval longer than return plus pulse width: `560` steps Low, `1,000` steps Med, `1,440` steps High so each retro-reflected echo clears cleanly before the next pulse).
- **Parameters:** `dt = 0.50`, `eps_r = 1.0`, `S = 0.50` (valid).
- **Tier arrival estimates (round-trip `~0.85 * W`):** Pulse strikes both mirrors by ~220 (Low), ~440 (Med), ~660 (High) steps and double-bounced retro-reflection returns across the source by ~440 (Low), ~880 (Med), ~1,320 (High) steps.
- **Shared physics test:** Exercises broadband pulse absorption (`PT-E02`), lossless propagation (`PT-E03`), and PEC corner reflections.

### E5. Phased Array (`phased_array`)
- **Geometry:** Open vacuum interior (no internal PEC or dielectric structures; 24-cell PML on all four edges).
- **Initial fields:** Vacuum (`eps_r = 1.0`, `mu_r = 1.0`).
- **Sources:** 4 point sources (stable IDs `0, 1, 2, 3`; configurable `2..=4` via `SetPhasedArray`) arranged vertically along `x = 0.28`, spaced at half-wavelength `d_src = lambda / 2 = 20` cells (`dy_norm = 20.0 / H`):
  - Source 0: `(0.28, 0.50 - 1.5 * dy_norm)`, phase `phi_0 = 0.0` rad.
  - Source 1: `(0.28, 0.50 - 0.5 * dy_norm)`, phase `phi_1 = -1.0745` rad (`-61.6 deg`).
  - Source 2: `(0.28, 0.50 + 0.5 * dy_norm)`, phase `phi_2 = -2.1490` rad (`-123.1 deg`).
  - Source 3: `(0.28, 0.50 + 1.5 * dy_norm)`, phase `phi_3 = -3.2235` rad (`-184.7 deg`).
  - All sources use continuous sine wave, period `T = 80` steps (`lambda = 40` cells), linear ramp over 3 periods (`240` steps), amplitude `1.0`.
- **Parameters:** `dt = 0.50`, `eps_r = 1.0`, `S = 0.50` (valid). For the solver's outgoing-wave convention, `d_src = lambda / 2` and phase step `delta_phi = -pi * sin(20 deg)` steer the main lobe at `theta = arcsin(-delta_phi / pi) = 20 deg` above horizontal.
- **Tier arrival estimates (beam crosses `0.65 * W` to right PML):** Steered main lobe and nulls establish across the right half by ~500 (Low), ~700 (Med), ~900 (High) steps (~2.9 s at Med with 4x speed).
- **Shared physics test:** Multi-source superposition and PML absorption across oblique angles (`PT-E02`, `PT-E03`).
