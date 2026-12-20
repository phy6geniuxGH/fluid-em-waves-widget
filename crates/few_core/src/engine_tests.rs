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

fn command(engine: &mut SimulationEngine, c: SimCommand) {
    let tick = engine.tick();
    engine
        .apply_batch(&TickBatch {
            tick,
            commands: vec![c],
        })
        .unwrap();
    assert_eq!(engine.tick(), tick);
}

fn place(x: f32, waveform: crate::command::SourceWaveform) -> SimCommand {
    SimCommand::PlaceEmSource {
        x,
        y: 0.5,
        waveform,
        freq: 0.05,
        phase_rad: 0.0,
    }
}

#[test]
fn delayed_placement_and_toggle_match_a_fresh_pulse() {
    use crate::command::SourceWaveform::{GaussianPulse, Sine};
    let new = || SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    let (mut fresh, mut late, mut toggled) = (new(), new(), new());
    for _ in 0..200 {
        late.step();
    }
    command(&mut fresh, place(0.5, GaussianPulse));
    command(&mut late, place(0.5, GaussianPulse));

    // The first sine sample is zero. The toggle must start its own clock
    // even though this source already has one step of history.
    for _ in 0..199 {
        toggled.step();
    }
    command(&mut toggled, place(0.5, Sine));
    toggled.step();
    command(&mut toggled, SimCommand::ToggleEmSourceWaveform { id: 0 });
    let mut peak = 0f32;
    for _ in 0..32 {
        fresh.step();
        late.step();
        toggled.step();
        let expected = fresh.field(Field::Ez).unwrap().values;
        peak = peak.max(expected.iter().map(|v| v.abs()).fold(0., f32::max));
        for engine in [&late, &toggled] {
            assert!(engine.field(Field::Ez).unwrap().values == expected);
        }
    }
    assert!(peak > 0.1);
}

#[test]
fn adding_a_second_pulse_preserves_the_first_sources_age() {
    use crate::command::SourceWaveform::GaussianPulse;
    let new = || SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    let (mut both, mut left, mut right) = (new(), new(), new());
    for sim in [&mut both, &mut left] {
        command(sim, place(0.25, GaussianPulse));
        for _ in 0..11 {
            sim.step();
        }
    }
    for sim in [&mut both, &mut right] {
        command(sim, place(0.75, GaussianPulse));
    }
    // The two wavefronts cannot overlap in this interval.
    for _ in 0..16 {
        both.step();
        left.step();
        right.step();
        let a = left.field(Field::Ez).unwrap().values;
        let b = right.field(Field::Ez).unwrap().values;
        let actual = both.field(Field::Ez).unwrap().values;
        assert!(actual.iter().zip(a).zip(b).all(|((&v, &l), &r)| v == l + r));
    }
    command(&mut both, SimCommand::RemoveEmSource { id: 0 });
    assert_eq!(
        both.controls.activated.keys().copied().collect::<Vec<_>>(),
        vec![1]
    );
}

#[test]
fn delayed_corner_reflector_keeps_its_preset_pulse_delay() {
    let mut engine = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    for _ in 0..17 {
        engine.step();
    }
    command(
        &mut engine,
        SimCommand::LoadPreset(PresetId::CornerReflector),
    );
    let mut fresh = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    command(
        &mut fresh,
        SimCommand::LoadPreset(PresetId::CornerReflector),
    );
    // At age zero the preset has a nonzero tail from its 40-step delay.
    fresh.step();
    engine.step();
    let first = engine.probe(0.48, 0.44).unwrap().ez;
    let expected_tail =
        (-(40.0_f32 / 18.0).powi(2)).exp() * (-std::f32::consts::TAU * 40.0 / 28.0).sin();
    assert!((first - expected_tail).abs() < 1e-6);
    for _ in 1..48 {
        fresh.step();
        engine.step();
    }
    let expected = fresh.field(Field::Ez).unwrap().values;
    assert!(expected.iter().any(|v| v.abs() > 1e-4));
    assert!(engine.field(Field::Ez).unwrap().values == expected);
}

#[test]
fn expanding_an_array_keeps_the_common_phase_origin() {
    let mut engine = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    let array = |count| SimCommand::SetPhasedArray {
        count,
        phase_step_rad: 0.5,
    };
    engine.step();
    command(&mut engine, array(2));
    engine.step();
    command(&mut engine, array(4));
    assert_eq!(engine.controls.activated.len(), 4);
    assert!(engine.controls.activated.values().all(|&start| start == 1));
}
