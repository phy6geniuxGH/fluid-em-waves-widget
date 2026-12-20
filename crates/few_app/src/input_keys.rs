//! Keyboard shortcuts for `InputResolver` (`docs/UX.md` section 2).

use few_core::command::{Mode, SimCommand, SourceWaveform};
use few_core::presets::PresetId;

use super::touch::TouchState;
use super::{InputResolver, KeyEvent, ResolvedFrame, UiAction};

impl InputResolver {
    pub(super) fn resolve_key(
        &mut self,
        key: KeyEvent,
        mode: Mode,
        popover_open: bool,
        tray_available: bool,
        out: &mut ResolvedFrame,
    ) {
        match key {
            KeyEvent::ModeSwitch => {
                let next = match mode {
                    Mode::Fluid => Mode::Em,
                    Mode::Em => Mode::Fluid,
                };
                out.commands.push(SimCommand::SwitchMode(next));
            }
            KeyEvent::PausePlay => out.actions.push(UiAction::TogglePause),
            KeyEvent::SingleStep => out.actions.push(UiAction::SingleStep),
            KeyEvent::Reset => out.commands.push(SimCommand::Reset),
            KeyEvent::Preset(n) => {
                let list: &[PresetId] = match mode {
                    Mode::Fluid => &[
                        PresetId::VonKarman,
                        PresetId::Jet,
                        PresetId::TwoVortices,
                        PresetId::LidCavity,
                    ],
                    Mode::Em => &[
                        PresetId::DoubleSlit,
                        PresetId::ConvexLens,
                        PresetId::WaveguideBend,
                        PresetId::CornerReflector,
                        PresetId::PhasedArray,
                    ],
                };
                if let Some(&id) = n.checked_sub(1).and_then(|i| list.get(i as usize)) {
                    out.commands.push(SimCommand::LoadPreset(id));
                }
            }
            KeyEvent::SpeedDown => out.actions.push(UiAction::SpeedDown),
            KeyEvent::SpeedUp => out.actions.push(UiAction::SpeedUp),
            KeyEvent::ExpandToggle => out.actions.push(UiAction::ToggleExpand),
            KeyEvent::PinToggle => out.actions.push(UiAction::TogglePin),
            KeyEvent::ProbeToggle => out.actions.push(UiAction::ToggleProbe),
            KeyEvent::WaveformToggle if mode == Mode::Em => {
                self.em_waveform = match self.em_waveform {
                    SourceWaveform::Sine => SourceWaveform::GaussianPulse,
                    SourceWaveform::GaussianPulse => SourceWaveform::Sine,
                };
            }
            KeyEvent::WaveformToggle => {}
            KeyEvent::ColormapCycle => out.actions.push(UiAction::CycleColormap),
            KeyEvent::ThemeToggle => out.actions.push(UiAction::ToggleTheme),
            KeyEvent::Escape => {
                // Conflict priority 8: cancel active drag -> close popover -> hide if tray available.
                if self.is_dragging() {
                    self.mouse_drag = None;
                    self.touch = TouchState::Idle;
                } else if popover_open {
                    out.actions.push(UiAction::ClosePopover);
                } else if tray_available {
                    out.actions.push(UiAction::HideToTray);
                }
            }
        }
    }
}
