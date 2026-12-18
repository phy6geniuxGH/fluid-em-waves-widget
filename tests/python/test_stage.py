import numpy as np
import pytest

import fewpy
from fewpy import _core


@pytest.mark.parametrize("w,h", [(0, 1), (1, 0), (2049, 1), (1, 2049), (2**63, 3)])
def test_size_rejected_before_allocation(w: int, h: int) -> None:
    with pytest.raises(ValueError, match="grid dimensions"):
        fewpy.test_pattern(w, h, 0)


def test_grid_limit_inclusive() -> None:
    assert fewpy.test_pattern(2048, 1, 0).shape == (1, 2048, 4)


@pytest.mark.parametrize("mode,tier", [("other", "low"), ("em", "huge")])
def test_invalid_stage(mode: str, tier: str) -> None:
    with pytest.raises(ValueError):
        _core._Stage(mode, tier)


@pytest.mark.parametrize(
    "mode,tier,side,field,initial",
    [("fluid", "low", 128, "dye", 0.0), ("em", "medium", 512, "eps_r", 1.0)],
)
def test_snapshot_is_independent(
    mode: str, tier: str, side: int, field: str, initial: float
) -> None:
    stage = _core._Stage(mode, tier)
    snapshot = stage.snapshot(field)
    assert snapshot.shape == (side, side)
    assert snapshot.dtype == np.float32
    assert np.all(snapshot == initial)
    snapshot[0, 0] = 42
    assert stage.step() == 1
    assert stage.snapshot(field)[0, 0] == initial
    assert snapshot[0, 0] == 42


def test_incompatible_field() -> None:
    stage = _core._Stage("fluid", "low")
    with pytest.raises(ValueError, match="unavailable"):
        stage.snapshot("ez")
    with pytest.raises(ValueError, match="unknown"):
        stage.snapshot("other")
