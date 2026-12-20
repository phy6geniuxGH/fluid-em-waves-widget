//! Keyboard shortcut traces (split from `input_tests.rs`).

use super::*;
use few_core::presets::PresetId;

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
