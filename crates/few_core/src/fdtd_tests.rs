use super::*;

fn energy(sim: &Fdtd, hx_old: &[f32], hy_old: &[f32]) -> f64 {
    let electric: f64 = sim
        .ez
        .iter()
        .zip(&sim.eps)
        .map(|(e, eps)| f64::from(eps * e * e))
        .sum();
    let magnetic: f64 = sim
        .hx
        .iter()
        .zip(hx_old)
        .chain(sim.hy.iter().zip(hy_old))
        .map(|(now, old)| f64::from(now * old * sim.mu))
        .sum();
    0.5 * (electric + magnetic)
}

#[test]
fn pt_e03_periodic_source_free_energy_is_bounded() {
    let (w, h) = (96, 96);
    let eps = vec![1.0; w * h];
    let mut sim = Fdtd::new(w, h, 0.5, &eps, 1.0, false, false).unwrap();
    let ez = (0..h)
        .flat_map(|y| {
            (0..w).map(move |x| {
                (-(((x as f32 - 48.).powi(2) + (y as f32 - 48.).powi(2)) / 72.)).exp()
            })
        })
        .collect::<Vec<_>>();
    sim.set_ez(&ez).unwrap();
    let (hx, hy) = (sim.hx.clone(), sim.hy.clone());
    sim.advance_h();
    let initial = energy(&sim, &hx, &hy);
    assert!(initial > 0.);
    let mut max_drift = 0.0f64;
    for _ in 0..2000 {
        let oldx = sim.hx.clone();
        let oldy = sim.hy.clone();
        sim.advance_e(&[]);
        sim.advance_h();
        let u = energy(&sim, &oldx, &oldy);
        max_drift = max_drift.max((u / initial - 1.).abs());
    }
    assert!(max_drift <= 1e-4, "PT-E03 energy drift {max_drift}");
}

#[test]
fn pt_e04_rejects_courant_limit_from_fastest_cell() {
    let (w, h) = (32, 32);
    let mut eps = vec![1.0; w * h];
    eps[12 * w + 19] = 0.25;
    let limit = 0.25f32.sqrt() / std::f32::consts::SQRT_2;
    for dt in [limit, 0.99 * limit] {
        assert!(Fdtd::new(w, h, dt, &eps, 1., false, false).is_ok());
    }
    for dt in [1.001 * limit, 0., -1., f32::NAN, f32::INFINITY] {
        assert!(Fdtd::new(w, h, dt, &eps, 1., false, false).is_err());
    }
}

#[test]
fn pt_e01_phase_speed_matches_three_materials() {
    for (material, mu) in [(1.0, 1.0), (4.0, 1.0), (1.0, 2.0)] {
        let mut sim = Fdtd::new(256, 8, 0.5, &vec![material; 256 * 8], mu, false, false).unwrap();
        let mode = (0..256)
            .map(|x| (std::f32::consts::TAU * x as f32 / 32.).cos())
            .collect::<Vec<_>>();
        sim.set_ez(
            &(0..8)
                .flat_map(|_| mode.iter().copied())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let coefficient = |f: &[f32]| {
            f.chunks(256)
                .map(|row| row.iter().zip(&mode).map(|(a, b)| a * b).sum::<f32>() / 256.)
                .sum::<f32>()
                / 8.
        };
        let mut prev = coefficient(sim.ez());
        let mut crosses = Vec::new();
        let steps = (8.0 * 32.0 / (0.5 * (material * mu).sqrt().recip())) as usize;
        for n in 0..steps {
            sim.step(&[]);
            let cur = coefficient(sim.ez());
            if prev > 0. && cur <= 0. {
                crosses.push(n as f32 + prev / (prev - cur));
            }
            prev = cur;
        }
        assert!(crosses.len() >= 7);
        let mean =
            crosses.windows(2).map(|p| p[1] - p[0]).sum::<f32>() / (crosses.len() - 1) as f32;
        let speed = 32.0 / (0.5 * mean);
        let target = (material * mu).sqrt().recip();
        assert!(
            (speed / target - 1.).abs() <= 0.02,
            "speed={speed} target={target}"
        );
    }
}

#[test]
fn pt_e02_normal_incidence_pml_reflection_is_below_minus_40_db() {
    fn trace(w: usize) -> Vec<f32> {
        let mut sim = Fdtd::new(w, 8, 0.5, &vec![1.0; w * 8], 1.0, true, false).unwrap();
        let sources = (0..8)
            .map(|y| PointSource {
                x: 80,
                y,
                freq: 1.0 / 24.0,
                phase_rad: 0.0,
                amplitude: 1.0,
                ramp_steps: 0,
                gaussian_sigma_steps: Some(24.0),
                gaussian_center_step: 100.0,
                repeat_steps: None,
            })
            .collect::<Vec<_>>();
        let mut signal = vec![0.0; 921];
        for sample in &mut signal {
            sim.step(&sources);
            *sample = sim.ez[4 * w + 160];
        }
        signal
    }
    let near = trace(320);
    let far = trace(640);
    let incident = far[180..341].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let returned = near[720..921]
        .iter()
        .zip(&far[720..921])
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(incident > 1e-3);
    let db = 20.0 * (returned / incident).log10();
    println!("PT-E02 measured {db} dB; target below -40 dB");
    assert!(db < -40.0, "PML reflection {db} dB");
}

#[test]
fn pt_e06_heterogeneous_pml_decay_has_bounded_work_balance() {
    let (w, h) = (128, 128);
    let mut eps = vec![1.0; w * h];
    let mut pec = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            if (x as isize - 74).pow(2) + (y as isize - 64).pow(2) <= 100 {
                eps[y * w + x] = 4.0;
            }
            if (88..=90).contains(&x) && (44..=84).contains(&y) {
                pec[y * w + x] = 1;
            }
        }
    }
    let mut sim = Fdtd::new(w, h, 0.5, &eps, 1.0, true, true).unwrap();
    sim.set_materials(&eps, &pec).unwrap();
    let ez = (0..h)
        .flat_map(|y| {
            (0..w).map(move |x| {
                let r2 = (x as f32 - 48.).powi(2) + (y as f32 - 64.).powi(2);
                if r2 <= 400. {
                    (-r2 / 50.).exp()
                } else {
                    0.
                }
            })
        })
        .collect::<Vec<_>>();
    sim.set_ez(&ez).unwrap();
    let z = vec![0.; w * h];
    sim.advance_h();
    let u0 = energy(&sim, &z, &z);
    assert!(u0 > 0.);
    let mut hx_prev = z.clone();
    let mut hy_prev = z.clone();
    let mut work = 0.0f64;
    let mut max_drift = 0.0f64;
    let mut max_gain = 0.0f64;
    let mut last_u = u0;
    let mut last_balance = u0;
    let rate = |d: f32| {
        let depth = (24.0 - d).max(d - 103.0).max(0.);
        -4.0 * (1.0e-6f32).ln() * (depth / 24.0).powi(3) / 48.0
    };
    let ax = (0..w).map(|x| rate(x as f32)).collect::<Vec<_>>();
    let ay = (0..h).map(|y| rate(y as f32)).collect::<Vec<_>>();
    let ahx = (0..h).map(|y| rate(y as f32 + 0.5)).collect::<Vec<_>>();
    let ahy = (0..w).map(|x| rate(x as f32 + 0.5)).collect::<Vec<_>>();
    for _ in 0..3000 {
        let (ex, ey, hx, hy) = (
            sim.ezx.clone(),
            sim.ezy.clone(),
            sim.hx.clone(),
            sim.hy.clone(),
        );
        sim.advance_e(&[]);
        sim.advance_h();
        let u = energy(&sim, &hx, &hy);
        let mut ework = 0.0f64;
        let mut hwork = 0.0f64;
        for k in 0..w * h {
            let x = k % w;
            let y = k / w;
            let exb = f64::from((ex[k] + sim.ezx[k]) * 0.5);
            let eyb = f64::from((ey[k] + sim.ezy[k]) * 0.5);
            ework +=
                f64::from(eps[k]) * (exb + eyb) * (f64::from(ax[x]) * exb + f64::from(ay[y]) * eyb);
            let hxbar = f64::from((hx_prev[k] + 2.0 * hx[k] + sim.hx[k]) * 0.25);
            let hybar = f64::from((hy_prev[k] + 2.0 * hy[k] + sim.hy[k]) * 0.25);
            hwork += f64::from(ahx[y] * hx[k]) * hxbar + f64::from(ahy[x] * hy[k]) * hybar;
        }
        work += f64::from(sim.dt) * (ework + hwork);
        let balance = u + work;
        assert!(
            balance <= last_balance * (1.0 + 1e-5),
            "balance grew: {balance} > {last_balance}"
        );
        assert!(u <= u0 * (1.0 + 1e-5), "energy grew: {u} > {u0}");
        max_drift = max_drift.max((balance / u0 - 1.0).abs());
        max_gain = max_gain.max(u - last_u);
        last_balance = balance;
        last_u = u;
        hx_prev = hx;
        hy_prev = hy;
    }
    assert!(max_drift <= 1e-4, "work balance drift={max_drift}");
    assert!(last_u < 0.1 * u0, "remaining energy {}", last_u / u0);
    println!(
        "PT-E06 measured work drift={max_drift}, largest energy rise={max_gain}, remaining={}",
        last_u / u0
    );
}

#[test]
fn pt_r01_em_fields_are_identical_with_one_and_four_rayon_workers() {
    let pool1 = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let pool4 = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let (w, h) = (96, 96);
    let eps = vec![1.0; w * h];
    let mut one = Fdtd::new(w, h, 0.5, &eps, 1.0, true, true).unwrap();
    let mut four = Fdtd::new(w, h, 0.5, &eps, 1.0, true, true).unwrap();
    let initial = (0..w * h)
        .map(|k| {
            let x = (k % w) as f32;
            let y = (k / w) as f32;
            (-((x - 48.).powi(2) + (y - 48.).powi(2)) / 72.).exp()
        })
        .collect::<Vec<_>>();
    one.set_ez(&initial).unwrap();
    four.set_ez(&initial).unwrap();
    let source = [PointSource {
        x: 32,
        y: 48,
        freq: 0.05,
        phase_rad: 0.3,
        amplitude: 1.2,
        ramp_steps: 32,
        gaussian_sigma_steps: None,
        gaussian_center_step: 0.,
        repeat_steps: None,
    }];
    for _ in 0..100 {
        pool1.install(|| one.step(&source));
        pool4.install(|| four.step(&source));
        for (a, b) in [
            (&one.ez, &four.ez),
            (&one.ezx, &four.ezx),
            (&one.ezy, &four.ezy),
            (&one.hx, &four.hx),
            (&one.hy, &four.hy),
        ] {
            assert!(a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits()));
        }
    }
}

#[test]
fn point_source_scales_amplitude_ramp_and_repeats_gaussian_pulses() {
    let sine = PointSource {
        x: 0,
        y: 0,
        freq: 0.25,
        phase_rad: 0.0,
        amplitude: 2.0,
        ramp_steps: 4,
        gaussian_sigma_steps: None,
        gaussian_center_step: 0.0,
        repeat_steps: None,
    };
    let expected = 0.5 * (std::f32::consts::FRAC_PI_4).sin();
    assert!((sine.value(1, 0.5) - expected).abs() < 1e-6);
    assert!((sine.value(6, 0.5) + 2.0).abs() < 1e-6);
    let pulse = PointSource {
        freq: 1.0 / 14.0,
        amplitude: 1.0,
        ramp_steps: 0,
        gaussian_sigma_steps: Some(18.0),
        gaussian_center_step: 2.0,
        repeat_steps: Some(8),
        ..sine
    };
    assert!((pulse.value(2, 0.5) - pulse.value(10, 0.5)).abs() < 1e-7);
}
