use super::*;
use crate::command::{ResolutionTier, SimCommand, TickBatch};
use crate::{Field, SimulationEngine};

#[test]
fn asymmetric_grid_performs_exactly_one_vertical_flip() {
    let (w, h) = (5usize, 3usize);
    let mut field = vec![0.25f32; w * h];
    field[0] = 0.0; // (0, 0) bottom-left
    field[2 * w + 4] = 1.0; // (4, 2) top-right
    field[2 * w + 1] = 0.5; // (1, 2)

    let mut rgba = vec![0u8; w * h * 4];
    render_field_rgba(
        Mode::Fluid,
        &field,
        w,
        h,
        Colormap::Viridis,
        FieldScale::MinMax { min: 0.0, max: 1.0 },
        None,
        None,
        &mut rgba,
    )
    .expect("render succeeds");

    let pixel = |sx: usize, sy: usize| -> [u8; 3] {
        let i = (sy * w + sx) * 4;
        assert_eq!(rgba[i + 3], 255);
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };

    assert_eq!(pixel(0, 2), Colormap::Viridis.lut()[0]);
    assert_eq!(pixel(4, 0), Colormap::Viridis.lut()[255]);
    assert_eq!(pixel(1, 0), Colormap::Viridis.sample_rgb(0.5));
    assert_eq!(pixel(4, 2), Colormap::Viridis.sample_rgb(0.25));
}

#[test]
fn diverging_zero_maps_to_midpoint_and_handles_nonfinite() {
    for map in Colormap::DIVERGING {
        assert!(map.is_diverging());
        let mid = map.sample_rgb(FieldScale::Symmetric { max_abs: 2.0 }.normalize(0.0));
        assert_eq!(mid, map.lut()[128]);
        assert_eq!(map.sample_rgb(f32::NAN), map.lut()[128]);
    }
    for map in Colormap::SEQUENTIAL {
        assert!(!map.is_diverging());
        assert_eq!(map.sample_rgb(f32::NAN), map.lut()[0]);
    }
}

#[test]
fn signed_sqrt_scale_compresses_signed_fields_around_zero() {
    let scale = FieldScale::SignedSqrt { max_abs: 1.0 };
    assert_eq!(scale.normalize(-1.0), 0.0);
    assert_eq!(scale.normalize(-0.25), 0.25);
    assert_eq!(scale.normalize(0.0), 0.5);
    assert_eq!(scale.normalize(0.25), 0.75);
    assert_eq!(scale.normalize(1.0), 1.0);
    assert_eq!(scale.normalize(-4.0), 0.0);
    assert_eq!(scale.normalize(4.0), 1.0);
    assert_eq!(FieldScale::SignedSqrt { max_abs: 0.0 }.normalize(0.5), 0.5);
    assert_eq!(scale.normalize(f32::NAN), 0.5);
}

#[test]
fn renders_engine_fluid_solid_and_em_pec_and_dielectric_views() {
    // Fluid solid painted through SimulationEngine (`mask == 1`)
    let mut fluid = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
    fluid
        .apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::PaintFluidSolid {
                x: 0.5,
                y: 0.5,
                radius_cells: 6,
            }],
        })
        .expect("paint fluid solid");
    let dye = fluid.field(Field::Dye).unwrap();
    let mask = fluid.mask();
    let mut rgba = vec![0u8; dye.w * dye.h * 4];
    render_field_rgba(
        fluid.mode(),
        dye.values,
        dye.w,
        dye.h,
        Colormap::Viridis,
        FieldScale::MinMax { min: 0.0, max: 1.0 },
        Some(mask.values),
        None,
        &mut rgba,
    )
    .expect("render fluid engine views");
    let center = fluid.probe(0.5, 0.5).unwrap();
    assert_eq!(center.material_kind, MaterialKind::Solid);
    let sy = dye.h - 1 - center.y;
    let idx = (sy * dye.w + center.x) * 4;
    assert_eq!(&rgba[idx..idx + 3], &[0x33, 0x41, 0x55]);

    // EM dielectric (`mask == 0`, `eps_r > 1`) and PEC (`mask == 1`) painted through SimulationEngine
    let mut em = SimulationEngine::new(Mode::Em, ResolutionTier::Low);
    em.apply_batch(&TickBatch {
        tick: 0,
        commands: vec![
            SimCommand::PaintDielectric {
                x: 0.35,
                y: 0.5,
                radius_cells: 6,
                eps_r: 4.0,
            },
            SimCommand::PaintPec {
                x: 0.65,
                y: 0.5,
                radius_cells: 6,
            },
        ],
    })
    .expect("paint EM materials");
    let ez = em.field(Field::Ez).unwrap();
    let eps = em.field(Field::EpsR).unwrap();
    let em_mask = em.mask();
    let mut em_rgba = vec![0u8; ez.w * ez.h * 4];
    render_field_rgba(
        em.mode(),
        ez.values,
        ez.w,
        ez.h,
        Colormap::Berlin,
        FieldScale::Symmetric { max_abs: 1.0 },
        Some(em_mask.values),
        Some(eps.values),
        &mut em_rgba,
    )
    .expect("render EM engine views");

    let diel = em.probe(0.35, 0.5).unwrap();
    assert_eq!(diel.material_kind, MaterialKind::Dielectric);
    let d_sy = ez.h - 1 - diel.y;
    let d_idx = (d_sy * ez.w + diel.x) * 4;
    let expected_diel = blend_rgb(
        Colormap::Berlin.lut()[128],
        [0xD8, 0xF3, 0xFF],
        ((4.0 - 1.0) / 24.0_f32).clamp(0.08, 0.35),
    );
    assert_eq!(&em_rgba[d_idx..d_idx + 3], &expected_diel);

    let pec = em.probe(0.65, 0.5).unwrap();
    assert_eq!(pec.material_kind, MaterialKind::Pec);
    let p_sy = ez.h - 1 - pec.y;
    let p_idx = (p_sy * ez.w + pec.x) * 4;
    let expected_pec = if (pec.x + pec.y).is_multiple_of(4) {
        [0xCB, 0xD5, 0xE1]
    } else {
        [0x47, 0x55, 0x69]
    };
    assert_eq!(&em_rgba[p_idx..p_idx + 3], &expected_pec);
}

#[test]
fn colormap_key_round_trip_and_mode_family_fallback() {
    for &m in Colormap::DIVERGING
        .iter()
        .chain(Colormap::SEQUENTIAL.iter())
    {
        assert_eq!(Colormap::from_key(m.as_key()), Some(m));
        assert_eq!(Colormap::from_key(&m.as_key().to_uppercase()), Some(m));
    }
    assert_eq!(Colormap::from_key("unknown"), None);
    assert_eq!(Colormap::default_for_mode(Mode::Fluid), Colormap::Viridis);
    assert_eq!(Colormap::default_for_mode(Mode::Em), Colormap::Berlin);

    // Same-family keys resolve; cross-family and unknown keys fall back to mode default.
    assert_eq!(
        Colormap::from_key_for_mode("mako", Mode::Fluid),
        Colormap::Mako
    );
    assert_eq!(
        Colormap::from_key_for_mode("berlin", Mode::Fluid),
        Colormap::Viridis
    );
    assert_eq!(
        Colormap::from_key_for_mode("puor", Mode::Em),
        Colormap::PuOr
    );
    assert_eq!(
        Colormap::from_key_for_mode("viridis", Mode::Em),
        Colormap::Berlin
    );
    assert_eq!(
        Colormap::from_key_for_mode("bogus", Mode::Em),
        Colormap::Berlin
    );
}

#[test]
fn material_overlays_pass_wcag_3_to_1_across_full_lut_for_every_colormap() {
    fn cr(a: [u8; 3], b: [u8; 3]) -> f64 {
        let (l1, l2) = (relative_luminance(a), relative_luminance(b));
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    for &map in Colormap::DIVERGING
        .iter()
        .chain(Colormap::SEQUENTIAL.iter())
    {
        let light = map.has_light_background();
        for (idx, &bg) in map.lut().iter().enumerate() {
            let pec_edge = apply_material_overlay(bg, MaterialKind::Pec, true, light, 0, 0, None);
            let solid_edge =
                apply_material_overlay(bg, MaterialKind::Solid, true, light, 0, 0, None);
            let diel_edge =
                apply_material_overlay(bg, MaterialKind::Dielectric, true, light, 0, 0, Some(2.25));
            assert!(
                cr(pec_edge, bg) >= 3.0,
                "{map:?}[{idx}] PEC edge contrast {:.2}:1 < 3.0",
                cr(pec_edge, bg)
            );
            assert!(
                cr(solid_edge, bg) >= 3.0,
                "{map:?}[{idx}] Solid edge contrast {:.2}:1 < 3.0",
                cr(solid_edge, bg)
            );
            assert!(
                cr(diel_edge, bg) >= 3.0,
                "{map:?}[{idx}] Dielectric edge contrast {:.2}:1 < 3.0",
                cr(diel_edge, bg)
            );
        }
        if light {
            let bg = map.lut()[128];
            let pec_fill = apply_material_overlay(bg, MaterialKind::Pec, false, light, 1, 0, None);
            assert!(
                cr(pec_fill, bg) >= 3.0,
                "{map:?} light-bg PEC fill contrast {:.2}:1 < 3.0",
                cr(pec_fill, bg)
            );
        }
    }

    // End-to-end render_field_rgba check: material edge next to bright Inferno peak (lut[255])
    // chooses dark rim and achieves >= 3.0:1 against the adjacent field pixel.
    let field = [1.0f32, 0.0, 1.0];
    let mask = [0u8, 1, 0];
    let mut rgba = [0u8; 3 * 4];
    render_field_rgba(
        Mode::Fluid,
        &field,
        3,
        1,
        Colormap::Inferno,
        FieldScale::MinMax { min: 0.0, max: 1.0 },
        Some(&mask),
        None,
        &mut rgba,
    )
    .unwrap();
    let bg_px = [rgba[0], rgba[1], rgba[2]];
    let edge_px = [rgba[4], rgba[5], rgba[6]];
    assert!(
        cr(edge_px, bg_px) >= 3.0,
        "Inferno bright-peak rendered solid edge contrast {:.2}:1 < 3.0",
        cr(edge_px, bg_px)
    );
}

#[test]
fn rejects_invalid_dimensions_and_mismatched_buffers() {
    let mut buf = [0u8; 16];
    assert_eq!(
        render_field_rgba(
            Mode::Fluid,
            &[],
            0,
            4,
            Colormap::Viridis,
            FieldScale::MinMax { min: 0.0, max: 1.0 },
            None,
            None,
            &mut buf,
        ),
        Err(RenderError::InvalidDimensions)
    );
    assert_eq!(
        render_field_rgba(
            Mode::Fluid,
            &[0.0; 3],
            2,
            2,
            Colormap::Viridis,
            FieldScale::MinMax { min: 0.0, max: 1.0 },
            None,
            None,
            &mut buf,
        ),
        Err(RenderError::FieldLengthMismatch {
            expected: 4,
            actual: 3,
        })
    );
    let mut short_buf = [0u8; 12];
    assert_eq!(
        render_field_rgba(
            Mode::Fluid,
            &[0.0; 4],
            2,
            2,
            Colormap::Viridis,
            FieldScale::MinMax { min: 0.0, max: 1.0 },
            None,
            None,
            &mut short_buf,
        ),
        Err(RenderError::OutputLengthMismatch {
            expected: 16,
            actual: 12,
        })
    );
}
