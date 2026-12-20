//! Exercise the desktop frame path without opening a window or reading settings.
#[allow(dead_code)]
#[path = "../crates/few_app/src/clock.rs"]
mod clock;
#[allow(dead_code)]
#[path = "../crates/few_app/src/sim.rs"]
mod sim;

use eframe::egui;
use few_core::command::{ResolutionTier, SimCommand};
use few_core::presets::PresetId;
use sim::SimDriver;
use std::time::Instant;

const WARMUP: usize = 30;
const SAMPLES: usize = 200;

fn measure(preset: PresetId, speed: u32, size: usize) {
    let ctx = egui::Context::default();
    let mut texture = None;
    let mut driver = SimDriver::new(preset.mode(), ResolutionTier::Medium);
    driver.push(SimCommand::LoadPreset(preset));
    driver.speed = speed as f32;
    driver.frame(0.0, true);
    assert_eq!(driver.engine.preset(), Some(preset));
    let mut samples = Vec::with_capacity(SAMPLES);
    for i in 1..=WARMUP + SAMPLES {
        let start = Instant::now();
        let ticks = driver.frame(i as f64 * clock::BASE_STEP, true);
        driver.upload(&mut texture, &ctx);
        let frame = start.elapsed().as_secs_f64() * 1e3;
        assert_eq!(ticks, speed);
        assert_eq!(texture.as_ref().unwrap().resolution(), [size, size]);
        // Consume pending updates as a renderer would, outside the submission timer.
        drop(ctx.tex_manager().write().take_delta());
        if i > WARMUP {
            let t = driver.last;
            samples.push([t.solver_ms, t.render_ms, t.upload_ms, frame]);
        }
    }
    let mode = if preset == PresetId::VonKarman {
        "Fluid"
    } else {
        "FDTD"
    };
    print!("| {mode} {size}x{size} | {speed}x |");
    for stage in 0..4 {
        let (median, p95) = summarize(&mut samples, stage);
        print!(" {median:.3} / {p95:.3} |");
    }
    println!();
}

fn summarize(samples: &mut [[f64; 4]], stage: usize) -> (f64, f64) {
    samples.sort_unstable_by(|a, b| a[stage].total_cmp(&b[stage]));
    let n = samples.len();
    let median = (samples[(n - 1) / 2][stage] + samples[n / 2][stage]) / 2.0;
    (median, samples[(95 * n).div_ceil(100) - 1][stage])
}

#[test]
fn ranks_each_stage_independently() {
    let mut samples: Vec<_> = (1..=200)
        .rev()
        .map(|i| [i as f64, 0., 0., (201 - i) as f64])
        .collect();
    assert_eq!(summarize(&mut samples, 0), (100.5, 190.));
    assert_eq!(summarize(&mut samples, 3), (100.5, 190.));
}

fn main() {
    println!(
        "Measured build v{} | {}",
        few_core::APP_VERSION,
        std::env::current_exe().unwrap().display()
    );
    println!("Measured milliseconds per frame (median / 95th percentile), {SAMPLES} samples after {WARMUP} warmups.");
    println!("Upload includes egui texture submission. Frame excludes display and graphics hardware execution.");
    println!("| Mode | Speed | Solver | Colormap | Upload | Frame |");
    println!("|---|---|---|---|---|---|");
    for speed in [1, 4] {
        measure(PresetId::VonKarman, speed, 256);
        measure(PresetId::DoubleSlit, speed, 512);
    }
}
