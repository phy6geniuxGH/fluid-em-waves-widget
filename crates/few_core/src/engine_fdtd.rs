use crate::command::{EmSource, SourceWaveform};
use crate::fdtd::PointSource;
use crate::grid::normalized_to_cell;
use crate::presets::EmPresetDrivers;

pub(super) fn sources<'a>(
    inputs: impl ExactSizeIterator<Item = (&'a EmSource, u64)>,
    drivers: Option<&EmPresetDrivers>,
    w: usize,
    h: usize,
    grid_age: u64,
) -> Vec<(PointSource, u64)> {
    let mut sources = Vec::with_capacity(inputs.len() + 256);
    for (source, age) in inputs {
        let gaussian = (source.waveform == SourceWaveform::GaussianPulse)
            .then(|| drivers.and_then(|d| d.pulse_sigma_steps).unwrap_or(18.0));
        sources.push((
            PointSource {
                x: normalized_to_cell(source.norm_x, w).expect("source position is validated"),
                y: normalized_to_cell(source.norm_y, h).expect("source position is validated"),
                freq: source.freq,
                phase_rad: source.phase_rad,
                amplitude: source.amplitude,
                ramp_steps: source.ramp_steps,
                gaussian_sigma_steps: gaussian,
                gaussian_center_step: drivers.and_then(|d| d.pulse_n0_steps).unwrap_or(0) as f32,
                repeat_steps: drivers.and_then(|d| d.pulse_repeat_steps),
            },
            age,
        ));
    }
    if let Some(line) = drivers.and_then(|d| d.line_source) {
        let len = line
            .x1
            .abs_diff(line.x0)
            .max(line.y1.abs_diff(line.y0))
            .max(1);
        for i in 0..=len {
            let x = if line.x1 >= line.x0 {
                line.x0 + (line.x1 - line.x0) * i / len
            } else {
                line.x0 - (line.x0 - line.x1) * i / len
            };
            let y = if line.y1 >= line.y0 {
                line.y0 + (line.y1 - line.y0) * i / len
            } else {
                line.y0 - (line.y0 - line.y1) * i / len
            };
            sources.push((
                PointSource {
                    x,
                    y,
                    freq: line.freq,
                    phase_rad: 0.0,
                    amplitude: line.amplitude,
                    ramp_steps: line.ramp_steps,
                    gaussian_sigma_steps: drivers.and_then(|d| d.pulse_sigma_steps),
                    gaussian_center_step: drivers.and_then(|d| d.pulse_n0_steps).unwrap_or(0)
                        as f32,
                    repeat_steps: drivers.and_then(|d| d.pulse_repeat_steps),
                },
                grid_age,
            ));
        }
    }
    sources
}
