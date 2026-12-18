import numpy as np

import fewpy


def test_version_is_four_part() -> None:
    assert len(fewpy.APP_VERSION.split(".")) == 4


def test_pattern_shape_and_dtype() -> None:
    img = fewpy.test_pattern(32, 16, 0)
    assert img.shape == (16, 32, 4)
    assert img.dtype == np.uint8
    assert np.all(img[..., 3] == 255)


def test_pattern_deterministic() -> None:
    np.testing.assert_array_equal(fewpy.test_pattern(8, 8, 4), fewpy.test_pattern(8, 8, 4))
