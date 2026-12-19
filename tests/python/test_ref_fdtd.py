"""Independent acceptance measurements from docs/PHYSICS_TESTS.md."""

import numpy as np
import pytest
from fewpy._core import FdtdStage

from fewpy import ref_fdtd as ref


def assert_f32_parity(actual: np.ndarray, expected: np.ndarray, ulps: int) -> None:
    error = np.abs(actual.astype(np.float64) - expected)
    tolerance = ulps * 2**-23 * (1 + np.abs(expected))
    assert np.all(error <= tolerance), (
        f"worst absolute error {error.max()} exceeds {tolerance.max()}"
    )


@pytest.mark.parametrize("eps,mu", [(1.0, 1.0), (4.0, 1.0), (1.0, 2.0)])
def test_pt_e01_phase_speed(eps: float, mu: float) -> None:
    sim = ref.Fdtd(256, 8, eps=eps, mu=mu)
    mode = np.cos(2 * np.pi * np.arange(256) / 32)
    sim.set_ez(np.tile(mode, (8, 1)))
    expected = 1 / np.sqrt(eps * mu)
    previous = np.mean(sim.ez * mode)
    crossings = []
    for n in range(round(8 * 32 / (sim.dt * expected))):
        sim.step()
        current = np.mean(sim.ez * mode)
        if previous > 0 >= current:
            crossings.append(n + previous / (previous - current))
        previous = current
    assert len(crossings) >= 7
    speed = 32 / (sim.dt * np.mean(np.diff(crossings)))
    print(f"{ref.__file__} PT-E01 measured {speed=} target {expected=}")
    assert abs(speed / expected - 1) <= 0.02
    rust_crossings = []
    # The independent Rust pass uses the same predicted duration and crossing interpolation.
    rust = FdtdStage(256, 8, eps=np.full(256 * 8, eps, dtype=np.float32).tolist(), mu=mu)
    rust.set_ez(np.tile(mode, (8, 1)).astype(np.float32).ravel().tolist())
    previous = np.mean(rust.snapshot("ez") * mode)
    for n in range(round(8 * 32 / (sim.dt * expected))):
        rust.step()
        current = np.mean(rust.snapshot("ez") * mode)
        if previous > 0 >= current:
            rust_crossings.append(n + previous / (previous - current))
        previous = current
    rust_speed = 32 / (sim.dt * np.mean(np.diff(rust_crossings)))
    print(f"{ref.__file__} Rust PT-E01 measured {rust_speed=} target {expected=}")
    assert abs(rust_speed / expected - 1) <= 0.02


def test_pt_e02_reflection() -> None:
    def trace(w: int, rust: bool = False) -> ref.Field:
        sim = ref.Fdtd(w, 8, absorb_x=True)
        source = ref.Source(80, slice(None), 48, center=100, width=24)
        core = FdtdStage(w, 8, absorb_x=True) if rust else None
        if core is not None:
            core.add_line_source(80, 0, 80, 7, 1 / 24, 1.0, 0, 24.0, 100.0)
        signal = np.empty(921)
        for n in range(921):
            sim.step((source,))
            if core is None:
                signal[n] = sim.ez[:, 160].mean()
            else:
                core.step()
                signal[n] = core.sample("ez", 160, 4)
        return signal

    near, far = trace(320), trace(640)
    rust_near, rust_far = trace(320, True), trace(640, True)
    assert_f32_parity(rust_near, near, 128)
    assert_f32_parity(rust_far, far, 128)
    incident = np.abs(far[180:341]).max()
    returned = np.abs((near - far)[720:921]).max()
    assert incident > 1e-3
    db = 20 * np.log10(returned / incident) if returned else -np.inf
    print(f"{ref.__file__} PT-E02 measured {db} decibels, target below -40")
    assert db < -40
    rust_db = 20 * np.log10(
        np.abs((rust_near - rust_far)[720:921]).max() / np.abs(rust_far[180:341]).max()
    )
    print(f"{ref.__file__} Rust PT-E02 measured {rust_db} decibels")
    assert rust_db < -40


def energy(sim: ref.Fdtd, hx_old: ref.Field, hy_old: ref.Field) -> float:
    return float(0.5 * np.sum(sim.eps * sim.ez**2 + sim.mu * (hx_old * sim.hx + hy_old * sim.hy)))


def test_pt_e03_lossless_energy() -> None:
    sim = ref.Fdtd(96, 96)
    y, x = np.indices(sim.ez.shape)
    sim.set_ez(np.exp(-((x - 48) ** 2 + (y - 48) ** 2) / 72))
    values = np.empty(2001)
    for n in range(2001):
        hx, hy = sim.hx.copy(), sim.hy.copy()
        sim.advance_h()
        values[n] = energy(sim, hx, hy)
        if n < 2000:
            sim.advance_e()
    assert values[0] > 0
    drift = np.abs(values / values[0] - 1).max()
    print(f"{ref.__file__} PT-E03 measured {drift=}")
    assert drift <= 1e-4
    rust = FdtdStage(96, 96)
    rust.set_ez(np.exp(-((x - 48) ** 2 + (y - 48) ** 2) / 72).astype(np.float32).ravel().tolist())
    rust_values = np.empty(2001)
    for n in range(2001):
        hx, hy = rust.snapshot("hx").copy(), rust.snapshot("hy").copy()
        rust.advance_h()
        rust_values[n] = 0.5 * np.sum(
            rust.snapshot("ez") ** 2 + hx * rust.snapshot("hx") + hy * rust.snapshot("hy")
        )
        if n < 2000:
            rust.advance_e()
    rust_drift = np.abs(rust_values / rust_values[0] - 1).max()
    print(f"{ref.__file__} Rust PT-E03 measured {rust_drift=}")
    assert rust_drift <= 1e-4


@pytest.mark.parametrize("minimum", [1.0, 0.25])
def test_pt_e04_fastest_cell(minimum: float) -> None:
    eps = np.ones((32, 32))
    eps[12, 19] = minimum
    limit = np.sqrt(minimum) / np.sqrt(2)
    for dt in [limit, 0.99 * limit]:
        ref.Fdtd(32, 32, eps=eps, dt=dt)
        FdtdStage(32, 32, dt=dt, eps=eps.astype(np.float32).ravel().tolist())
    for dt in [1.001 * limit, 0, -1, np.nan, np.inf, -np.inf]:
        with pytest.raises(ValueError, match="Courant"):
            ref.Fdtd(32, 32, eps=eps, dt=dt)
        with pytest.raises(ValueError):
            FdtdStage(32, 32, dt=dt, eps=eps.astype(np.float32).ravel().tolist())


def test_pt_e06_heterogeneous_decay() -> None:
    y, x = np.indices((128, 128))
    eps = np.where((x - 74) ** 2 + (y - 64) ** 2 <= 100, 4.0, 1.0)
    pec = (x >= 88) & (x <= 90) & (y >= 44) & (y <= 84)
    sim = ref.Fdtd(128, 128, absorb_x=True, absorb_y=True, eps=eps, pec=pec)
    r2 = (x - 48) ** 2 + (y - 64) ** 2
    sim.set_ez(np.where(r2 <= 400, np.exp(-r2 / 50), 0.0))

    # Analytic loss rates independent of the solver coefficients.
    def rate(distance: ref.Field) -> ref.Field:
        depth = np.maximum(0, np.maximum(24 - distance, distance - 103))
        return -4 * np.log(1e-6) * (depth / 24) ** 3 / 48

    ax, ay = rate(x), rate(y)
    ahx, ahy = rate(y + 0.5), rate(x + 0.5)
    hx_prev, hy_prev = sim.hx.copy(), sim.hy.copy()
    sim.advance_h()
    u0 = energy(sim, hx_prev, hy_prev)
    assert u0 > 0
    last_u = last_balance = u0
    work = drift = largest_gain = 0.0
    for _ in range(3000):
        ex, ey = sim.ezx.copy(), sim.ezy.copy()
        hx, hy = sim.hx.copy(), sim.hy.copy()
        sim.advance_e()
        assert not np.any(sim.ez[sim.pec])
        sim.advance_h()
        u = energy(sim, hx, hy)
        ex_bar = (ex + sim.ezx) / 2
        ey_bar = (ey + sim.ezy) / 2
        electric = eps * (ex_bar + ey_bar) * (ax * ex_bar + ay * ey_bar)
        magnetic = (
            ahx * hx * (hx_prev + 2 * hx + sim.hx) / 4 + ahy * hy * (hy_prev + 2 * hy + sim.hy) / 4
        )
        work += sim.dt * np.sum(electric + magnetic)
        balance = u + work
        assert balance <= last_balance * (1 + 1e-5)
        assert u <= u0 * (1 + 1e-5)
        drift = max(drift, abs(balance / u0 - 1))
        largest_gain = max(largest_gain, u - last_u)
        last_balance, last_u = balance, u
        hx_prev, hy_prev = hx, hy
    print(f"{ref.__file__} PT-E06 measured {drift=} {largest_gain=} remaining={last_u / u0}")
    assert drift <= 1e-4
    assert last_u < 0.1 * u0

    core = FdtdStage(
        128,
        128,
        absorb_x=True,
        absorb_y=True,
        eps=eps.astype(np.float32).ravel().tolist(),
        pec=pec.astype(np.uint8).ravel().tolist(),
    )
    core.set_ez(np.where(r2 <= 400, np.exp(-r2 / 50), 0.0).astype(np.float32).ravel().tolist())
    core.advance_h()
    for _ in range(3000):
        core.advance_e()
        core.advance_h()
    assert_f32_parity(core.snapshot("ez"), sim.ez, 512)
    print(f"{ref.__file__} PT-E06 Rust final field parity checked after 3000 steps")


@pytest.mark.parametrize("bad", [0.0, -1.0, np.inf, np.nan])
def test_bad_material(bad: float) -> None:
    with pytest.raises(ValueError):
        ref.Fdtd(32, 32, eps=bad)
    with pytest.raises(ValueError):
        ref.Fdtd(32, 32, mu=bad)


def test_pt_p03_yee_update_matches_rust() -> None:
    w, h = 32, 24
    y, x = np.indices((h, w))
    initial = (np.sin(2 * np.pi * x / w) * np.cos(2 * np.pi * y / h)).astype(np.float32)
    eps = np.full((h, w), 2.0, dtype=np.float32)
    rust = FdtdStage(w, h, eps=eps.ravel().tolist())
    rust.set_ez(initial.ravel().tolist())
    reference = ref.Fdtd(w, h, eps=eps)
    reference.set_ez(initial.astype(np.float64))

    rust.advance_h()
    reference.advance_h()
    assert_f32_parity(rust.snapshot("hx"), reference.hx, 32)
    assert_f32_parity(rust.snapshot("hy"), reference.hy, 32)
    rust.advance_e()
    reference.advance_e()
    assert_f32_parity(rust.snapshot("ez"), reference.ez, 32)


def test_pt_p04_split_pml_update_matches_rust() -> None:
    w, h = 64, 64
    y, x = np.indices((h, w))
    initial = (0.5 * np.sin(2 * np.pi * x / w) * np.cos(2 * np.pi * y / h)).astype(np.float32)
    eps = np.ones((h, w), dtype=np.float32)
    pec = np.zeros((h, w), dtype=np.uint8)
    pec[:, [0, -1]] = 1
    pec[[0, -1], :] = 1
    pec[29:32, 31:34] = 1
    initial[pec.astype(bool)] = 0
    rust = FdtdStage(
        w, h, eps=eps.ravel().tolist(), absorb_x=True, absorb_y=True, pec=pec.ravel().tolist()
    )
    rust.set_ez(initial.ravel().tolist())
    reference = ref.Fdtd(w, h, eps=eps, absorb_x=True, absorb_y=True, pec=pec.astype(bool))
    reference.set_ez(initial.astype(np.float64))

    rust.step()
    reference.step()
    for name in ("ezx", "ezy", "ez", "hx", "hy"):
        assert_f32_parity(rust.snapshot(name), getattr(reference, name), 64)


def test_invalid_source() -> None:
    with pytest.raises(ValueError):
        ref.Source(0, 0, 0)
    with pytest.raises(ValueError):
        ref.Source(0, 0, 24, width=-1)
    with pytest.raises(ValueError):
        ref.Source(0, 0, 24, phase=np.nan)


def test_invalid_grid_or_layer() -> None:
    with pytest.raises(ValueError):
        ref.Fdtd(2049, 1)
    with pytest.raises(ValueError):
        ref.Fdtd(48, 64, absorb_x=True)
    with pytest.raises(ValueError):
        ref.Fdtd(128, 64, eps=np.ones((64, 64)))
