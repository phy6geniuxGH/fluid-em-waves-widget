use few_core::command::{
    CommandError, MaterialKind, Mode, ResolutionTier, SimCommand::*, SourceWaveform, TickBatch,
};
use few_core::presets::PresetId;
use few_core::{Field, SimulationEngine};

#[test]
fn tier_dimensions_and_views() {
    for (tier, n) in [
        (ResolutionTier::Low, 128),
        (ResolutionTier::Medium, 256),
        (ResolutionTier::High, 384),
    ] {
        for (mode, field, side) in [(Mode::Fluid, Field::Dye, n), (Mode::Em, Field::Ez, 2 * n)] {
            let engine = SimulationEngine::new(mode, tier);
            let v = engine.field(field).unwrap();
            assert_eq!((v.w, v.h, v.values.len()), (side, side, side * side));
            assert_eq!(
                v.values.as_ptr(),
                engine.field(field).unwrap().values.as_ptr()
            );
            assert!(engine.probe(f32::NAN, 0.).is_none());
        }
    }
}

#[test]
fn paused_edits_are_ordered_and_tick_checked() {
    let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
    let paint = PaintFluidSolid {
        x: 0.25,
        y: 0.75,
        radius_cells: 1,
    };
    let erase = EraseFluid {
        x: 0.25,
        y: 0.75,
        radius_cells: 2,
    };
    let mut batch = TickBatch {
        tick: 0,
        commands: vec![paint, erase],
    };
    engine.apply_batch(&batch).unwrap();
    assert_eq!(
        engine.probe(0.25, 0.75).unwrap().material_kind,
        MaterialKind::Fluid
    );
    batch.commands.reverse();
    engine.apply_batch(&batch).unwrap();
    assert_eq!(engine.mask().values[96 * 128 + 34], 1);
    assert_eq!(engine.mask().values[32 * 128 + 96], 0);
    engine.step();
    assert_eq!(engine.apply_batch(&batch), Err(CommandError::WrongTick));
    assert_eq!(engine.tick(), 1);
}

#[test]
fn reset_discards_earlier_stamps_only() {
    let mut e = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    let stamp = FluidStroke {
        x0: 0.5,
        y0: 0.5,
        x1: 0.5,
        y1: 0.5,
        dye: 0.75,
        radius_cells: 99,
    };
    e.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![
            LoadPreset(PresetId::Jet),
            SetResolution(ResolutionTier::Medium),
            PaintFluidSolid {
                x: 0.5,
                y: 0.5,
                radius_cells: 8,
            },
            Reset,
            stamp,
        ],
    })
    .unwrap();
    assert_eq!(e.preset(), Some(PresetId::Jet));
    assert_eq!(e.resolution(), ResolutionTier::Medium);
    let sample = e.probe(0.5, 0.5).unwrap();
    assert_eq!((sample.speed, sample.dye), (0., 0.75));
    assert_eq!(e.field(Field::Dye).unwrap().values[128 * 256 + 161], 0.);
    assert!(e.field(Field::Ez).is_none());
}

#[test]
fn phase_count_and_stale_source_ids() {
    let mut e = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    let array = |count| SetPhasedArray {
        count,
        phase_step_rad: 0.5,
    };
    e.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![array(9)],
    })
    .unwrap();
    assert_eq!(e.em_sources().len(), 4);
    assert_eq!(e.em_sources()[3].phase_rad, 1.5);
    e.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![
            array(0),
            RemoveEmSource { id: 0 },
            array(2),
            SetEmSourcePhase {
                id: 0,
                phase_rad: 9.,
            },
            SetEmSourcePhase {
                id: 1,
                phase_rad: 1.,
            },
            MoveEmSource {
                id: 1,
                x: 0.,
                y: 0.,
            },
            ToggleEmSourceWaveform { id: 1 },
            AdjustEmSourceFreq { id: 1, factor: 2. },
        ],
    })
    .unwrap();
    let [a, b] = e.em_sources() else {
        panic!("expected two sources")
    };
    assert_eq!((a.id, b.id), (1, 4));
    assert_eq!(
        (a.waveform, a.phase_rad),
        (SourceWaveform::GaussianPulse, 1.)
    );
    assert_eq!(e.probe(0.09375, 0.09375).unwrap().source_freq, Some(0.05));
    assert_eq!(b.ramp_steps, 240);
}

#[test]
fn invalid_batch_leaves_fields_and_sources_untouched() {
    let mut e = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    let paint = |eps_r| PaintDielectric {
        x: 0.5,
        y: 0.5,
        radius_cells: 4,
        eps_r,
    };
    let place = PlaceEmSource {
        x: 0.5,
        y: 0.5,
        waveform: SourceWaveform::Sine,
        freq: 2.,
        phase_rad: 0.,
    };
    for invalid in [
        paint(12.1),
        paint(f32::NAN),
        AdjustEmSourceFreq {
            id: 0,
            factor: f32::MAX,
        },
        MoveEmSource {
            id: 0,
            x: f32::INFINITY,
            y: 0.,
        },
    ] {
        assert_eq!(
            e.apply_batch(&TickBatch {
                tick: 0,
                commands: vec![paint(4.), place, invalid]
            }),
            Err(CommandError::InvalidValue)
        );
        assert!(e.em_sources().is_empty());
        assert_eq!(e.probe(0.5, 0.5).unwrap().eps_r, 1.);
    }
    e.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![place],
    })
    .unwrap();
    assert_eq!(e.em_sources()[0].id, 0);
}

#[test]
fn paint_respects_absorbing_rim() {
    let mut e = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
    e.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![
            SwitchMode(Mode::Em),
            PaintPec {
                x: 0.09375,
                y: 0.5,
                radius_cells: 4,
            },
            PaintDielectric {
                x: 0.5,
                y: 0.09375,
                radius_cells: 4,
                eps_r: 4.,
            },
        ],
    })
    .unwrap();
    assert_eq!(
        e.probe(0.09375, 0.5).unwrap().material_kind,
        MaterialKind::Pec
    );
    assert_eq!(
        e.probe(23. / 256., 0.5).unwrap().material_kind,
        MaterialKind::Vacuum
    );
    assert_eq!(e.probe(0.5, 0.09375).unwrap().eps_r, 4.);
    assert_eq!(e.probe(0.5, 23. / 256.).unwrap().eps_r, 1.);
}
