"""Independent acceptance measurements from docs/PHYSICS_TESTS.md."""

import numpy as np
import pytest

from fewpy import ref_fdtd as ref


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


def test_pt_e02_reflection() -> None:
    def trace(w: int) -> ref.Field:
        sim = ref.Fdtd(w, 8, absorb_x=True)
        source = ref.Source(80, slice(None), 48, center=100, width=24)
        signal = np.empty(921)
        for n in range(921):
            sim.step((source,))
            signal[n] = sim.ez[:, 160].mean()
        return signal

    near, far = trace(320), trace(640)
    incident = np.abs(far[180:341]).max()
    returned = np.abs((near - far)[720:921]).max()
    assert incident > 1e-3
    db = 20 * np.log10(returned / incident) if returned else -np.inf
    print(f"{ref.__file__} PT-E02 measured {db} decibels, target below -40")
    assert db < -40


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


@pytest.mark.parametrize("minimum", [1.0, 0.25])
def test_pt_e04_fastest_cell(minimum: float) -> None:
    eps = np.ones((32, 32))
    eps[12, 19] = minimum
    limit = np.sqrt(minimum) / np.sqrt(2)
    for dt in [limit, 0.99 * limit]:
        ref.Fdtd(32, 32, eps=eps, dt=dt)
    for dt in [1.001 * limit, 0, -1, np.nan, np.inf, -np.inf]:
        with pytest.raises(ValueError, match="Courant"):
            ref.Fdtd(32, 32, eps=eps, dt=dt)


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


@pytest.mark.parametrize("bad", [0.0, -1.0, np.inf, np.nan])
def test_bad_material(bad: float) -> None:
    with pytest.raises(ValueError):
        ref.Fdtd(32, 32, eps=bad)
    with pytest.raises(ValueError):
        ref.Fdtd(32, 32, mu=bad)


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
