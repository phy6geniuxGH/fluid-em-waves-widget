# fluid_em_waves_widget

A small desktop widget that simulates 2D fluid flow and 2D electromagnetic (EM) waves in real time. Drag, click, scroll and tap to stir the fluid, place wave sources and paint obstacles.

Status: v0.0.1.0, walking skeleton. The window shows a Rust-generated test pattern.

## Layout

| Path | What |
|---|---|
| `crates/few_core` | Solvers. No UI dependencies |
| `crates/few_app` | Desktop window (eframe/egui) |
| `crates/few_py` | PyO3 bindings, exposed as `fewpy._core` |
| `python/fewpy` | Python package: NumPy reference solvers, benchmarks |
| `tests/python` | Python tests |

## Run

```sh
cargo run -p few_app --release
```

`--frames N` renders N frames and exits (smoke test).

## Python

```sh
uv sync            # builds the Rust extension with maturin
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

Everything runs locally. The app makes no network calls and sends no telemetry.
