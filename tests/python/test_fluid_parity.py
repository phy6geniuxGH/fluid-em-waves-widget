"""Rust stage snapshots against an independent 64-bit NumPy reference."""

import numpy as np
import pytest

import fewpy
from fewpy import _core
from fewpy.ref_fluid import Field, Fluid


def compare(actual: Field, expected: Field, k: int, label: str) -> None:
    assert actual.shape == expected.shape
    assert np.isfinite(actual).all() and np.isfinite(expected).all()
    tolerance = k * 2.0**-23 * (1 + np.abs(expected))
    error = np.abs(actual.astype(np.float64) - expected)
    worst = np.unravel_index(np.argmax(error / tolerance), error.shape)
    print(f"{fewpy.core_path()} {label} measured max error {error.max()} worst cell {worst}")
    assert np.all(error <= tolerance), (label, worst, error[worst], tolerance[worst])


def pattern(width: int = 32, height: int = 24) -> np.ndarray:
    y, x = np.indices((height, width))
    return (np.sin(2 * np.pi * x / 32) * np.cos(2 * np.pi * y / 24)).astype(np.float32)


def test_pt_p01_periodic_advection() -> None:
    p = pattern()
    u, v = np.full_like(p, 1.25), np.full_like(p, -0.75)
    rust = _core._FluidStage(32, 24, periodic=True)
    rust.set_fields(u, v, p)
    sim = Fluid(32, 24, periodic=True)
    sim.u[:], sim.v[:], sim.dye[:] = u, v, p
    sim.advect_dye()
    rust.advect_dye()
    compare(rust.snapshot("dye"), sim.dye, 64, "PT-P01 dye")


@pytest.mark.parametrize("obstacle", [False, True])
@pytest.mark.parametrize("width,height,sweeps", [(32, 24, 32), (160, 137, 100)])
def test_pt_p02_projection(obstacle: bool, width: int, height: int, sweeps: int) -> None:
    p = pattern(width, height)
    mask = np.zeros_like(p, dtype=np.uint8)
    if obstacle:
        mask[5 : height - 6, 13:16] = 1
    rust = _core._FluidStage(width, height)
    rust.set_obstacles(mask)
    rust.set_fields(p, np.zeros_like(p), np.zeros_like(p))
    sim = Fluid(width, height, solid=mask.astype(bool))
    sim.u[:] = p
    sim.project(sweeps)
    rust.project(sweeps)
    q = rust.snapshot("pressure").astype(np.float64)
    compare(q - q.mean(), sim.q - sim.q.mean(), 256, "PT-P02 pressure")
    for name, expected in (("u", sim.u), ("v", sim.v), ("divergence", sim.divergence())):
        compare(rust.snapshot(name), expected, 256, f"PT-P02 {name}")


def test_rejects_bad_shape_or_nonfinite_fields() -> None:
    with pytest.raises(ValueError):
        _core._FluidStage(2049, 1)
    rust = _core._FluidStage(32, 24)
    p = pattern()
    with pytest.raises(ValueError):
        rust.set_fields(p, p.T.copy(), p)
    with pytest.raises(ValueError):
        rust.set_fields(p, p, np.full_like(p, np.nan))
    assert not rust.snapshot("u").any()
