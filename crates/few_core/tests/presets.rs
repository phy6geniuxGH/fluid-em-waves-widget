//! Verification tests for all nine data-driven presets (`c0006-presets`).

use few_core::command::{Mode, ResolutionTier, SimCommand, TickBatch};
use few_core::presets::{
    build_preset, build_pt_e05_double_slit, PresetData, PresetId, EM_PML_CELLS,
};
use few_core::{Field, SimulationEngine};

const ALL_TIERS: [ResolutionTier; 3] = [
    ResolutionTier::Low,
    ResolutionTier::Medium,
    ResolutionTier::High,
];

#[test]
fn all_nine_presets_build_cleanly_at_every_tier() {
    for &id in PresetId::ALL_FLUID.iter().chain(PresetId::ALL_EM.iter()) {
        for &tier in &ALL_TIERS {
            let n = tier.side(id.mode());
            let data = build_preset(id, n, n).unwrap_or_else(|e| {
                panic!("preset {id:?} failed at tier {tier:?} ({n}x{n}): {e:?}")
            });
            match data {
                PresetData::Fluid(f) => {
                    assert_eq!((f.mask.view().w, f.mask.view().h), (n, n));
                    assert!(f.dye.view().values.iter().all(|v| v.is_finite()));
                    assert!(f.u.view().values.iter().all(|v| v.is_finite()));
                    assert!(f.v.view().values.iter().all(|v| v.is_finite()));
                    assert!(f.speed.view().values.iter().all(|v| v.is_finite()));
                    assert_eq!(f.projection_sweeps, 100);
                }
                PresetData::Em(e) => {
                    assert_eq!((e.mask.view().w, e.mask.view().h), (n, n));
                    assert_eq!(e.pml_cells, EM_PML_CELLS);
                    assert!(e
                        .eps_r
                        .view()
                        .values
                        .iter()
                        .all(|v| v.is_finite() && *v >= 1.0));
                    assert!(
                        !e.sources.is_empty() || e.line_source.is_some(),
                        "{id:?} must define at least one source"
                    );
                }
            }
        }
    }
}

#[test]
fn pt_e05_double_slit_matches_exact_physics_test_geometry() {
    let e = build_pt_e05_double_slit().expect("PT-E05 double slit builds");
    let mask = e.mask.view();
    assert_eq!((mask.w, mask.h), (768, 512));
    // Barrier at y = 80: two 5-cell slits centered at 336 (334..=338) and 432 (430..=434).
    let y_bar = 80;
    for x in 0..768 {
        let open = (334..=338).contains(&x) || (430..=434).contains(&x);
        assert_eq!(
            mask.values[y_bar * 768 + x] == 0,
            open,
            "unexpected PEC state at x={x}"
        );
    }
    let line = e.line_source.expect("line source present");
    assert_eq!((line.y0, line.y1), (48, 48));
    assert_eq!((line.x0, line.x1), (24, 768 - 25));
}

#[test]
fn convex_lens_matches_exact_disk_intersection_dimensions() {
    let n = 512usize;
    let PresetData::Em(e) = build_preset(PresetId::ConvexLens, n, n).expect("lens builds") else {
        panic!("expected EM preset");
    };
    let eps = e.eps_r.view();
    let mut min_x = n;
    let mut max_x = 0;
    let mut min_y = n;
    let mut max_y = 0;
    for y in 0..n {
        for x in 0..n {
            if eps.values[y * n + x] > 1.5 {
                assert_eq!(eps.values[y * n + x], 2.25);
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    let height_frac = (max_y - min_y + 1) as f32 / n as f32;
    let thick_frac = (max_x - min_x + 1) as f32 / n as f32;
    assert!((height_frac - 0.40).abs() < 0.01, "height {height_frac}");
    assert!((thick_frac - 0.16).abs() < 0.01, "thickness {thick_frac}");
}

/// Staging smoke test for preset loading across all resolution tiers.
/// Note: `SimulationEngine::step()` currently advances only the clock until `b0004`/`b0006`
/// attach dynamic solvers; the real 1,000-step numerical stability gate runs once solvers advance.
#[test]
fn engine_staging_smoke_loads_all_presets_across_tiers() {
    use few_core::presets::PresetDrivers;

    for &id in PresetId::ALL_FLUID.iter().chain(PresetId::ALL_EM.iter()) {
        for &tier in &ALL_TIERS {
            let mut engine = SimulationEngine::new(Mode::Fluid, tier);
            let batch = TickBatch {
                tick: 0,
                commands: vec![SimCommand::LoadPreset(id)],
            };
            engine.apply_batch(&batch).expect("load preset succeeds");
            assert_eq!(engine.mode(), id.mode());
            assert_eq!(engine.preset(), Some(id));

            match (id, engine.preset_drivers()) {
                (PresetId::VonKarman | PresetId::Jet, PresetDrivers::Fluid(d)) => {
                    assert!(d.inflow.is_some());
                    assert!(d.u.view().values.iter().all(|v| v.is_finite()));
                }
                (PresetId::LidCavity, PresetDrivers::Fluid(d)) => {
                    assert!(d.lid_speed.is_some());
                }
                (PresetId::TwoVortices, PresetDrivers::Fluid(d)) => {
                    assert!(d.u.view().values.iter().any(|&v| v.abs() > 0.1));
                    assert!(d.v.view().values.iter().any(|&v| v.abs() > 0.1));
                }
                (PresetId::DoubleSlit | PresetId::ConvexLens, PresetDrivers::Em(d)) => {
                    assert!(d.line_source.is_some(), "{id:?} must preserve line source");
                }
                (PresetId::CornerReflector, PresetDrivers::Em(d)) => {
                    assert!(d.pulse_repeat_steps.is_some());
                    assert_eq!(engine.em_sources().len(), 1);
                }
                (PresetId::WaveguideBend, PresetDrivers::Em(_)) => {
                    assert_eq!(engine.em_sources().len(), 1);
                }
                (PresetId::PhasedArray, PresetDrivers::Em(_)) => {
                    assert_eq!(engine.em_sources().len(), 3);
                }
                other => panic!("unexpected preset/driver pair: {other:?}"),
            }

            engine.step();
            assert_eq!(engine.tick(), 1);
            match id.mode() {
                Mode::Fluid => {
                    assert!(engine
                        .field(Field::Dye)
                        .unwrap()
                        .values
                        .iter()
                        .all(|v| v.is_finite()));
                    assert!(engine
                        .field(Field::Speed)
                        .unwrap()
                        .values
                        .iter()
                        .all(|v| v.is_finite()));
                }
                Mode::Em => {
                    assert!(engine
                        .field(Field::Ez)
                        .unwrap()
                        .values
                        .iter()
                        .all(|v| v.is_finite()));
                    assert!(engine
                        .field(Field::EpsR)
                        .unwrap()
                        .values
                        .iter()
                        .all(|v| v.is_finite() && *v >= 1.0));
                }
            }
        }
    }
}

#[test]
fn one_batch_matches_two_batches_for_preset_count_edit_and_erase() {
    let cases: &[Vec<SimCommand>] = &[
        vec![
            SimCommand::LoadPreset(PresetId::PhasedArray),
            SimCommand::SetPhasedArray {
                count: 2,
                phase_step_rad: 0.5,
            },
        ],
        vec![
            SimCommand::LoadPreset(PresetId::PhasedArray),
            SimCommand::SetEmSourcePhase {
                id: 1,
                phase_rad: 1.25,
            },
        ],
        vec![
            SimCommand::LoadPreset(PresetId::PhasedArray),
            SimCommand::EraseEm {
                x: 0.28,
                y: 0.50,
                radius_cells: 6,
            },
        ],
    ];

    for cmds in cases {
        let mut one = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
        one.apply_batch(&TickBatch {
            tick: 0,
            commands: cmds.clone(),
        })
        .expect("single batch succeeds");

        let mut two = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
        two.apply_batch(&TickBatch {
            tick: 0,
            commands: vec![cmds[0]],
        })
        .expect("batch 1 succeeds");
        two.apply_batch(&TickBatch {
            tick: 0,
            commands: vec![cmds[1]],
        })
        .expect("batch 2 succeeds");

        assert_eq!(one.em_sources(), two.em_sources());
    }
}

#[test]
fn fluid_driver_fields_match_presets_spec() {
    use few_core::presets::{FluidDyeBand, PresetDrivers};

    let load = |id| {
        let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Medium);
        engine
            .apply_batch(&TickBatch {
                tick: 0,
                commands: vec![SimCommand::LoadPreset(id)],
            })
            .expect("load fluid preset");
        engine
    };

    let vk = load(PresetId::VonKarman);
    let PresetDrivers::Fluid(d) = vk.preset_drivers() else {
        panic!("expected fluid drivers");
    };
    let inflow = d.inflow.expect("von_karman inflow");
    assert_eq!(inflow.x_min_norm, 0.0);
    assert_eq!(inflow.x_max_norm, 0.02);
    assert_eq!(inflow.v_amp, 0.08);
    assert_eq!(inflow.v_period, 4.0);
    assert_eq!(inflow.v_steps, Some(30));
    assert!(inflow.balanced_outlet);
    assert_eq!(inflow.outlet_x_min_norm, Some(0.98));
    assert!(d.lid_dye_refresh.is_none());

    let jet = load(PresetId::Jet);
    let PresetDrivers::Fluid(d) = jet.preset_drivers() else {
        panic!("expected fluid drivers");
    };
    let inflow = d.inflow.expect("jet inflow");
    assert_eq!(inflow.x_min_norm, 0.01);
    assert_eq!(inflow.x_max_norm, 0.05);
    assert_eq!(inflow.v_amp, 0.05);
    assert_eq!(inflow.v_period, 3.0);
    assert_eq!(inflow.v_steps, None);
    assert!(!inflow.balanced_outlet);
    assert_eq!(inflow.outlet_x_min_norm, None);

    let lid = load(PresetId::LidCavity);
    let PresetDrivers::Fluid(d) = lid.preset_drivers() else {
        panic!("expected fluid drivers");
    };
    assert_eq!(d.lid_speed, Some(2.2));
    assert_eq!(
        d.lid_dye_refresh,
        Some(FluidDyeBand {
            y_norm: 0.96,
            x_min_norm: 0.10,
            x_max_norm: 0.30,
            dye_value: 0.8,
        })
    );
}

#[test]
fn em_source_amplitude_ramp_and_pulse_drivers_preserved_on_engine() {
    use few_core::command::SourceWaveform;
    use few_core::presets::PresetDrivers;

    let mut wg = SimulationEngine::new(Mode::Em, ResolutionTier::Medium);
    wg.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![SimCommand::LoadPreset(PresetId::WaveguideBend)],
    })
    .unwrap();
    let s = wg.em_sources()[0];
    assert_eq!(s.amplitude, 1.2);
    assert_eq!(s.ramp_steps, 96);

    for (tier, expected_repeat) in [
        (ResolutionTier::Low, 560),
        (ResolutionTier::Medium, 1000),
        (ResolutionTier::High, 1440),
    ] {
        let mut cr = SimulationEngine::new(Mode::Em, tier);
        cr.apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::LoadPreset(PresetId::CornerReflector)],
        })
        .unwrap();
        let s = cr.em_sources()[0];
        assert_eq!(s.amplitude, 1.0);
        assert_eq!(s.ramp_steps, 0);
        let PresetDrivers::Em(d) = cr.preset_drivers() else {
            panic!("expected EM drivers");
        };
        assert_eq!(d.pulse_sigma_steps, Some(18.0));
        assert_eq!(d.pulse_n0_steps, Some(40));
        assert_eq!(d.pulse_repeat_steps, Some(expected_repeat));
    }

    let mut pa = SimulationEngine::new(Mode::Em, ResolutionTier::Medium);
    pa.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![SimCommand::LoadPreset(PresetId::PhasedArray)],
    })
    .unwrap();
    assert_eq!(pa.em_sources().len(), 3);
    for s in pa.em_sources() {
        assert_eq!(s.amplitude, 1.0);
        assert_eq!(s.ramp_steps, 120);
    }

    let mut custom = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    custom
        .apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::PlaceEmSource {
                x: 0.5,
                y: 0.5,
                waveform: SourceWaveform::Sine,
                freq: 0.05,
                phase_rad: 0.0,
            }],
        })
        .unwrap();
    assert_eq!(custom.em_sources()[0].amplitude, 1.0);
    assert_eq!(custom.em_sources()[0].ramp_steps, 0);
}

#[test]
fn corner_reflector_mirrors_have_exact_three_cell_corner_without_tabs() {
    use few_core::grid::normalized_to_cell;

    for &tier in &ALL_TIERS {
        let n = tier.side(Mode::Em);
        let PresetData::Em(e) = build_preset(PresetId::CornerReflector, n, n).unwrap() else {
            panic!("expected EM preset");
        };
        let m = e.mask.view();
        let x_v = normalized_to_cell(0.76, n).unwrap();
        let y_v = normalized_to_cell(0.76, n).unwrap();
        // Outer 3x3 corner block is solid PEC.
        assert_eq!(m.values[(y_v + 2) * n + (x_v + 2)], 1);
        // No 1-cell protruding tabs at +3 beyond the 3-cell thickness.
        assert_eq!(m.values[(y_v + 3) * n + x_v], 0);
        assert_eq!(m.values[y_v * n + (x_v + 3)], 0);
    }
}
