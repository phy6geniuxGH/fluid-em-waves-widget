"""Reference acceptance tests from docs/PHYSICS_TESTS.md."""

import numpy as np
import pytest

from fewpy import ref_fluid as ref


def divergence_stats(sim: ref.Fluid) -> tuple[float, float]:
    div = sim.divergence()[~sim.solid]
    return float(np.sqrt(np.mean(div**2))), float(np.max(np.abs(div)))


def test_pt_f01_periodic_projection() -> None:
    sim = ref.Fluid(64, 64, periodic=True)
    sim.u[:] = np.sin(np.pi * sim.x / 4)
    before, _ = divergence_stats(sim)
    sim.project()
    after, _ = divergence_stats(sim)
    print(f"{ref.__file__} PT-F01 measured divergence {before=} {after=}")
    assert before > 0.5
    assert after <= 1e-3


@pytest.mark.slow
def test_pt_f02_max_brush() -> None:
    sim = ref.Fluid(32, 32, strength=0.2)
    state = 42

    def coordinate() -> int:
        nonlocal state
        state = (1664525 * state + 1013904223) % 2**32
        return state >> 27

    speed = ref.MAX_SPEED
    directions = [(speed, 0), (0, speed), (-speed, 0), (0, -speed)]
    print(f"{ref.__file__} PT-F02 assumed {speed=} radius={ref.MAX_RADIUS} dye={ref.MAX_DYE}")
    for step in range(10_000):
        sim.brush(coordinate(), coordinate(), *directions[step % 4], ref.MAX_RADIUS, ref.MAX_DYE)
        sim.step()
        for field in (sim.u, sim.v, sim.dye, sim.q):
            assert np.isfinite(field).all(), step


def test_pt_f03_impermeable_wall() -> None:
    wall = np.zeros((48, 64), dtype=bool)
    wall[:, 32] = True
    sim = ref.Fluid(64, 48, solid=wall)
    sim.dye[:, :32] = 1
    for _ in range(100):
        sim.u[:, 30:32] = 2
        sim.step()
        assert not np.any(sim.u[~sim.west])
        assert not np.any(sim.v[~sim.south])
        assert np.max(np.abs(sim.dye[:, 33:])) <= 1e-6
    assert sim.dye[:, :32].max() > 0.9


@pytest.mark.slow
def test_pt_f04_cylinder_projection() -> None:
    y, x = np.indices((256, 256))
    solid = (x - 64) ** 2 + (y - 128) ** 2 <= 16**2
    sim = ref.Fluid(256, 256, strength=0.2, solid=solid)
    sim.u[:] = np.sin(np.pi * x / 16) + 2 * np.exp(-((x - 104) ** 2 + (y - 127.5) ** 2) / 128)
    sim.v[:] = np.sin(np.pi * y / 16)
    sim.dye[:] = np.exp(-((x - 103.5) ** 2 + (y - 127.5) ** 2) / 128)
    sim.advect_velocity()
    sim.confine()
    initial, peak = divergence_stats(sim)
    sim.project()
    final, maximum = divergence_stats(sim)
    sim.advect_dye()
    print(f"{ref.__file__} PT-F04 measured {initial=} {peak=} {final=} {maximum=}")
    assert ref.SWEEPS == 100
    assert 0.19 <= initial <= 0.21
    assert 1.30 <= peak <= 1.40
    assert final <= min(0.042, 0.21 * initial)
    assert maximum <= min(0.20, 0.15 * peak)


def test_periodic_dye_translation() -> None:
    sim = ref.Fluid(32, 24, periodic=True)
    sim.u[:] = 1.25
    sim.v[:] = -0.75
    p = np.sin(2 * np.pi * sim.x / 32) * np.cos(2 * np.pi * sim.y / 24)
    sim.dye[:] = p
    sim.advect_dye()
    shifted = 0.875 * p + 0.125 * np.roll(p, 1, 1)
    np.testing.assert_allclose(
        sim.dye, 0.925 * shifted + 0.075 * np.roll(shifted, -1, 0), atol=1e-14
    )


def test_fast_backtrace_cannot_jump_a_wall() -> None:
    wall = np.zeros((8, 12), dtype=bool)
    wall[:, 5] = True
    sim = ref.Fluid(12, 8, solid=wall, dt=1.0)
    sim.u[:] = 8
    sim.clamp_faces()
    sim.dye[:, :5] = 1
    sim.advect_dye()
    assert not np.any(sim.dye[:, 5:])


def test_isolated_cell() -> None:
    solid = np.ones((3, 3), dtype=bool)
    solid[1, 1] = False
    sim = ref.Fluid(3, 3, solid=solid)
    sim.brush(1, 1, 20.0, 10.0, 5, 2.0)
    sim.step()
    assert sim.dye[1, 1] == 1
    assert not np.any(sim.q)


@pytest.mark.parametrize("width,height", [(0, 32), (32, 2049), (3, 4)])
def test_invalid_periodic_grid(width: int, height: int) -> None:
    with pytest.raises(ValueError):
        ref.Fluid(width, height, periodic=True)
