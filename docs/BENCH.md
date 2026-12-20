# Desktop frame benchmark

Run `uv run fewpy-bench` in the source checkout. Cargo builds the release
example in `bench/frames.rs`. The command prints the executable path and
central processing unit (CPU) model. No window or user settings are needed.

Target at normal speed is a 95th percentile frame time of 16.67 milliseconds
or less for 60 frames per second. The 4x stress test runs four solver ticks
per frame. Both use the desktop clock with synthetic 1/60 second intervals,
30 warmup frames and 200 measured frames per case. The medium presets are
Von Karman and double slit (finite-difference time-domain, FDTD).

Each cell reports measured median / nearest-rank 95th percentile in
milliseconds. Solver covers all ticks in a frame. Colormap includes field
scaling and overlays. Upload covers pixel conversion and egui texture
submission. Frame measures elapsed time from the start of the simulation
driver through submission, independently of the stage percentiles.
It excludes window layout, graphics hardware execution and presentation.

## Baseline

Measured on Windows, AMD Ryzen 9 7945HX with Radeon Graphics, release
`target/release/examples/frames.exe`, v0.0.11.0 solver at `4a3971d`.

| Mode | Speed | Solver | Colormap | Upload | Frame |
|---|---|---|---|---|---|
| Fluid 256x256 | 1x | 6.790 / 8.602 | 0.498 / 0.690 | 0.054 / 0.072 | 7.290 / 9.047 |
| FDTD 512x512 | 1x | 0.909 / 1.788 | 3.107 / 4.311 | 0.326 / 0.620 | 4.503 / 6.016 |
| Fluid 256x256 | 4x | 26.262 / 30.576 | 0.424 / 0.611 | 0.048 / 0.065 | 26.830 / 31.081 |
| FDTD 512x512 | 4x | 3.082 / 4.009 | 2.370 / 3.234 | 0.263 / 0.476 | 5.802 / 6.816 |

## Optimized fluid solver

Measured on the same machine and release path, v0.0.12.0. The table shows
the first of three consecutive runs. The slowest measured 4x fluid frame
95th percentile fell from 31.081 milliseconds in the baseline run to
15.819 milliseconds across these runs. Background load was uncontrolled.

| Mode | Speed | Solver | Colormap | Upload | Frame |
|---|---|---|---|---|---|
| Fluid 256x256 | 1x | 2.497 / 3.146 | 0.325 / 0.444 | 0.046 / 0.099 | 2.885 / 3.548 |
| FDTD 512x512 | 1x | 0.739 / 1.233 | 2.688 / 3.190 | 0.294 / 0.356 | 3.786 / 4.468 |
| Fluid 256x256 | 4x | 13.396 / 15.244 | 0.418 / 0.561 | 0.060 / 0.108 | 13.905 / 15.819 |
| FDTD 512x512 | 4x | 2.786 / 3.813 | 3.127 / 3.361 | 0.322 / 0.372 | 6.234 / 7.287 |

Measured frame 95th percentiles in milliseconds across all three runs

| Mode | Speed | Run 1 | Run 2 | Run 3 |
|---|---|---|---|---|
| Fluid 256x256 | 1x | 3.548 | 3.966 | 3.170 |
| FDTD 512x512 | 1x | 4.468 | 5.941 | 4.209 |
| Fluid 256x256 | 4x | 15.819 | 11.954 | 11.461 |
| FDTD 512x512 | 4x | 7.287 | 6.922 | 6.511 |

An isolated release profile of the baseline fluid solver with eight workers
measured median times of 2.400 milliseconds for projection plus speed and
2.132 milliseconds for velocity transport plus confinement on a 256x256
obstacle grid. The optimized solver advances five red-black sweeps per
synchronization using overlapping row bands. It retains all 100 sweeps,
reuses scratch storage and skips boundary checks for interior samples.
The serial comparison checks pressure, both velocity components, speed
and dye bit for bit. The NumPy tests also exercise the parallel projection
on a 160x137 grid with and without an obstacle.

## Tag candidate v0.1.0.0

Measured on the same machine, release `target/release/examples/frames.exe` built from the v0.1.0.0 candidate (static C runtime, per-source activation, preset-relative fluid time). First of three consecutive runs; background load uncontrolled.

| Mode | Speed | Solver | Colormap | Upload | Frame |
|---|---|---|---|---|---|
| Fluid 256x256 | 1x | 2.354 / 2.799 | 0.321 / 0.469 | 0.035 / 0.050 | 2.729 / 3.149 |
| FDTD 512x512 | 1x | 0.789 / 1.244 | 1.950 / 2.195 | 0.234 / 0.283 | 3.016 / 3.493 |
| Fluid 256x256 | 4x | 8.813 / 9.474 | 0.333 / 0.554 | 0.047 / 0.065 | 9.220 / 9.902 |
| FDTD 512x512 | 4x | 2.583 / 3.509 | 1.990 / 2.289 | 0.227 / 0.331 | 4.878 / 5.804 |

Measured frame 95th percentiles in milliseconds across all three runs

| Mode | Speed | Run 1 | Run 2 | Run 3 |
|---|---|---|---|---|
| Fluid 256x256 | 1x | 3.149 | 2.788 | 3.068 |
| FDTD 512x512 | 1x | 3.493 | 4.188 | 3.737 |
| Fluid 256x256 | 4x | 9.902 | 9.931 | 9.932 |
| FDTD 512x512 | 4x | 5.804 | 5.923 | 6.254 |
