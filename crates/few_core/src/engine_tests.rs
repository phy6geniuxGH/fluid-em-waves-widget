use super::{Field, SimulationEngine};
use crate::command::{Mode, ResolutionTier, SimCommand, TickBatch};
use crate::presets::PresetId;

#[test]
fn waveguide_preset_drives_the_rust_fdtd_engine_with_amplitude_and_ramp() {
    let mut engine = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    engine
        .apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::LoadPreset(PresetId::WaveguideBend)],
        })
        .unwrap();
    assert_eq!(engine.controls.sources[0].amplitude, 1.2);
    assert_eq!(engine.controls.sources[0].ramp_steps, 96);
    let mask = engine.mask();
    assert_eq!(mask.values[0], 1);
    assert_eq!(mask.values[mask.w - 1], 1);
    for _ in 0..96 {
        engine.step();
    }
    let ez = engine.field(Field::Ez).unwrap();
    assert!(ez.values.iter().all(|v| v.is_finite()));
    assert!(ez.values.iter().any(|v| v.abs() > 1e-4));
}
