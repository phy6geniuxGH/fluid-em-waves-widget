//! Stage snapshots for independent NumPy parity checks.
use few_core::fluid::{Component, Fluid, SWEEPS};
use numpy::{PyArray1, PyArray2, PyArrayMethods, PyReadonlyArray2, PyUntypedArrayMethods};
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyclass(name = "_FluidStage")]
pub struct FluidStage {
    fluid: Fluid,
    shape: [usize; 2],
}

#[pymethods]
impl FluidStage {
    #[new]
    #[pyo3(signature=(width,height,periodic=false))]
    fn new(width: usize, height: usize, periodic: bool) -> PyResult<Self> {
        let fluid = Fluid::new(width, height, periodic).map_err(PyValueError::new_err)?;
        Ok(Self {
            fluid,
            shape: [height, width],
        })
    }
    fn set_fields(
        &mut self,
        u: PyReadonlyArray2<'_, f32>,
        v: PyReadonlyArray2<'_, f32>,
        dye: PyReadonlyArray2<'_, f32>,
    ) -> PyResult<()> {
        if [&u, &v, &dye].iter().any(|a| a.shape() != self.shape) {
            return Err(PyValueError::new_err("field shape mismatch"));
        }
        self.fluid
            .set_fields(u.as_slice()?, v.as_slice()?, dye.as_slice()?)
            .map_err(PyValueError::new_err)
    }
    fn set_obstacles(&mut self, mask: PyReadonlyArray2<'_, u8>) -> PyResult<()> {
        if mask.shape() != self.shape {
            return Err(PyValueError::new_err("mask shape mismatch"));
        }
        self.fluid
            .set_obstacles(mask.as_slice()?)
            .map_err(PyValueError::new_err)
    }
    fn advect_dye(&mut self) {
        self.fluid.advect_dye();
    }
    fn advect_velocity(&mut self) {
        self.fluid.advect_velocity();
    }
    #[pyo3(signature=(sweeps=SWEEPS))]
    fn project(&mut self, sweeps: usize) {
        self.fluid.project(sweeps);
    }
    fn step(&mut self) {
        self.fluid.step();
    }
    fn snapshot<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyArray2<f32>>> {
        let component = match name {
            "u" => Component::U,
            "v" => Component::V,
            "dye" => Component::Dye,
            "pressure" => Component::Pressure,
            "speed" => Component::Speed,
            "divergence" => {
                return PyArray1::from_vec(py, self.fluid.divergence()).reshape(self.shape)
            }
            _ => return Err(PyValueError::new_err("unknown fluid field")),
        };
        PyArray1::from_slice(py, self.fluid.field(component).values).reshape(self.shape)
    }
}
