"""PT-E05 diffraction acceptance. Run explicitly with pytest -m slow."""

import numpy as np
import pytest
from fewpy._core import FdtdStage

from fewpy import ref_fdtd as ref


@pytest.mark.slow
def test_pt_e05_double_slit() -> None:
    pec = np.zeros((512, 768), dtype=bool)
    pec[80] = True
    for x in (336, 432):
        pec[80, x - 2 : x + 3] = False
    sim = ref.Fdtd(768, 512, absorb_x=True, absorb_y=True, pec=pec)
    source = ref.Source(slice(24, -24), 48, 24, ramp=192)
    rust = FdtdStage(
        768, 512, absorb_x=True, absorb_y=True, pec=pec.astype(np.uint8).ravel().tolist()
    )
    rust.add_line_source(24, 48, 743, 48, 1 / 12, 1.0, 192, None, 0.0)
    intensity = np.zeros(768)
    rust_intensity = np.zeros(768)
    for n in range(1440 + 480):
        sim.step((source,))
        rust.step()
        if n >= 1440:
            intensity += sim.ez[464] ** 2 / 480
            rust_intensity += np.asarray(rust.row("ez", 464)) ** 2 / 480

    def peak(lo: int, hi: int) -> float:
        i = lo + int(np.argmax(intensity[lo : hi + 1]))
        a, b, c = intensity[i - 1 : i + 2]
        assert a < b > c
        return i + 0.5 * (a - c) / (a - 2 * b + c)

    center = peak(372, 396)
    mid = round(center)
    left, right = peak(mid - 64, mid - 32), peak(mid + 32, mid + 64)
    spacing = np.array([center - left, right - center])
    print(f"{ref.__file__} PT-E05 measured spacing {spacing}, target 48 cells")
    rust_center = peak_for(rust_intensity, 372, 396)
    rust_mid = round(rust_center)
    rust_left = peak_for(rust_intensity, rust_mid - 64, rust_mid - 32)
    rust_right = peak_for(rust_intensity, rust_mid + 32, rust_mid + 64)
    rust_spacing = np.array([rust_center - rust_left, rust_right - rust_center])
    print(f"{ref.__file__} Rust PT-E05 measured spacing {rust_spacing}, target 48 cells")
    for side in (round(left), round(right)):
        lo, hi = sorted([side, mid])
        assert intensity[lo:hi].min() < 0.5 * min(intensity[lo], intensity[hi])
    np.testing.assert_allclose(spacing, 12 * 384 / 96, rtol=0.05)
    np.testing.assert_allclose(rust_spacing, 12 * 384 / 96, rtol=0.05)
    np.testing.assert_allclose(rust_spacing, spacing, rtol=1e-4)
    for side in (round(rust_left), round(rust_right)):
        lo, hi = sorted([side, rust_mid])
        assert rust_intensity[lo:hi].min() < 0.5 * min(rust_intensity[lo], rust_intensity[hi])


def peak_for(intensity: np.ndarray, lo: int, hi: int) -> float:
    i = lo + int(np.argmax(intensity[lo : hi + 1]))
    a, b, c = intensity[i - 1 : i + 2]
    assert a < b > c
    return i + 0.5 * (a - c) / (a - 2 * b + c)
