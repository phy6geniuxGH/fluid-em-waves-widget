# MVP report: v0.1.0.0

Final report for a0008-mvp. Numbers come from `docs/RELEASE.md` and `docs/BENCH.md`, measured on the v0.1.0.0 tag candidate release build, Windows 11 Pro, Ryzen 9 7945HX.

Final Codex review of develop (89402ab) found 1 High (late-placed pulse sources radiated nothing) and 3 Medium (fluid preset time after reset, double-layer opacity, extra screenshot steps). All four were fixed with tests and re-reviewed: b0021 (v0.0.14.0) and a0009 (v0.0.15.0). No High or Medium finding is open.

## Targets

| Target | Limit | Result |
|---|---|---|
| Fluid 256x256 frame, 95th percentile | <= 16.67 ms | 3.1 ms at 1x, 9.9 ms at 4x (worst of 3 runs), measured |
| FDTD 512x512 frame, 95th percentile | <= 16.67 ms | 4.2 ms at 1x, 6.3 ms at 4x (worst of 3 runs), measured |
| Idle CPU | < 2% | 0.00% paused and visible, 0.00% minimized, measured |
| RAM | < 120 MB | 93.9 MB peak working set, measured |
| Exe size | < 15 MB | 5.89 MB, measured |
| Start | < 1 s | 229 ms first launch to window handle, measured (not a cold disk cache) |
| cargo check, clippy, fmt, ruff | zero warnings | clean, measured |
| Release exe on a clean Windows machine | launches | not verified on a clean host; the published `FluidEMWaves-Windows.exe` imports only Windows system DLLs, measured |
| CI green | green | green on main and develop, Windows and Linux (run 50569251126), measured |
| Release workflow | binaries published | v0.1.0.0 release has Windows, macOS and Linux binaries (run 50567503254), measured |

Frame times exclude window layout, GPU execution and presentation.

## Decisions made without asking Francis

| Area | Decision | Why |
|---|---|---|
| License | MIT | Assumed at bootstrap; no license was specified |
| Grids | Flat row-major `Vec<f32>`, no `ndarray` (FEW-10) | One layout shared by solver, colormap and Python snapshots |
| Fluid pressure | Red-black Gauss-Seidel, 100 sweeps, rayon row bands; later five sweeps per synchronization in overlapping bands | Spike b0002 and b0009 measurements; bit-exact against the serial solver |
| Fluid boundaries | x-periodic channel for inlet and outlet presets | Balanced inflow and outflow kept the von Karman wake stable |
| FDTD edges | Split-field PML (perfectly matched layer) | Matches the NumPy reference used for parity tests |
| Ez display | Signed square-root scaling, display only | Double-slit fringes were invisible next to the source band; solver fields unchanged |
| Presets | Phased array 4 emitters at half-wavelength spacing (spec said 3); lid speed 2.2 to 4.0; double-slit source narrowed to the aperture span | Visible 20-degree beam, visible cavity circulation, readable fringes; physics tests updated |
| Captures | `--frames N` advances exactly one step per frame; `FEW_CONFIG_DIR` isolates settings | Machine-independent screenshots and smoke runs that never touch the user config |
| Media | Uncompressed PNG writer (stored zlib blocks); GIFs encoded with FFmpeg from PATH | No new dependency; 13.22 MB of media in `docs/media` (10.89 MB PNG, 2.33 MB GIF), measured |
| CI smoke | Linux only under Xvfb with Mesa software GL; Windows smoke skipped | windows-latest runners offer only GDI OpenGL 1.1 (assumed, not verified on a runner) |
| Windows build | Static C runtime via `.cargo/config.toml` | The exe imported VCRUNTIME140.dll (measured); a clean Windows install may lack it (assumed) |
| Icon | Window and taskbar reuse the procedural tray ring; no Explorer file icon | A file icon needs a resource-compiler build dependency |
| Benchmark | `uv run fewpy-bench` runs a Cargo release example (`bench/frames.rs`) | Times the real desktop frame path without a window; needs the Rust toolchain |
| Tray | System tray on Windows only; on macOS and Linux closing the window exits (FEW-19, README) | Platform decision FEW-19; Windows is the tested target |
| Merging | Local squash merges into develop while CI never ran | Local fmt, clippy, cargo test, pytest and native smoke stood in for CI |
| CI fix | Added `libxkbcommon-x11-0` to the Linux CI packages without a Codex review (a0010) | The first CI run failed only on the Xvfb smoke (library missing on the runner); one-line CI change, green on both OSes before merge |

Decisions Francis made himself (not listed above): the FEW-14 dependencies, reassigning the Gemini queue to Codex, local rebases, pushing develop after each merge, and phase starts.

## Open items

| Severity | Item |
|---|---|
| Blocker for "done" | Clean-machine launch untested: run the released exe on a Windows PC without developer tools (unsigned, so SmartScreen warns, assumed) |
| Low | PNG media uncompressed; inlet phase uses `step % 40000`; FDTD `hmag` recomputed every step |