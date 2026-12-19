//! PyO3 bindings: exposes few_core to Python as `fewpy._core`.

mod fdtd_py;
mod fluid_py;
use few_core::command::{Mode, ResolutionTier};
use few_core::{Field, SimulationEngine};
use numpy::{PyArray1, PyArray2, PyArray3, PyArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Render the walking-skeleton RGBA test pattern as a (height, width, 4) uint8 array.
#[pyfunction]
fn test_pattern<'py>(
    py: Python<'py>,
    width: usize,
    height: usize,
    t: u32,
) -> PyResult<Bound<'py, PyArray3<u8>>> {
    few_core::grid::checked_area(width, height)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let rgba = few_core::pattern::test_pattern(width, height, t);
    PyArray1::from_vec(py, rgba).reshape([height, width, 4])
}

/// Internal stage hook. Snapshots own their storage across subsequent steps.
#[pyclass(name = "_Stage")]
struct Stage {
    engine: SimulationEngine,
}

#[pymethods]
impl Stage {
    #[new]
    fn new(mode: &str, tier: &str) -> PyResult<Self> {
        let mode = match mode {
            "fluid" => Mode::Fluid,
            "em" => Mode::Em,
            _ => return Err(PyValueError::new_err("expected fluid or em")),
        };
        let tier = match tier {
            "low" => ResolutionTier::Low,
            "medium" => ResolutionTier::Medium,
            "high" => ResolutionTier::High,
            _ => return Err(PyValueError::new_err("expected low, medium or high")),
        };
        Ok(Self {
            engine: SimulationEngine::new(mode, tier),
        })
    }

    fn step(&mut self) -> u64 {
        self.engine.step();
        self.engine.tick()
    }

    fn snapshot<'py>(&self, py: Python<'py>, field: &str) -> PyResult<Bound<'py, PyArray2<f32>>> {
        let field = match field {
            "dye" => Field::Dye,
            "speed" => Field::Speed,
            "pressure" => Field::Pressure,
            "ez" => Field::Ez,
            "h_mag" => Field::HMag,
            "eps_r" => Field::EpsR,
            _ => return Err(PyValueError::new_err("unknown field")),
        };
        let v = self
            .engine
            .field(field)
            .ok_or_else(|| PyValueError::new_err("field unavailable in this mode"))?;
        PyArray1::from_slice(py, v.values).reshape([v.h, v.w])
    }
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("APP_VERSION", few_core::APP_VERSION)?;
    m.add_class::<Stage>()?;
    m.add_class::<fluid_py::FluidStage>()?;
    m.add_class::<fdtd_py::FdtdStage>()?;
    m.add_function(wrap_pyfunction!(test_pattern, m)?)?;
    Ok(())
}
