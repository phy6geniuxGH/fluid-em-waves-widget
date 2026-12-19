//! Command-sequence unit tests for pointer, touch, scroll, and keyboard traces (`c0011-input`).

use super::*;
use eframe::egui::{pos2, vec2};

fn canvas() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))
}

fn srcs() -> Vec<EmSource> {
    vec![
        EmSource {
            id: 1,
            norm_x: 0.5,
            norm_y: 0.5, // screen (200, 200)
            waveform: SourceWaveform::Sine,
            freq: 0.05,
            phase_rad: 0.0,
            amplitude: 1.0,
            ramp_steps: 0,
        },
        EmSource {
            id: 2,
            norm_x: 0.25,
            norm_y: 0.75, // screen (100, 100)
            waveform: SourceWaveform::GaussianPulse,
            freq: 0.05,
            phase_rad: 0.0,
            amplitude: 1.0,
            ramp_steps: 0,
        },
    ]
}

fn go(r: &mut InputResolver, ev: InputEvent, mode: Mode, s: &[EmSource]) -> ResolvedFrame {
    r.resolve(ev, mode, canvas(), s, false, false, true)
}

fn md(x: f32, y: f32, button: MouseButton, mods: Modifiers) -> InputEvent {
    InputEvent::MouseDown {
        pos: pos2(x, y),
        button,
        mods,
    }
}

fn mm(x: f32, y: f32, mods: Modifiers) -> InputEvent {
    InputEvent::MouseMove {
        pos: pos2(x, y),
        mods,
    }
}

fn mu(x: f32, y: f32, button: MouseButton, mods: Modifiers) -> InputEvent {
    InputEvent::MouseUp {
        pos: pos2(x, y),
        button,
        mods,
    }
}

#[test]
fn fluid_pointer_trace_stroke_solid_shift_erase_and_scroll_clamp() {
    let mut r = InputResolver::default();
    let plain = Modifiers::default();
    let shift = Modifiers {
        shift: true,
        ..plain
    };

    let f1 = go(
        &mut r,
        md(40., 40., MouseButton::Primary, plain),
        Mode::Fluid,
        &[],
    );
    assert_eq!(
        f1.commands,
        vec![SimCommand::FluidStroke {
            x0: 0.1,
            y0: 0.9,
            x1: 0.1,
            y1: 0.9,
            radius_cells: 8,
            dye: 1.0,
        }]
    );
    assert!(!r.probe_visible(true, true));

    let f2 = go(&mut r, mm(80., 120., plain), Mode::Fluid, &[]);
    assert_eq!(
        f2.commands,
        vec![SimCommand::FluidStroke {
            x0: 0.1,
            y0: 0.9,
            x1: 0.2,
            y1: 0.7,
            radius_cells: 8,
            dye: 1.0,
        }]
    );
    go(
        &mut r,
        mu(80., 120., MouseButton::Primary, plain),
        Mode::Fluid,
        &[],
    );
    assert!(r.probe_visible(true, true));

    let solid = go(
        &mut r,
        md(200., 200., MouseButton::Secondary, plain),
        Mode::Fluid,
        &[],
    );
    assert_eq!(
        solid.commands,
        vec![SimCommand::PaintFluidSolid {
            x: 0.5,
            y: 0.5,
            radius_cells: 8,
        }]
    );

    let erase = go(&mut r, mm(220., 200., shift), Mode::Fluid, &[]);
    assert_eq!(
        erase.commands,
        vec![SimCommand::EraseFluid {
            x: 0.55,
            y: 0.5,
            radius_cells: 8,
        }]
    );

    for _ in 0..20 {
        let ev = InputEvent::Scroll {
            pos: pos2(200., 200.),
            delta_y: -1.0,
            mods: plain,
        };
        go(&mut r, ev, Mode::Fluid, &[]);
    }
    assert_eq!(r.brush_radius, 2);
    for _ in 0..30 {
        let ev = InputEvent::Scroll {
            pos: pos2(200., 200.),
            delta_y: 1.0,
            mods: plain,
        };
        go(&mut r, ev, Mode::Fluid, &[]);
    }
    assert_eq!(r.brush_radius, 32);
}

#[test]
fn em_pointer_trace_source_click_drag_scroll_dielectric_pec_and_erase() {
    let mut r = InputResolver::default();
    let s = srcs();
    let plain = Modifiers::default();
    let ctrl = Modifiers {
        ctrl: true,
        ..plain
    };
    let shift_ctrl = Modifiers {
        shift: true,
        ctrl: true,
        alt: false,
    };

    // Click <= 4 px on source 1 (200, 200) -> toggles waveform.
    go(
        &mut r,
        md(205., 200., MouseButton::Primary, plain),
        Mode::Em,
        &s,
    );
    go(&mut r, mm(207., 201., plain), Mode::Em, &s);
    let up = go(
        &mut r,
        mu(207., 201., MouseButton::Primary, plain),
        Mode::Em,
        &s,
    );
    assert_eq!(
        up.commands,
        vec![SimCommand::ToggleEmSourceWaveform { id: 1 }]
    );

    // Drag source 1 > 4 px -> MoveEmSource, no toggle on release.
    go(
        &mut r,
        md(200., 200., MouseButton::Primary, plain),
        Mode::Em,
        &s,
    );
    let mv = go(&mut r, mm(240., 200., plain), Mode::Em, &s);
    assert_eq!(
        mv.commands,
        vec![SimCommand::MoveEmSource {
            id: 1,
            x: 0.6,
            y: 0.5
        }]
    );
    assert!(go(
        &mut r,
        mu(240., 200., MouseButton::Primary, plain),
        Mode::Em,
        &s
    )
    .commands
    .is_empty());

    // Click empty cell -> PlaceEmSource.
    go(
        &mut r,
        md(300., 300., MouseButton::Primary, plain),
        Mode::Em,
        &s,
    );
    let placed = go(
        &mut r,
        mu(300., 300., MouseButton::Primary, plain),
        Mode::Em,
        &s,
    );
    assert_eq!(
        placed.commands,
        vec![SimCommand::PlaceEmSource {
            x: 0.75,
            y: 0.25,
            waveform: SourceWaveform::Sine,
            freq: DEFAULT_EM_SOURCE_FREQ,
            phase_rad: 0.0,
        }]
    );

    // Scroll over source 2 -> freq; scroll away -> brush radius.
    let sc_src = go(
        &mut r,
        InputEvent::Scroll {
            pos: pos2(110., 100.),
            delta_y: 1.0,
            mods: plain,
        },
        Mode::Em,
        &s,
    );
    assert_eq!(
        sc_src.commands,
        vec![SimCommand::AdjustEmSourceFreq {
            id: 2,
            factor: FREQ_SCROLL_UP,
        }]
    );
    assert_eq!(sc_src.actions, vec![UiAction::ShowSourceFreqPill(2)]);

    let sc_bg = go(
        &mut r,
        InputEvent::Scroll {
            pos: pos2(350., 350.),
            delta_y: 1.0,
            mods: plain,
        },
        Mode::Em,
        &s,
    );
    assert_eq!(sc_bg.actions, vec![UiAction::ShowBrushRadiusPill(10)]);

    // Right-drag = Dielectric; Ctrl+Right-drag = PEC; Shift+Right-drag = EraseEm.
    let diel = go(
        &mut r,
        md(300., 200., MouseButton::Secondary, plain),
        Mode::Em,
        &s,
    );
    assert_eq!(
        diel.commands,
        vec![SimCommand::PaintDielectric {
            x: 0.75,
            y: 0.5,
            radius_cells: 10,
            eps_r: 2.25,
        }]
    );
    let pec = go(
        &mut r,
        md(300., 200., MouseButton::Secondary, ctrl),
        Mode::Em,
        &s,
    );
    assert_eq!(
        pec.commands,
        vec![SimCommand::PaintPec {
            x: 0.75,
            y: 0.5,
            radius_cells: 10,
        }]
    );
    let erase = go(
        &mut r,
        md(300., 200., MouseButton::Secondary, shift_ctrl),
        Mode::Em,
        &s,
    );
    assert_eq!(
        erase.commands,
        vec![SimCommand::EraseEm {
            x: 0.75,
            y: 0.5,
            radius_cells: 10,
        }]
    );
}

#[test]
fn touch_traces_tap_drag_before_deadline_and_long_press_after_deadline() {
    let mut r = InputResolver::default();
    let s = srcs();
    let td = |x, y, time| InputEvent::TouchDown {
        pos: pos2(x, y),
        time,
    };
    let tm = |x, y, time| InputEvent::TouchMove {
        pos: pos2(x, y),
        time,
    };
    let tu = |x, y, time| InputEvent::TouchUp {
        pos: pos2(x, y),
        time,
    };

    // Fluid tap (< 350 ms, <= 8 px) -> FluidBurst.
    go(&mut r, td(200., 200., 1.0), Mode::Fluid, &[]);
    let burst = go(&mut r, tu(202., 201., 1.1), Mode::Fluid, &[]);
    assert!(matches!(
        burst.commands.as_slice(),
        [SimCommand::FluidBurst { .. }]
    ));

    // Cross > 8 px BEFORE 350 ms -> Left-drag (FluidStroke), not long-press.
    go(&mut r, td(100., 200., 2.0), Mode::Fluid, &[]);
    let early = go(&mut r, tm(120., 200., 2.1), Mode::Fluid, &[]);
    assert!(!r.touch_long_press_active());
    assert!(matches!(
        early.commands.as_slice(),
        [SimCommand::FluidStroke { .. }]
    ));
    go(&mut r, tu(120., 200., 2.5), Mode::Fluid, &[]);

    // Stationary >= 350 ms -> Right-drag (PaintDielectric in EM, PaintPec when toggled).
    go(&mut r, td(300., 200., 3.0), Mode::Em, &s);
    let lp = go(
        &mut r,
        InputEvent::TouchHoldTick { time: 3.4 },
        Mode::Em,
        &s,
    );
    assert!(r.touch_long_press_active());
    assert!(matches!(
        lp.commands.as_slice(),
        [SimCommand::PaintDielectric { .. }]
    ));
    go(&mut r, tu(300., 200., 3.5), Mode::Em, &s);

    r.em_pec_brush = true;
    go(&mut r, td(300., 200., 4.0), Mode::Em, &s);
    let lp_pec = go(&mut r, tm(304., 200., 4.4), Mode::Em, &s);
    assert!(matches!(
        lp_pec.commands.as_slice(),
        [SimCommand::PaintPec { .. }]
    ));
}

#[test]
fn keyboard_shortcuts_and_escape_priority() {
    let mut r = InputResolver::default();
    let c = canvas();
    assert_eq!(
        go(
            &mut r,
            InputEvent::Key(KeyEvent::ModeSwitch),
            Mode::Fluid,
            &[]
        )
        .commands,
        vec![SimCommand::SwitchMode(Mode::Em)]
    );
    assert_eq!(
        go(&mut r, InputEvent::Key(KeyEvent::Reset), Mode::Fluid, &[]).commands,
        vec![SimCommand::Reset]
    );
    assert_eq!(
        go(
            &mut r,
            InputEvent::Key(KeyEvent::Preset(1)),
            Mode::Fluid,
            &[]
        )
        .commands,
        vec![SimCommand::LoadPreset(PresetId::VonKarman)]
    );
    assert_eq!(
        go(&mut r, InputEvent::Key(KeyEvent::Preset(5)), Mode::Em, &[]).commands,
        vec![SimCommand::LoadPreset(PresetId::PhasedArray)]
    );
    for (k, expected) in [
        (KeyEvent::PausePlay, UiAction::TogglePause),
        (KeyEvent::SingleStep, UiAction::SingleStep),
        (KeyEvent::SpeedDown, UiAction::SpeedDown),
        (KeyEvent::SpeedUp, UiAction::SpeedUp),
        (KeyEvent::ExpandToggle, UiAction::ToggleExpand),
        (KeyEvent::PinToggle, UiAction::TogglePin),
        (KeyEvent::ProbeToggle, UiAction::ToggleProbe),
        (KeyEvent::ColormapCycle, UiAction::CycleColormap),
        (KeyEvent::ThemeToggle, UiAction::ToggleTheme),
    ] {
        assert_eq!(
            go(&mut r, InputEvent::Key(k), Mode::Fluid, &[]).actions,
            vec![expected]
        );
    }
    go(
        &mut r,
        InputEvent::Key(KeyEvent::WaveformToggle),
        Mode::Em,
        &[],
    );
    assert_eq!(r.em_waveform, SourceWaveform::GaussianPulse);

    // Escape priority: active drag -> popover -> hide (only if tray available).
    go(
        &mut r,
        md(200., 200., MouseButton::Primary, Modifiers::default()),
        Mode::Fluid,
        &[],
    );
    assert!(r.is_dragging());
    let e1 = r.resolve(
        InputEvent::Key(KeyEvent::Escape),
        Mode::Fluid,
        c,
        &[],
        false,
        true,
        true,
    );
    assert!(!r.is_dragging() && e1.actions.is_empty());

    let e2 = r.resolve(
        InputEvent::Key(KeyEvent::Escape),
        Mode::Fluid,
        c,
        &[],
        false,
        true,
        true,
    );
    assert_eq!(e2.actions, vec![UiAction::ClosePopover]);

    let e3 = r.resolve(
        InputEvent::Key(KeyEvent::Escape),
        Mode::Fluid,
        c,
        &[],
        false,
        false,
        false,
    );
    assert!(e3.actions.is_empty());

    let e4 = r.resolve(
        InputEvent::Key(KeyEvent::Escape),
        Mode::Fluid,
        c,
        &[],
        false,
        false,
        true,
    );
    assert_eq!(e4.actions, vec![UiAction::HideToTray]);
}

#[test]
fn consumed_release_mixed_buttons_coalesced_moves_and_outside_bounds() {
    let mut r = InputResolver::default();
    let c = canvas();
    let s = srcs();
    let plain = Modifiers::default();

    // 1. Canvas press -> consumed release over chrome -> return to canvas produces no paint.
    go(
        &mut r,
        md(200., 200., MouseButton::Primary, plain),
        Mode::Fluid,
        &[],
    );
    let rel = r.resolve(
        mu(10., 10., MouseButton::Primary, plain),
        Mode::Fluid,
        c,
        &[],
        true,
        false,
        true,
    );
    assert!(rel.commands.is_empty() && !r.is_dragging());
    assert!(go(&mut r, mm(210., 210., plain), Mode::Fluid, &[])
        .commands
        .is_empty());

    // Consumed touch release also cancels without tap burst; consumed non-global key is ignored.
    go(
        &mut r,
        InputEvent::TouchDown {
            pos: pos2(200., 200.),
            time: 1.0,
        },
        Mode::Fluid,
        &[],
    );
    let trel = r.resolve(
        InputEvent::TouchUp {
            pos: pos2(10., 10.),
            time: 1.1,
        },
        Mode::Fluid,
        c,
        &[],
        true,
        false,
        true,
    );
    assert!(trel.commands.is_empty() && !r.is_dragging());
    let ckey = r.resolve(
        InputEvent::Key(KeyEvent::Reset),
        Mode::Fluid,
        c,
        &[],
        true,
        false,
        true,
    );
    assert!(ckey.commands.is_empty());

    // 2. Mixed buttons: secondary release during primary press does not toggle or end drag.
    go(
        &mut r,
        md(200., 200., MouseButton::Primary, plain),
        Mode::Em,
        &s,
    );
    let wrong_up = go(
        &mut r,
        mu(200., 200., MouseButton::Secondary, plain),
        Mode::Em,
        &s,
    );
    assert!(wrong_up.commands.is_empty() && r.is_dragging());
    // Coalesced distant release (> 4 px without intermediate move) moves source instead of toggling.
    let far_up = go(
        &mut r,
        mu(260., 200., MouseButton::Primary, plain),
        Mode::Em,
        &s,
    );
    assert_eq!(
        far_up.commands,
        vec![SimCommand::MoveEmSource {
            id: 1,
            x: 0.65,
            y: 0.5
        }]
    );

    // 3. Outside starts and scrolls are rejected on all 4 edges; captured drags still clamp.
    for out_pos in [
        pos2(-1., 200.),
        pos2(401., 200.),
        pos2(200., -1.),
        pos2(200., 401.),
    ] {
        let d = go(
            &mut r,
            md(out_pos.x, out_pos.y, MouseButton::Primary, plain),
            Mode::Fluid,
            &[],
        );
        assert!(d.commands.is_empty() && !r.is_dragging());
        let sc = go(
            &mut r,
            InputEvent::Scroll {
                pos: out_pos,
                delta_y: 1.0,
                mods: plain,
            },
            Mode::Fluid,
            &[],
        );
        assert!(sc.actions.is_empty() && r.brush_radius == 8);
    }
    go(
        &mut r,
        md(200., 200., MouseButton::Primary, plain),
        Mode::Fluid,
        &[],
    );
    let clamped = go(&mut r, mm(450., -50., plain), Mode::Fluid, &[]);
    assert_eq!(
        clamped.commands,
        vec![SimCommand::FluidStroke {
            x0: 0.5,
            y0: 0.5,
            x1: 1.0,
            y1: 1.0,
            radius_cells: 8,
            dye: 1.0
        }]
    );
}
