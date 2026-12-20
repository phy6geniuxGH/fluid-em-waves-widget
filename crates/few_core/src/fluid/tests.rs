use super::*;
use std::f32::consts::PI;

#[test]
fn fast_trace_stops_at_first_solid() {
    let mut f = Fluid::new(12, 8, false).unwrap();
    for k in 0..96 {
        f.domain.solid[k] = u8::from(k % 12 == 5);
        f.u[k] = 80.;
        f.dye[k] = if k % 12 < 5 { 1. } else { 0. };
    }
    f.rebuild();
    f.advect_dye();
    assert!(f
        .dye
        .chunks(12)
        .all(|row| row[5..].iter().all(|v| *v == 0.)));
}

#[test]
fn engine_stroke_drives_flow_and_advects_dye() {
    use crate::{
        command::{Mode, ResolutionTier, SimCommand, TickBatch},
        Field, SimulationEngine,
    };
    let mut engine = SimulationEngine::new(Mode::Fluid, ResolutionTier::Low);
    engine
        .apply_batch(&TickBatch {
            tick: 0,
            commands: vec![SimCommand::FluidStroke {
                x0: 0.25,
                y0: 0.5,
                x1: 0.75,
                y1: 0.5,
                radius_cells: 4,
                dye: 1.,
            }],
        })
        .unwrap();
    let mid = engine.probe(0.5, 0.5).unwrap();
    assert_eq!((mid.dye, mid.speed), (1., MAX_SPEED));
    let before = engine.field(Field::Dye).unwrap().values.to_vec();
    engine.step();
    assert_ne!(before, engine.field(Field::Dye).unwrap().values);
    assert!(engine
        .field(Field::Pressure)
        .unwrap()
        .values
        .iter()
        .any(|v| v.abs() > 0.));
}

fn stats(f: &Fluid) -> (f64, f32) {
    let (mut total, mut peak, mut n) = (0., 0f32, 0.);
    for (&m, v) in f.domain.solid.iter().zip(f.divergence()) {
        if m == 0 {
            total += (v as f64).powi(2);
            peak = peak.max(v.abs());
            n += 1.;
        }
    }
    ((total / n).sqrt(), peak)
}

#[test]
fn pt_f01_periodic() {
    let mut f = Fluid::new(64, 64, true).unwrap();
    for (k, u) in f.u.iter_mut().enumerate() {
        *u = (PI * (k % 64) as f32 / 4.).sin();
    }
    let before = stats(&f).0;
    f.project(SWEEPS);
    let after = stats(&f).0;
    println!(
        "build {:?} PT-F01 measured {before} -> {after}",
        std::env::current_exe()
    );
    assert!(before > 0.5 && after <= 1e-3);
}

fn stress() -> Fluid {
    let mut f = Fluid::new(32, 32, false).unwrap();
    f.confinement = 0.2;
    f
}
fn inject(f: &mut Fluid, seed: &mut u32, n: usize) {
    let mut coord = || {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 27) as usize
    };
    let (a, b) = [
        (MAX_SPEED, 0.),
        (0., MAX_SPEED),
        (-MAX_SPEED, 0.),
        (0., -MAX_SPEED),
    ][n % 4];
    f.brush(coord(), coord(), a, b, MAX_RADIUS, 1.);
}

#[test]
fn pt_f02_max_brush() {
    let mut f = stress();
    let mut seed = 42;
    let start = std::time::Instant::now();
    for n in 0..10000 {
        inject(&mut f, &mut seed, n);
        f.step();
        for field in [&f.u, &f.v, &f.dye, &f.pressure.q, &f.speed] {
            assert!(field.iter().all(|v| v.is_finite()), "step {n}");
        }
    }
    println!(
        "build {:?} PT-F02 measured {:?} speed={MAX_SPEED} radius={MAX_RADIUS} dye=1",
        std::env::current_exe(),
        start.elapsed()
    );
}

#[test]
fn pt_f03_wall() {
    let mut f = Fluid::new(64, 48, false).unwrap();
    for k in 0..f.u.len() {
        f.domain.solid[k] = u8::from(k % 64 == 32);
        f.dye[k] = if k % 64 < 32 { 1. } else { 0. };
    }
    f.rebuild();
    for _ in 0..100 {
        for row in f.u.as_chunks_mut::<64>().0 {
            row[30..32].fill(2.);
        }
        f.step();
        for k in 0..f.u.len() {
            if !f.domain.west[k] {
                assert_eq!(f.u[k], 0.);
            }
            if !f.domain.south[k] {
                assert_eq!(f.v[k], 0.);
            }
            if k % 64 > 32 {
                assert!(f.dye[k].abs() <= 1e-6);
            }
        }
    }
    assert!(f.dye[0] > 0.9);
}

fn cylinder() -> Fluid {
    let mut f = Fluid::new(256, 256, false).unwrap();
    f.confinement = 0.2;
    for k in 0..f.u.len() {
        let (x, y) = ((k % 256) as f32, (k / 256) as f32);
        f.domain.solid[k] = u8::from((x - 64.).powi(2) + (y - 128.).powi(2) <= 256.);
        let gaussian = |cx: f32| (-((x - cx).powi(2) + (y - 127.5).powi(2)) / 128.).exp();
        f.u[k] = (PI * x / 16.).sin() + 2. * gaussian(104.);
        f.v[k] = (PI * y / 16.).sin();
        f.dye[k] = gaussian(103.5);
    }
    f.rebuild();
    f
}

fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()
        .unwrap()
}
#[test]
fn pt_f04_cylinder() {
    assert_eq!(SWEEPS, 100);
    for threads in [1, 4] {
        let mut f = cylinder();
        pool(threads).install(|| {
            f.advect_velocity();
            f.confine();
            let (initial, peak) = stats(&f);
            f.project(SWEEPS);
            f.advect_dye();
            let (rms, maximum) = stats(&f);
            println!(
                "build {:?} PT-F04 measured threads={threads} {initial} {peak} -> {rms} {maximum}",
                std::env::current_exe()
            );
            assert!((0.19..=0.21).contains(&initial) && (1.30..=1.40).contains(&peak));
            assert!(
                rms <= 0.042 && rms <= 0.21 * initial && maximum <= 0.2 && maximum <= 0.15 * peak
            );
        });
    }
}

#[test]
fn pt_r01_replay() {
    let (one, four) = (pool(1), pool(4));
    let (mut a, mut b) = (stress(), stress());
    // Exercise the parallel path even though production uses serial on small grids.
    a.parallel = true;
    b.parallel = true;
    let (mut sa, mut sb) = (42, 42);
    for n in 0..100 {
        inject(&mut a, &mut sa, n);
        inject(&mut b, &mut sb, n);
        one.install(|| a.step());
        four.install(|| b.step());
        for c in [
            Component::U,
            Component::V,
            Component::Pressure,
            Component::Dye,
            Component::Speed,
        ] {
            assert!(
                a.field(c)
                    .values
                    .iter()
                    .zip(b.field(c).values)
                    .all(|(x, y)| x.to_bits() == y.to_bits()),
                "step {n}, {c:?}"
            );
        }
    }
}

#[test]
fn narrow_and_isolated() {
    for (w, h) in [(1, 1), (1, 5), (3, 1), (11, 7)] {
        let mut f = Fluid::new(w, h, false).unwrap();
        f.brush(0, 0, 4., 0., 2, 1.);
        f.step();
        assert!(stats(&f).0 < 0.01);
    }
    assert!(Fluid::new(3, 2, true).is_err());
}

// Reproducible experiment for FEW-17. Time only advancing, then measure residual.
#[test]
fn pressure_start_comparison() {
    pool(8).install(|| {
        for warm in [false, true] {
            let mut f = cylinder();
            let mut sum = 0.;
            let mut times = Vec::new();
            for n in 0..40 {
                let start = std::time::Instant::now();
                f.advance(warm, super::SWEEPS);
                if n >= 8 {
                    times.push(start.elapsed());
                    sum += stats(&f).0;
                }
            }
            times.sort_unstable();
            println!(
                "build {:?} measured warm={warm} mean divergence={} median={:?} p95={:?}",
                std::env::current_exe(),
                sum / 32.,
                (times[15] + times[16]) / 2,
                times[30]
            );
            assert!(sum.is_finite());
        }
    });
}

#[test]
fn blocked_projection_matches_serial_across_band_boundaries() {
    pool(8).install(|| {
        for (w, h, wrap) in [(256, 256, true), (129, 139, false)] {
            let mut a = Fluid::new_with_boundaries(w, h, wrap, false).unwrap();
            let mut b = Fluid::new_with_boundaries(w, h, wrap, false).unwrap();
            b.parallel = false;
            for f in [&mut a, &mut b] {
                for y in 25..74 {
                    f.domain.solid[y * w + 17] = 1;
                }
                f.rebuild();
                f.brush(1, 32, 1.5, 0.8, 9, 1.);
                f.brush(20, 65, -1.2, 0.4, 8, 0.7);
                f.brush(w - 1, h - 1, 0.5, -1., 7, 0.2);
                f.confinement = 0.25;
            }
            for (warm, sweeps) in [(false, 5), (false, 13), (true, 100), (false, 100)] {
                a.advance(warm, sweeps);
                b.advance(warm, sweeps);
                for c in [
                    Component::Pressure,
                    Component::U,
                    Component::V,
                    Component::Speed,
                    Component::Dye,
                ] {
                    assert!(
                        a.field(c)
                            .values
                            .iter()
                            .zip(b.field(c).values)
                            .all(|(x, y)| x.to_bits() == y.to_bits()),
                        "{w}x{h} {sweeps} {c:?}"
                    );
                }
            }
        }
    });
}
