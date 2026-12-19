use few_core::fdtd::{Fdtd, PointSource};
use numpy::{PyArray1, PyArray2, PyArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyclass(name = "FdtdStage")]
pub struct FdtdStage {
    solver: Fdtd,
    sources: Vec<PointSource>,
}

#[pymethods]
impl FdtdStage {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (width, height, dt=0.5, eps=None, mu=1.0, absorb_x=false, absorb_y=false, pec=None))]
    fn new(
        width: usize,
        height: usize,
        dt: f32,
        eps: Option<Vec<f32>>,
        mu: f32,
        absorb_x: bool,
        absorb_y: bool,
        pec: Option<Vec<u8>>,
    ) -> PyResult<Self> {
        let len = width
            .checked_mul(height)
            .ok_or_else(|| PyValueError::new_err("invalid grid dimensions"))?;
        let eps = eps.unwrap_or_else(|| vec![1.0; len]);
        let solver = Fdtd::new(width, height, dt, &eps, mu, absorb_x, absorb_y)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let mut solver = solver;
        if let Some(pec) = pec {
            solver
                .set_materials(&eps, &pec)
                .map_err(|e| PyValueError::new_err(e.to_string()))?;
        }
        Ok(Self {
            solver,
            sources: Vec::new(),
        })
    }

    fn set_ez(&mut self, values: Vec<f32>) -> PyResult<()> {
        self.solver
            .set_ez(&values)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    #[allow(clippy::too_many_arguments)]
    fn add_point_source(
        &mut self,
        x: usize,
        y: usize,
        freq: f32,
        phase_rad: f32,
        amplitude: f32,
        ramp_steps: u32,
        gaussian_sigma_steps: Option<f32>,
        gaussian_center_step: f32,
    ) -> PyResult<()> {
        let (w, h) = self.solver.dimensions();
        if x >= w
            || y >= h
            || ![freq, phase_rad, amplitude, gaussian_center_step]
                .iter()
                .all(|v| v.is_finite())
            || freq <= 0.0
            || gaussian_sigma_steps.is_some_and(|v| !v.is_finite() || v <= 0.0)
        {
            return Err(PyValueError::new_err("invalid source"));
        }
        self.sources.push(PointSource {
            x,
            y,
            freq,
            phase_rad,
            amplitude,
            ramp_steps,
            gaussian_sigma_steps,
            gaussian_center_step,
            repeat_steps: None,
        });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn add_line_source(
        &mut self,
        x0: usize,
        y0: usize,
        x1: usize,
        y1: usize,
        freq: f32,
        amplitude: f32,
        ramp_steps: u32,
        gaussian_sigma_steps: Option<f32>,
        gaussian_center_step: f32,
    ) -> PyResult<()> {
        let len = x1.abs_diff(x0).max(y1.abs_diff(y0)).max(1);
        for i in 0..=len {
            let x = if x1 >= x0 {
                x0 + (x1 - x0) * i / len
            } else {
                x0 - (x0 - x1) * i / len
            };
            let y = if y1 >= y0 {
                y0 + (y1 - y0) * i / len
            } else {
                y0 - (y0 - y1) * i / len
            };
            self.add_point_source(
                x,
                y,
                freq,
                0.0,
                amplitude,
                ramp_steps,
                gaussian_sigma_steps,
                gaussian_center_step,
            )?;
        }
        Ok(())
    }

    fn step(&mut self) -> u64 {
        self.solver.step(&self.sources);
        self.solver.tick()
    }

    fn advance_h(&mut self) {
        self.solver.advance_h();
    }

    fn advance_e(&mut self) {
        self.solver.advance_e(&self.sources);
    }

    fn sample(&self, field: &str, x: usize, y: usize) -> PyResult<f32> {
        let (w, h) = self.solver.dimensions();
        if x >= w || y >= h {
            return Err(PyValueError::new_err("sample out of bounds"));
        }
        let values = match field {
            "ez" => self.solver.ez(),
            "ezx" => self.solver.ezx(),
            "ezy" => self.solver.ezy(),
            "hx" => self.solver.hx(),
            "hy" => self.solver.hy(),
            _ => return Err(PyValueError::new_err("unknown field")),
        };
        Ok(values[y * w + x])
    }

    fn row<'py>(
        &self,
        py: Python<'py>,
        field: &str,
        y: usize,
    ) -> PyResult<Bound<'py, PyArray1<f32>>> {
        let (w, h) = self.solver.dimensions();
        if y >= h {
            return Err(PyValueError::new_err("row out of bounds"));
        }
        let values = match field {
            "ez" => self.solver.ez(),
            "ezx" => self.solver.ezx(),
            "ezy" => self.solver.ezy(),
            "hx" => self.solver.hx(),
            "hy" => self.solver.hy(),
            _ => return Err(PyValueError::new_err("unknown field")),
        };
        Ok(PyArray1::from_slice(py, &values[y * w..(y + 1) * w]))
    }

    fn snapshot<'py>(&self, py: Python<'py>, field: &str) -> PyResult<Bound<'py, PyArray2<f32>>> {
        let values = match field {
            "ez" => self.solver.ez(),
            "ezx" => self.solver.ezx(),
            "ezy" => self.solver.ezy(),
            "hx" => self.solver.hx(),
            "hy" => self.solver.hy(),
            "eps" => self.solver.eps(),
            _ => return Err(PyValueError::new_err("unknown field")),
        };
        let (w, h) = self.solver.dimensions();
        PyArray1::from_slice(py, values).reshape([h, w])
    }
}
