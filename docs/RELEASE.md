# Release measurements

a0007-release targets from AGENTS.md. Every number is measured unless marked assumed.

Build: `cargo build --release -p few_app` (opt-level 3, fat LTO, 1 codegen unit, strip, panic abort, static C runtime via `.cargo/config.toml`), app v0.1.0.0 (tag candidate), Windows 11 Pro, Ryzen 9 7945HX (32 logical cores). Settings were redirected with `FEW_CONFIG_DIR` so the measurements never touched a user config.

| Target | Limit | Result | How |
|---|---|---|---|
| Exe size | < 15 MB | 5.89 MB (5,889,536 bytes), measured | `target/release/fluid_em_waves_widget.exe` |
| Start (first launch to window handle) | < 1 s | 229 ms first launch after build; 29 to 32 ms warm (4 runs), measured | Launch to main window handle, 5 ms poll; not a cold disk cache and not first rendered frame |
| RAM | < 120 MB | 84.0 MB fluid, 92.7 MB EM working set; peak 93.9 MB, measured | Working set 15 s after launch, Medium tier |
| Idle CPU, paused and visible | < 2% | 0.00% fluid, 0.00% EM, measured | Process CPU over 10 s after `Space` |
| Idle CPU, minimized | < 2% | 0.00%, measured | Process CPU over 10 s after minimize |
| CPU while running (reference) | none | 3.2% to 4.2% of machine (101% to 135% of one core), measured | Process CPU over 10 s, focused, launched with `--mode fluid` and `--mode em` (fresh settings, no preset loaded) |
| Runtime DLLs | system only | No `VCRUNTIME140.dll` or `api-ms-win-crt-*` imports, measured | DLL names in the exe |

Frame-time and solver numbers live in `docs/BENCH.md` (`uv run fewpy-bench`, b0008).

## Clean-machine launch

Francis launched the published v0.1.0.0 exe on a second laptop without developer tools; it opened normally. The published release `FluidEMWaves-Windows.exe` (5,889,536 bytes) imports only Windows system DLLs, no `VCRUNTIME140.dll`, measured with `dumpbin /dependents`. Remaining runtime needs are Windows system DLLs and an OpenGL 2.0 or newer driver (eframe glow); a virtual machine with only the Microsoft GDI OpenGL 1.1 fallback will not open the window (assumed from the CI finding that windows-latest runners lack GL 2).

## Release workflow

`.github/workflows/release.yml` builds Windows, macOS and Linux binaries on a `v*` tag push and attaches them to the GitHub release. The v0.1.0.0 tag push ran it successfully and published all three binaries, measured. The workflow's Windows build step matches the local build above, including `.cargo/config.toml`. The CI workflow sets `RUSTFLAGS`, which overrides the Cargo target rustflags, so any future Windows artifact check in CI must use the release flags and inspect the exe imports.
