//! PyO3 bindings: exposes few_core to Python as `fewpy._core`.

use numpy::{PyArray1, PyArray3, PyArrayMethods};
use pyo3::prelude::*;

/// Render the walking-skeleton RGBA test pattern as a (height, width, 4) uint8 array.
#[pyfunction]
fn test_pattern<'py>(
    py: Python<'py>,
    width: usize,
    height: usize,
    t: u32,
) -> PyResult<Bound<'py, PyArray3<u8>>> {
    let rgba = few_core::pattern::test_pattern(width, height, t);
    PyArray1::from_vec(py, rgba).reshape([height, width, 4])
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("APP_VERSION", few_core::APP_VERSION)?;
    m.add_function(wrap_pyfunction!(test_pattern, m)?)?;
    Ok(())
}
