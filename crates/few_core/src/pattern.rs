//! Deterministic RGBA test pattern used by the walking skeleton.

/// Render an animated RGBA8 test pattern of `width` x `height` pixels at time step `t`.
///
/// Row-major, 4 bytes per pixel, alpha always 255. Pure function: same inputs, same bytes.
pub fn test_pattern(width: usize, height: usize, t: u32) -> Vec<u8> {
    use std::f32::consts::TAU;
    let mut out = vec![0u8; width * height * 4];
    let phase = t as f32 * 0.05;
    let (pixels, _) = out.as_chunks_mut::<4>();
    for (k, px) in pixels.iter_mut().enumerate() {
        let x = (k % width) as f32 / width as f32;
        let y = (k / width) as f32 / height as f32;
        let r = (x * TAU + phase).sin() * 0.5 + 0.5;
        let g = (y * TAU - phase).sin() * 0.5 + 0.5;
        let b = ((x + y) * 2.0 * TAU + phase).cos() * 0.5 + 0.5;
        *px = [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::test_pattern;

    #[test]
    fn size_and_alpha() {
        let img = test_pattern(16, 8, 3);
        assert_eq!(img.len(), 16 * 8 * 4);
        assert!(img.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn deterministic_and_animated() {
        assert_eq!(test_pattern(8, 8, 5), test_pattern(8, 8, 5));
        assert_ne!(test_pattern(8, 8, 5), test_pattern(8, 8, 6));
    }

    #[test]
    fn empty_is_fine() {
        assert!(test_pattern(0, 0, 0).is_empty());
    }
}
