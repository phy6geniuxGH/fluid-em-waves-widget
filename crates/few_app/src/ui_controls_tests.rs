//! Headless `egui` tests verifying every `docs/UX.md` control emits its `UiAction`
//! and probe readouts contain concise numeric values only (rule 2).

use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use few_core::colormap::Colormap;
use few_core::command::{MaterialKind, Mode, ProbeSample, ResolutionTier, SourceWaveform};
use few_core::presets::PresetId;

use crate::ui_action::{UiAction, UiView};
use crate::ui_bar::{
    format_probe, show_preset_popover, show_probe_chip, show_top_bar, TOP_BAR_HEIGHT,
};
use crate::ui_inspector::{show_inspector, INSPECTOR_WIDTH};

fn click_at(
    ctx: &egui::Context,
    pos: Pos2,
    mut draw: impl FnMut(&mut egui::Ui) -> Vec<UiAction>,
) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));
    let events = [
        vec![Event::PointerMoved(pos)],
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    ];
    for ev in events {
        let input = RawInput {
            screen_rect: Some(screen),
            events: ev,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            actions.extend(draw(ui));
        });
        out.textures_delta.clear();
    }
    actions
}

#[test]
fn top_bar_buttons_emit_expected_actions() {
    let view = UiView::default();
    let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, TOP_BAR_HEIGHT));
    // Left buttons: inner starts at x=4, each 22 px + 3 px spacing -> centers at 15, 40, 65, 90, 115
    // Right buttons (right_to_left): inner ends at x=356 -> centers at 345 (Close), 320 (Expand), 295 (Pin)
    let cases = [
        (15.0, UiAction::SwitchMode(Mode::Em)),
        (40.0, UiAction::TogglePause),
        (65.0, UiAction::SingleStep),
        (90.0, UiAction::Reset),
        (115.0, UiAction::TogglePresetPopover),
        (295.0, UiAction::TogglePin),
        (320.0, UiAction::ToggleExpand),
        (345.0, UiAction::HideOrClose),
    ];
    for (x, expected) in cases {
        let ctx = egui::Context::default();
        let emitted = click_at(&ctx, Pos2::new(x, 14.0), |ui| show_top_bar(ui, bar, &view));
        assert!(
            emitted.contains(&expected),
            "click at x={x} did not emit {expected:?}; got {emitted:?}"
        );
    }
}

#[test]
fn compact_preset_popover_emits_load_preset() {
    let view = UiView {
        mode: Mode::Em,
        expanded: false,
        preset_popover_open: true,
        ..UiView::default()
    };
    let anchor = Pos2::new(80.0, TOP_BAR_HEIGHT);
    let ctx = egui::Context::default();
    // First preset row (Double Slit) is at y = anchor.y + 5 + 11 = 44.
    let emitted = click_at(&ctx, Pos2::new(130.0, 44.0), |ui| {
        show_preset_popover(ui, anchor, &view)
    });
    assert_eq!(emitted, vec![UiAction::LoadPreset(PresetId::DoubleSlit)]);
}

#[test]
fn inspector_fits_or_scrolls_at_480x360_min_in_em_mode() {
    // Expanded minimum: 480 x 360 minus 28 px top bar -> 180 x 332 inspector rail.
    let rail = Rect::from_min_size(
        Pos2::new(300.0, TOP_BAR_HEIGHT),
        Vec2::new(INSPECTOR_WIDTH, 360.0 - TOP_BAR_HEIGHT),
    );
    let view = UiView {
        mode: Mode::Em,
        expanded: true,
        colormap: Colormap::Berlin,
        ..UiView::default()
    };
    let mut all = Vec::new();
    for y in (36..356).step_by(12) {
        for x in [318.0, 344.0, 372.0, 405.0] {
            let ctx = egui::Context::default();
            all.extend(click_at(&ctx, Pos2::new(x, y as f32), |ui| {
                show_inspector(ui, rail, &view)
            }));
        }
    }
    assert!(all.contains(&UiAction::LoadPreset(PresetId::DoubleSlit)));
    assert!(all.contains(&UiAction::SetEmWaveform(SourceWaveform::Sine)));
    assert!(all.contains(&UiAction::SetEmWaveform(SourceWaveform::GaussianPulse)));
    assert!(all.contains(&UiAction::ToggleEmPecBrush));
    assert!(all.contains(&UiAction::SetResolution(ResolutionTier::Low)));
    assert!(all.contains(&UiAction::SetResolution(ResolutionTier::High)));
    assert!(all.contains(&UiAction::CycleColormap));
    assert!(all.contains(&UiAction::ToggleProbe));
    assert!(all.contains(&UiAction::ToggleTheme));
    assert!(all.contains(&UiAction::ToggleEdgePeek));
}

#[test]
fn probe_formatting_and_chip_rendering_follow_ux_spec() {
    let fluid_sample = ProbeSample {
        x: 128,
        y: 94,
        speed: 1.42,
        dye: 0.81,
        pressure: -0.04,
        ez: 0.0,
        h_mag: 0.0,
        eps_r: 1.0,
        material_kind: MaterialKind::Fluid,
        source_freq: None,
    };
    assert_eq!(
        format_probe(Mode::Fluid, &fluid_sample),
        "(128, 94) |v|=1.42 d=0.81 p=-0.04"
    );
    let solid = ProbeSample {
        material_kind: MaterialKind::Solid,
        ..fluid_sample
    };
    assert_eq!(format_probe(Mode::Fluid, &solid), "(128, 94) SOLID");

    let em_sample = ProbeSample {
        x: 256,
        y: 180,
        speed: 0.0,
        dye: 0.0,
        pressure: 0.0,
        ez: 0.74,
        h_mag: 0.61,
        eps_r: 2.25,
        material_kind: MaterialKind::Dielectric,
        source_freq: Some(0.08),
    };
    assert_eq!(
        format_probe(Mode::Em, &em_sample),
        "(256, 180) Ez=+0.74 |H|=0.61 e=2.25 f=0.08"
    );
    let pec = ProbeSample {
        material_kind: MaterialKind::Pec,
        source_freq: None,
        ..em_sample
    };
    assert_eq!(format_probe(Mode::Em, &pec), "(256, 180) PEC");

    // Probe chip wraps and stays strictly within 240 x 240 compact minimum for 3-digit EM + freq.
    let ctx = egui::Context::default();
    let min_canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 240.0));
    let view_on = UiView {
        mode: Mode::Em,
        probe_enabled: true,
        probe: Some(em_sample),
        ..UiView::default()
    };
    let mut chip_rect = None;
    let mut out_on = ctx.run_ui(RawInput::default(), |ui| {
        chip_rect = show_probe_chip(ui, min_canvas, &view_on);
    });
    out_on.textures_delta.clear();
    let chip = chip_rect.expect("probe chip drawn");
    assert!(chip.min.x >= min_canvas.min.x + 8.0);
    assert!(
        chip.max.x <= min_canvas.max.x - 8.0,
        "chip overflowed 240 px: {chip:?}"
    );
    assert!(chip.min.y >= min_canvas.min.y + 8.0);
    assert!(chip.max.y <= min_canvas.max.y - 8.0);

    let view_off = UiView {
        probe_enabled: false,
        ..view_on
    };
    let mut out_off = ctx.run_ui(RawInput::default(), |ui| {
        assert!(show_probe_chip(ui, min_canvas, &view_off).is_none());
    });
    out_off.textures_delta.clear();
    assert!(out_off.shapes.is_empty());
}
