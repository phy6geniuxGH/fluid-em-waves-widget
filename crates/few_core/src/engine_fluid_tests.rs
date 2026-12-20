use super::{Component, Field, SimulationEngine, State};
use crate::command::{Mode, ResolutionTier, SimCommand, TickBatch};
use crate::presets::PresetId;

#[test]
fn jet_inlet_is_applied_on_each_engine_step() {
    let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
    engine
        .apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::LoadPreset(PresetId::Jet)],
        })
        .unwrap();
    engine.step();
    let dye = engine.field(Field::Dye).expect("fluid dye");
    let x = crate::grid::normalized_to_cell(0.04, dye.w).unwrap();
    let y = crate::grid::normalized_to_cell(0.50, dye.h).unwrap();
    assert_eq!(dye.values[y * dye.w + x], 1.0);
}

#[test]
fn lid_cavity_refresh_band_is_applied_on_each_engine_step() {
    let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
    engine
        .apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::LoadPreset(PresetId::LidCavity)],
        })
        .unwrap();
    engine.step();
    let dye = engine.field(Field::Dye).expect("fluid dye");
    let x = crate::grid::normalized_to_cell(0.20, dye.w).unwrap();
    let y = crate::grid::normalized_to_cell(0.96, dye.h).unwrap();
    assert!((dye.values[y * dye.w + x] - 0.8).abs() < 0.01);
}

#[test]
fn von_karman_500_steps_preserve_freestream_and_low_divergence() {
    let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
    engine
        .apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::LoadPreset(PresetId::VonKarman)],
        })
        .unwrap();
    for _ in 0..500 {
        engine.step();
    }

    let State::Fluid(fluid) = &engine.fields.state else {
        panic!("expected fluid solver");
    };
    let u = fluid.field(Component::U);
    let dye = fluid.field(Component::Dye);
    let mask = engine.mask();
    let column = u.w / 2;
    let (mut sum_u, mut column_count) = (0.0f64, 0usize);
    let (mut div_sq_sum, mut max_div, mut fluid_count) = (0.0f64, 0.0f32, 0usize);
    let divergence = fluid.divergence();
    for y in 0..u.h {
        let k = y * u.w + column;
        if mask.values[k] == 0 {
            sum_u += u.values[k] as f64;
            column_count += 1;
        }
    }
    for (k, &div) in divergence.iter().enumerate() {
        if mask.values[k] == 0 {
            div_sq_sum += f64::from(div).powi(2);
            max_div = max_div.max(div.abs());
            fluid_count += 1;
        }
    }
    let mean_u = (sum_u / column_count as f64) as f32;
    let rms_div = (div_sq_sum / fluid_count as f64).sqrt();
    let cylinder_reached = (u.w / 5..u.w / 2).any(|x| {
        (0..u.h).any(|y| {
            let k = y * u.w + x;
            mask.values[k] == 0 && dye.values[k] > 0.1
        })
    });
    println!(
        "build {:?} measured Von Karman after 500 steps: mid-column mean u={mean_u}, RMS divergence={rms_div}, max divergence={max_div}, tracer reached cylinder zone={cylinder_reached}",
        std::env::current_exe()
    );
    // Targets: mean u within 5% of the 1.6 inlet and global divergence near zero.
    assert!((mean_u - 1.6).abs() / 1.6 < 0.05, "mean u={mean_u}");
    assert!(rms_div < 2e-3, "RMS divergence={rms_div}");
    assert!(max_div < 1e-2, "maximum divergence={max_div}");
    assert!(cylinder_reached, "dye did not reach the cylinder region");
}

#[test]
fn fluid_drivers_restart_on_load_reset_and_resolution_change() {
    for preset in [PresetId::VonKarman, PresetId::Jet] {
        let mut running = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
        for _ in 0..41 {
            running.step();
        }
        for command in [
            SimCommand::LoadPreset(preset),
            SimCommand::Reset,
            SimCommand::SetResolution(ResolutionTier::Medium),
        ] {
            let tick = running.tick();
            running
                .apply_batch(&TickBatch {
                    tick,
                    commands: vec![command],
                })
                .unwrap();
            assert_eq!(running.tick(), tick);
            let mut fresh = SimulationEngine::new(Mode::Fluid, running.resolution());
            fresh
                .apply_batch(&TickBatch {
                    tick: 0,
                    commands: vec![SimCommand::LoadPreset(preset)],
                })
                .unwrap();
            for _ in 0..8 {
                fresh.step();
                running.step();
                for field in [Field::Speed, Field::Pressure, Field::Dye] {
                    assert!(
                        running.field(field).unwrap().values == fresh.field(field).unwrap().values,
                        "{preset:?} {command:?} {field:?}"
                    );
                }
            }
            assert_eq!(running.tick(), tick + 8);
        }
    }
}
