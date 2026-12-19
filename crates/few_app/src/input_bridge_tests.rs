//! Dedicated per-mapping unit tests for `input_bridge` (`c0012-input_bridge`).

use super::*;
use eframe::egui::{pos2, vec2, MouseWheelSource, MouseWheelUnit, TouchDeviceId, TouchId};

fn canvas() -> Rect {
    Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 400.0))
}

#[test]
fn maps_primary_and_secondary_buttons_with_shift_ctrl_alt_modifiers() {
    let mod_cases = [
        (
            egui::Modifiers::NONE,
            Modifiers {
                shift: false,
                ctrl: false,
                alt: false,
            },
        ),
        (
            egui::Modifiers {
                shift: true,
                ..Default::default()
            },
            Modifiers {
                shift: true,
                ctrl: false,
                alt: false,
            },
        ),
        (
            egui::Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                shift: false,
                ctrl: true,
                alt: false,
            },
        ),
        (
            egui::Modifiers {
                command: true,
                ..Default::default()
            },
            Modifiers {
                shift: false,
                ctrl: true,
                alt: false,
            },
        ),
        (
            egui::Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                shift: false,
                ctrl: false,
                alt: true,
            },
        ),
    ];
    for (ebtn, expected_btn) in [
        (PointerButton::Primary, MouseButton::Primary),
        (PointerButton::Secondary, MouseButton::Secondary),
    ] {
        for (emods, expected_mods) in mod_cases {
            let down = Event::PointerButton {
                pos: pos2(50.0, 60.0),
                button: ebtn,
                pressed: true,
                modifiers: emods,
            };
            let up = Event::PointerButton {
                pos: pos2(55.0, 65.0),
                button: ebtn,
                pressed: false,
                modifiers: emods,
            };
            let out = translate_events(&[down, up], canvas(), None, 1.0, emods, None);
            assert_eq!(
                out,
                vec![
                    InputEvent::MouseDown {
                        pos: pos2(50.0, 60.0),
                        button: expected_btn,
                        mods: expected_mods,
                    },
                    InputEvent::MouseUp {
                        pos: pos2(55.0, 65.0),
                        button: expected_btn,
                        mods: expected_mods,
                    },
                ]
            );
        }
    }
}

#[test]
fn ignores_middle_and_extra_mouse_buttons() {
    let events = [
        PointerButton::Middle,
        PointerButton::Extra1,
        PointerButton::Extra2,
    ]
    .map(|button| Event::PointerButton {
        pos: pos2(50.0, 60.0),
        button,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    assert!(translate_events(&events, canvas(), None, 0.0, egui::Modifiers::NONE, None).is_empty());
}

#[test]
fn maps_pointer_moved_with_frame_modifiers() {
    let mods = egui::Modifiers {
        shift: true,
        alt: true,
        ..Default::default()
    };
    let out = translate_events(
        &[Event::PointerMoved(pos2(120.0, 140.0))],
        canvas(),
        None,
        0.5,
        mods,
        None,
    );
    assert_eq!(
        out,
        vec![InputEvent::MouseMove {
            pos: pos2(120.0, 140.0),
            mods: Modifiers {
                shift: true,
                ctrl: false,
                alt: true,
            },
        }]
    );
}

#[test]
fn maps_wheel_over_and_outside_canvas_using_hover_or_same_frame_move() {
    let wheel = |dy| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, dy),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    };
    // Uses hover_pos inside canvas.
    let over = translate_events(
        &[wheel(1.0)],
        canvas(),
        Some(pos2(100.0, 100.0)),
        1.0,
        egui::Modifiers::NONE,
        None,
    );
    assert_eq!(
        over,
        vec![InputEvent::Scroll {
            pos: pos2(100.0, 100.0),
            delta_y: 1.0,
            mods: Modifiers::default(),
        }]
    );
    // Same-frame move outside canvas still forwards position so InputResolver rejects it cleanly.
    let outside = translate_events(
        &[Event::PointerMoved(pos2(2.0, 5.0)), wheel(-1.0)],
        canvas(),
        Some(pos2(100.0, 100.0)),
        1.0,
        egui::Modifiers::NONE,
        None,
    );
    assert_eq!(
        outside,
        vec![
            InputEvent::MouseMove {
                pos: pos2(2.0, 5.0),
                mods: Modifiers::default(),
            },
            InputEvent::Scroll {
                pos: pos2(2.0, 5.0),
                delta_y: -1.0,
                mods: Modifiers::default(),
            },
        ]
    );
}

#[test]
fn drops_wheel_when_pointer_pos_missing_or_canvas_empty() {
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, 1.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    };
    assert!(translate_events(
        std::slice::from_ref(&wheel),
        canvas(),
        None,
        0.0,
        egui::Modifiers::NONE,
        None
    )
    .is_empty());
    let empty = Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0));
    assert!(translate_events(
        &[wheel],
        empty,
        Some(pos2(50.0, 50.0)),
        0.0,
        egui::Modifiers::NONE,
        None
    )
    .is_empty());
}

#[test]
fn maps_touch_start_move_end_and_cancel_phases() {
    let dev = TouchDeviceId(1);
    let id = TouchId(7);
    let mk = |phase, x, y| Event::Touch {
        device_id: dev,
        id,
        phase,
        pos: pos2(x, y),
        force: None,
    };
    let events = [
        mk(TouchPhase::Start, 40.0, 50.0),
        mk(TouchPhase::Move, 45.0, 55.0),
        mk(TouchPhase::End, 45.0, 55.0),
        mk(TouchPhase::Cancel, 45.0, 55.0),
    ];
    let out = translate_events(&events, canvas(), None, 3.25, egui::Modifiers::NONE, None);
    assert_eq!(
        out,
        vec![
            InputEvent::TouchDown {
                pos: pos2(40.0, 50.0),
                time: 3.25,
            },
            InputEvent::TouchMove {
                pos: pos2(45.0, 55.0),
                time: 3.25,
            },
            InputEvent::TouchUp {
                pos: pos2(45.0, 55.0),
                time: 3.25,
            },
            InputEvent::TouchCancel,
        ]
    );
}

#[test]
fn touch_cancel_resets_resolver_without_emitting_tap_or_paint() {
    use crate::input::InputResolver;
    use few_core::command::Mode;

    let dev = TouchDeviceId(1);
    let id = TouchId(9);
    let mk = |phase, x, y| Event::Touch {
        device_id: dev,
        id,
        phase,
        pos: pos2(x, y),
        force: None,
    };
    let events = [
        mk(TouchPhase::Start, 100.0, 100.0),
        mk(TouchPhase::Cancel, 100.0, 100.0),
    ];
    let translated = translate_events(&events, canvas(), None, 1.0, egui::Modifiers::NONE, None);

    // Fluid: cancelled short touch must not emit FluidBurst or paint.
    let mut fluid_res = InputResolver::default();
    for ev in &translated {
        let f = fluid_res.resolve(*ev, Mode::Fluid, canvas(), &[], false, false, true);
        assert!(
            f.commands.is_empty(),
            "fluid cancel emitted {:?}",
            f.commands
        );
        assert!(f.actions.is_empty());
    }
    // Touch state is cleared, so a later hold tick emits nothing.
    let after = fluid_res.resolve(
        InputEvent::TouchHoldTick { time: 2.0 },
        Mode::Fluid,
        canvas(),
        &[],
        false,
        false,
        true,
    );
    assert!(after.commands.is_empty());

    // EM: cancelled short touch on empty canvas or existing source must not place or toggle.
    let existing = [few_core::command::EmSource {
        id: 1,
        norm_x: 0.5,
        norm_y: 0.5,
        waveform: few_core::command::SourceWaveform::Sine,
        freq: 0.05,
        phase_rad: 0.0,
        amplitude: 1.0,
        ramp_steps: 0,
    }];
    let mut em_res = InputResolver::default();
    for ev in &translated {
        let f = em_res.resolve(*ev, Mode::Em, canvas(), &existing, false, false, true);
        assert!(f.commands.is_empty(), "em cancel emitted {:?}", f.commands);
        assert!(f.actions.is_empty());
    }
}

#[test]
fn touch_hold_deadline_and_tick_emission() {
    assert!((touch_hold_deadline(Some(1.0), 1.1).unwrap() - 0.25).abs() < 1e-6);
    assert_eq!(touch_hold_deadline(Some(1.0), 1.35), None);
    assert_eq!(touch_hold_deadline(Some(1.0), 2.0), None);
    assert_eq!(touch_hold_deadline(None, 1.1), None);

    let before = translate_events(&[], canvas(), None, 1.2, egui::Modifiers::NONE, Some(1.0));
    assert!(before.is_empty());
    let at_deadline = translate_events(&[], canvas(), None, 1.35, egui::Modifiers::NONE, Some(1.0));
    assert_eq!(at_deadline, vec![InputEvent::TouchHoldTick { time: 1.35 }]);
}

#[test]
fn maps_every_ux_key_including_r_and_arrow_right() {
    let pairs = [
        (Key::M, KeyEvent::ModeSwitch),
        (Key::Space, KeyEvent::PausePlay),
        (Key::Period, KeyEvent::SingleStep),
        (Key::ArrowRight, KeyEvent::SingleStep),
        (Key::R, KeyEvent::Reset),
        (Key::Num1, KeyEvent::Preset(1)),
        (Key::Num2, KeyEvent::Preset(2)),
        (Key::Num3, KeyEvent::Preset(3)),
        (Key::Num4, KeyEvent::Preset(4)),
        (Key::Num5, KeyEvent::Preset(5)),
        (Key::OpenBracket, KeyEvent::SpeedDown),
        (Key::CloseBracket, KeyEvent::SpeedUp),
        (Key::E, KeyEvent::ExpandToggle),
        (Key::P, KeyEvent::PinToggle),
        (Key::I, KeyEvent::ProbeToggle),
        (Key::W, KeyEvent::WaveformToggle),
        (Key::C, KeyEvent::ColormapCycle),
        (Key::T, KeyEvent::ThemeToggle),
        (Key::Escape, KeyEvent::Escape),
    ];
    for (key, expected) in pairs {
        let ev = Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let out = translate_events(&[ev], canvas(), None, 0.0, egui::Modifiers::NONE, None);
        assert_eq!(out, vec![InputEvent::Key(expected)], "key {key:?}");
    }
}

#[test]
fn filters_modified_keys_except_escape_and_ignores_key_release() {
    for mods in [
        egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
        egui::Modifiers {
            alt: true,
            ..Default::default()
        },
        egui::Modifiers {
            shift: true,
            ..Default::default()
        },
    ] {
        assert_eq!(map_key(Key::R, mods), None);
        assert_eq!(map_key(Key::ArrowRight, mods), None);
        assert_eq!(map_key(Key::Escape, mods), Some(KeyEvent::Escape));
    }
    let rel = Event::Key {
        key: Key::R,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    assert!(translate_events(&[rel], canvas(), None, 0.0, egui::Modifiers::NONE, None).is_empty());
}

#[test]
fn forwards_outside_canvas_events_so_resolver_handles_capture_and_rejection() {
    let out_pos = pos2(2.0, 5.0); // outside canvas min (10, 20)
    let events = [
        Event::PointerButton {
            pos: out_pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        Event::PointerMoved(pos2(450.0, 450.0)), // outside canvas max (410, 420)
        Event::PointerButton {
            pos: pos2(450.0, 450.0),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    let out = translate_events(&events, canvas(), None, 0.0, egui::Modifiers::NONE, None);
    assert_eq!(out.len(), 3);
    assert_eq!(
        out[0],
        InputEvent::MouseDown {
            pos: out_pos,
            button: MouseButton::Primary,
            mods: Modifiers::default(),
        }
    );
    assert_eq!(
        out[2],
        InputEvent::MouseUp {
            pos: pos2(450.0, 450.0),
            button: MouseButton::Primary,
            mods: Modifiers::default(),
        }
    );
}
