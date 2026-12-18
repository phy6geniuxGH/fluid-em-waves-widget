//! Checked, row-major storage. Row zero is the bottom of the physical domain.
use std::fmt;

pub const MAX_DIMENSION: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridError;

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "grid dimensions must each be in 1..={MAX_DIMENSION}")
    }
}
impl std::error::Error for GridError {}

pub fn checked_area(w: usize, h: usize) -> Result<usize, GridError> {
    if !(1..=MAX_DIMENSION).contains(&w) || !(1..=MAX_DIMENSION).contains(&h) {
        return Err(GridError);
    }
    w.checked_mul(h).ok_or(GridError)
}

/// Uniform cell intervals, including the closed upper endpoint in the final cell.
pub fn normalized_to_cell(norm: f32, n: usize) -> Option<usize> {
    if !norm.is_finite() || !(1..=MAX_DIMENSION).contains(&n) {
        return None;
    }
    Some(((norm.clamp(0., 1.) * n as f32).floor() as usize).min(n - 1))
}

#[derive(Debug)]
pub struct Grid2D<T> {
    w: usize,
    h: usize,
    data: Vec<T>,
}

#[derive(Clone, Copy, Debug)]
pub struct FieldView<'a, T = f32> {
    pub w: usize,
    pub h: usize,
    pub values: &'a [T],
}

impl<T> Grid2D<T> {
    pub fn new(w: usize, h: usize, value: T) -> Result<Self, GridError>
    where
        T: Clone,
    {
        let size = checked_area(w, h)?;
        Ok(Self {
            w,
            h,
            data: vec![value; size],
        })
    }
    pub fn view(&self) -> FieldView<'_, T> {
        FieldView {
            w: self.w,
            h: self.h,
            values: &self.data,
        }
    }
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }
    pub fn get(&self, x: usize, y: usize) -> Option<&T> {
        (x < self.w && y < self.h).then(|| &self.data[y * self.w + x])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_before_allocation() {
        assert_eq!(checked_area(2048, 2048), Ok(4194304));
        for (w, h) in [(0, 1), (1, 0), (2049, 1), (1, 2049), (usize::MAX, 2)] {
            assert!(Grid2D::new(w, h, 0f32).is_err());
        }
    }
    #[test]
    fn asymmetric_rows_do_not_wrap() {
        let mut g = Grid2D::new(3, 2, 0).unwrap();
        g.as_mut_slice()[4] = 7;
        assert_eq!(g.get(1, 1), Some(&7));
        assert_eq!(g.get(3, 0), None);
        assert_eq!(g.get(0, usize::MAX), None);
    }
    #[test]
    fn endpoint_and_layer_mapping() {
        for n in [1, 128, 256, 384, 512, 768, 2048] {
            for v in [-1., 0.] {
                assert_eq!(normalized_to_cell(v, n), Some(0));
            }
            for v in [1. - 0.5 / n as f32, 1., 2.] {
                assert_eq!(normalized_to_cell(v, n), Some(n - 1));
            }
        }
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(normalized_to_cell(v, 256), None);
        }
        assert_eq!(normalized_to_cell(0., 0), None);
        assert_eq!(normalized_to_cell(0.09375, 256), Some(24));
    }
}
