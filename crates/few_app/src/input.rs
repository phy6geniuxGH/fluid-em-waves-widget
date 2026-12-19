//! Pure input-to-command resolver for Fluid and Electromagnetic (EM) modes (`docs/UX.md` section 2).
//!
//! Translates pointer, touch, scroll, and keyboard traces into typed `SimCommand`s and `UiAction`s
//! with zero solver logic and zero direct `egui::Context` access so every interaction rule is
//! deterministically unit-testable.

use eframe::egui::{Pos2, Rect};
use few_core::command::{EmSource, Mode, SimCommand, SourceWaveform};
use few_core::presets::PresetId;

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
#[path = "input_touch.rs"]
mod touch;

use touch::TouchState;

/// Hit radius in logical pixels for selecting or scrolling over an EM point source.
pub const SOURCE_HIT_RADIUS_PX: f32 = 14.0;
/// Maximum pointer travel in logical pixels that still counts as a click rather than a drag.
pub const CLICK_DRAG_THRESHOLD_PX: f32 = 4.0;
/// Hold duration in seconds before a stationary touch commits to a right-drag equivalent.
pub const TOUCH_LONG_PRESS_SECS: f64 = 0.35;
/// Maximum touch travel in logical pixels before committing to a left-drag instead of long-press.
pub const TOUCH_MOVE_THRESHOLD_PX: f32 = 8.0;
/// Default EM source frequency (cycles per simulation time unit, matching `PhasedArray`).
pub const DEFAULT_EM_SOURCE_FREQ: f32 = 0.05;
/// Frequency multiplier per positive scroll notch over an EM source (+5%).
pub const FREQ_SCROLL_UP: f32 = 1.05;
/// Frequency multiplier per negative scroll notch over an EM source (-5%).
pub const FREQ_SCROLL_DOWN: f32 = 0.95;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    ModeSwitch,
    PausePlay,
    SingleStep,
    Reset,
    Preset(u8),
    SpeedDown,
    SpeedUp,
    ExpandToggle,
    PinToggle,
    ProbeToggle,
    WaveformToggle,
    ColormapCycle,
    ThemeToggle,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    MouseDown {
        pos: Pos2,
        button: MouseButton,
        mods: Modifiers,
    },
    MouseMove {
        pos: Pos2,
        mods: Modifiers,
    },
    MouseUp {
        pos: Pos2,
        button: MouseButton,
        mods: Modifiers,
    },
    Scroll {
        pos: Pos2,
        delta_y: f32,
        mods: Modifiers,
    },
    TouchDown {
        pos: Pos2,
        time: f64,
    },
    TouchMove {
        pos: Pos2,
        time: f64,
    },
    TouchUp {
        pos: Pos2,
        time: f64,
    },
    /// OS cancelled an active touch; resets touch state without emitting a tap or paint command.
    TouchCancel,
    /// Timer tick while a touch is held stationary so long-press can trigger at `350 ms`.
    TouchHoldTick {
        time: f64,
    },
    Key(KeyEvent),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiAction {
    TogglePause,
    SingleStep,
    SpeedDown,
    SpeedUp,
    ToggleExpand,
    TogglePin,
    ToggleProbe,
    CycleColormap,
    ToggleTheme,
    ClosePopover,
    HideToTray,
    ShowBrushRadiusPill(u16),
    ShowSourceFreqPill(u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedFrame {
    pub commands: Vec<SimCommand>,
    pub actions: Vec<UiAction>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum MouseDrag {
    FluidStroke { last: Pos2 },
    FluidSolid,
    Erase,
    EmSourcePress { id: u32, start: Pos2, moved: bool },
    EmEmptyPress { start: Pos2, moved: bool },
    EmDielectric,
    EmPec,
}

/// Pure, stateful input resolver translating screen-space events into `SimCommand`s.
#[derive(Clone, Debug)]
pub struct InputResolver {
    pub brush_radius: u16,
    pub em_permittivity: f32,
    pub em_waveform: SourceWaveform,
    pub em_pec_brush: bool,
    mouse_drag: Option<(MouseButton, MouseDrag)>,
    touch: TouchState,
}

impl Default for InputResolver {
    fn default() -> Self {
        Self {
            brush_radius: 8,
            em_permittivity: 2.25,
            em_waveform: SourceWaveform::Sine,
            em_pec_brush: false,
            mouse_drag: None,
            touch: TouchState::Idle,
        }
    }
}

/// Maps a screen-space pixel inside `canvas` (top-left origin) to normalized physics coordinates
/// `[0, 1] x [0, 1]` with a single vertical Y flip (`y = 0` at bottom, `y = 1` at top).
pub fn screen_to_norm(pos: Pos2, canvas: Rect) -> Option<(f32, f32)> {
    let w = canvas.width();
    let h = canvas.height();
    if w <= 0.0 || h <= 0.0 || !pos.x.is_finite() || !pos.y.is_finite() {
        return None;
    }
    let nx = ((pos.x - canvas.min.x) / w).clamp(0.0, 1.0);
    let ny = (1.0 - (pos.y - canvas.min.y) / h).clamp(0.0, 1.0);
    Some((nx, ny))
}

/// Maps normalized lower-left physics coordinates `[0, 1] x [0, 1]` back to screen pixels.
pub fn norm_to_screen(norm_x: f32, norm_y: f32, canvas: Rect) -> Pos2 {
    Pos2::new(
        canvas.min.x + norm_x.clamp(0.0, 1.0) * canvas.width(),
        canvas.min.y + (1.0 - norm_y.clamp(0.0, 1.0)) * canvas.height(),
    )
}

/// Finds the nearest EM point source within `SOURCE_HIT_RADIUS_PX` of screen position `pos`.
pub fn hit_test_source(pos: Pos2, canvas: Rect, sources: &[EmSource]) -> Option<u32> {
    let max_d2 = SOURCE_HIT_RADIUS_PX * SOURCE_HIT_RADIUS_PX;
    let mut best: Option<(u32, f32)> = None;
    for s in sources {
        let sp = norm_to_screen(s.norm_x, s.norm_y, canvas);
        let d2 = (sp.x - pos.x).powi(2) + (sp.y - pos.y).powi(2);
        if d2 <= max_d2 && best.is_none_or(|(_, bd2)| d2 < bd2) {
            best = Some((s.id, d2));
        }
    }
    best.map(|(id, _)| id)
}

impl InputResolver {
    /// Returns `true` when any pointer drag or touch gesture is currently active.
    pub fn is_dragging(&self) -> bool {
        self.mouse_drag.is_some() || !matches!(self.touch, TouchState::Idle)
    }

    /// Hover probe hides during any active mouse or touch drag (`docs/UX.md` conflict #7).
    pub fn probe_visible(&self, probe_enabled: bool, pointer_on_canvas: bool) -> bool {
        probe_enabled && pointer_on_canvas && !self.is_dragging()
    }

    /// Returns `true` when touch has committed to long-press right-drag (for ring feedback).
    pub fn touch_long_press_active(&self) -> bool {
        matches!(self.touch, TouchState::RightDrag)
    }

    /// Resolves a single input event against current mode, canvas rect, and EM source positions.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve(
        &mut self,
        event: InputEvent,
        mode: Mode,
        canvas: Rect,
        em_sources: &[EmSource],
        ui_consumed: bool,
        popover_open: bool,
        tray_available: bool,
    ) -> ResolvedFrame {
        let mut out = ResolvedFrame::default();
        if let InputEvent::Key(key) = event {
            if !ui_consumed || key == KeyEvent::Escape {
                self.resolve_key(key, mode, popover_open, tray_available, &mut out);
            }
            return out;
        }
        if ui_consumed {
            // Cancel captured gestures on consumed release without firing a click or tap.
            match event {
                InputEvent::MouseUp { button, .. } => {
                    if self.mouse_drag.is_some_and(|(b, _)| b == button) {
                        self.mouse_drag = None;
                    }
                }
                InputEvent::TouchUp { .. } => {
                    self.touch = TouchState::Idle;
                }
                _ => {}
            }
            return out;
        }
        match event {
            InputEvent::MouseDown { pos, button, mods } => {
                self.on_mouse_down(pos, button, mods, mode, canvas, em_sources, &mut out);
            }
            InputEvent::MouseMove { pos, mods } => {
                self.on_mouse_move(pos, mods, mode, canvas, &mut out);
            }
            InputEvent::MouseUp { pos, button, .. } => {
                self.on_mouse_up(pos, button, mode, canvas, &mut out);
            }
            InputEvent::Scroll { pos, delta_y, .. } => {
                self.on_scroll(pos, delta_y, mode, canvas, em_sources, &mut out);
            }
            InputEvent::TouchDown { pos, time } => {
                self.on_touch_down(pos, time, mode, canvas, em_sources);
            }
            InputEvent::TouchMove { pos, time } => {
                self.on_touch_move(pos, time, mode, canvas, &mut out);
            }
            InputEvent::TouchHoldTick { time } => {
                self.on_touch_hold(time, mode, canvas, &mut out);
            }
            InputEvent::TouchUp { pos, time } => {
                self.on_touch_up(pos, time, mode, canvas, &mut out);
            }
            InputEvent::TouchCancel => {
                self.touch = TouchState::Idle;
            }
            InputEvent::Key(_) => unreachable!(),
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn on_mouse_down(
        &mut self,
        pos: Pos2,
        button: MouseButton,
        mods: Modifiers,
        mode: Mode,
        canvas: Rect,
        em_sources: &[EmSource],
        out: &mut ResolvedFrame,
    ) {
        if (mods.alt && button == MouseButton::Primary) || !canvas.contains(pos) {
            return;
        }
        let Some((nx, ny)) = screen_to_norm(pos, canvas) else {
            return;
        };
        // Conflict priority 3: Shift+drag erases in both modes.
        if mods.shift {
            self.mouse_drag = Some((button, MouseDrag::Erase));
            out.commands.push(self.erase_cmd(mode, nx, ny));
            return;
        }
        match (mode, button) {
            (Mode::Fluid, MouseButton::Primary) => {
                self.mouse_drag = Some((button, MouseDrag::FluidStroke { last: pos }));
                out.commands.push(SimCommand::FluidStroke {
                    x0: nx,
                    y0: ny,
                    x1: nx,
                    y1: ny,
                    radius_cells: self.brush_radius,
                    dye: 1.0,
                });
            }
            (Mode::Fluid, MouseButton::Secondary) => {
                self.mouse_drag = Some((button, MouseDrag::FluidSolid));
                out.commands.push(SimCommand::PaintFluidSolid {
                    x: nx,
                    y: ny,
                    radius_cells: self.brush_radius,
                });
            }
            (Mode::Em, MouseButton::Primary) => {
                if let Some(id) = hit_test_source(pos, canvas, em_sources) {
                    self.mouse_drag = Some((
                        button,
                        MouseDrag::EmSourcePress {
                            id,
                            start: pos,
                            moved: false,
                        },
                    ));
                } else {
                    self.mouse_drag = Some((
                        button,
                        MouseDrag::EmEmptyPress {
                            start: pos,
                            moved: false,
                        },
                    ));
                }
            }
            (Mode::Em, MouseButton::Secondary) => {
                // Conflict priority 4: Ctrl+Right-drag (or PEC toggle) overrides dielectric.
                if mods.ctrl || self.em_pec_brush {
                    self.mouse_drag = Some((button, MouseDrag::EmPec));
                    out.commands.push(SimCommand::PaintPec {
                        x: nx,
                        y: ny,
                        radius_cells: self.brush_radius,
                    });
                } else {
                    self.mouse_drag = Some((button, MouseDrag::EmDielectric));
                    out.commands.push(SimCommand::PaintDielectric {
                        x: nx,
                        y: ny,
                        radius_cells: self.brush_radius,
                        eps_r: self.em_permittivity,
                    });
                }
            }
        }
    }

    fn on_mouse_move(
        &mut self,
        pos: Pos2,
        mods: Modifiers,
        mode: Mode,
        canvas: Rect,
        out: &mut ResolvedFrame,
    ) {
        let Some((btn, drag)) = self.mouse_drag else {
            return;
        };
        let Some((nx, ny)) = screen_to_norm(pos, canvas) else {
            return;
        };
        if mods.shift {
            self.mouse_drag = Some((btn, MouseDrag::Erase));
            out.commands.push(self.erase_cmd(mode, nx, ny));
            return;
        }
        match drag {
            MouseDrag::FluidStroke { last } => {
                if let Some((lx, ly)) = screen_to_norm(last, canvas) {
                    out.commands.push(SimCommand::FluidStroke {
                        x0: lx,
                        y0: ly,
                        x1: nx,
                        y1: ny,
                        radius_cells: self.brush_radius,
                        dye: 1.0,
                    });
                }
                self.mouse_drag = Some((btn, MouseDrag::FluidStroke { last: pos }));
            }
            MouseDrag::FluidSolid => out.commands.push(SimCommand::PaintFluidSolid {
                x: nx,
                y: ny,
                radius_cells: self.brush_radius,
            }),
            MouseDrag::Erase => out.commands.push(self.erase_cmd(mode, nx, ny)),
            MouseDrag::EmSourcePress { id, start, moved } => {
                let is_drag = moved || pos.distance(start) > CLICK_DRAG_THRESHOLD_PX;
                if is_drag {
                    self.mouse_drag = Some((
                        btn,
                        MouseDrag::EmSourcePress {
                            id,
                            start,
                            moved: true,
                        },
                    ));
                    out.commands
                        .push(SimCommand::MoveEmSource { id, x: nx, y: ny });
                }
            }
            MouseDrag::EmEmptyPress { start, moved } => {
                if !moved && pos.distance(start) > CLICK_DRAG_THRESHOLD_PX {
                    self.mouse_drag = Some((btn, MouseDrag::EmEmptyPress { start, moved: true }));
                }
            }
            MouseDrag::EmDielectric => out.commands.push(SimCommand::PaintDielectric {
                x: nx,
                y: ny,
                radius_cells: self.brush_radius,
                eps_r: self.em_permittivity,
            }),
            MouseDrag::EmPec => out.commands.push(SimCommand::PaintPec {
                x: nx,
                y: ny,
                radius_cells: self.brush_radius,
            }),
        }
    }

    fn on_mouse_up(
        &mut self,
        pos: Pos2,
        button: MouseButton,
        mode: Mode,
        canvas: Rect,
        out: &mut ResolvedFrame,
    ) {
        if !self.mouse_drag.is_some_and(|(b, _)| b == button) {
            return;
        }
        let Some((_, drag)) = self.mouse_drag.take() else {
            return;
        };
        if mode != Mode::Em {
            return;
        }
        match drag {
            MouseDrag::EmSourcePress { id, start, moved } => {
                if !moved && pos.distance(start) <= CLICK_DRAG_THRESHOLD_PX {
                    out.commands.push(SimCommand::ToggleEmSourceWaveform { id });
                } else if !moved {
                    if let Some((nx, ny)) = screen_to_norm(pos, canvas) {
                        out.commands
                            .push(SimCommand::MoveEmSource { id, x: nx, y: ny });
                    }
                }
            }
            MouseDrag::EmEmptyPress { start, moved }
                if !moved && pos.distance(start) <= CLICK_DRAG_THRESHOLD_PX =>
            {
                if let Some((nx, ny)) = screen_to_norm(pos, canvas) {
                    out.commands.push(SimCommand::PlaceEmSource {
                        x: nx,
                        y: ny,
                        waveform: self.em_waveform,
                        freq: DEFAULT_EM_SOURCE_FREQ,
                        phase_rad: 0.0,
                    });
                }
            }
            _ => {}
        }
    }

    fn on_scroll(
        &mut self,
        pos: Pos2,
        delta_y: f32,
        mode: Mode,
        canvas: Rect,
        em_sources: &[EmSource],
        out: &mut ResolvedFrame,
    ) {
        if !delta_y.is_finite() || delta_y == 0.0 || !canvas.contains(pos) {
            return;
        }
        if mode == Mode::Em {
            if let Some(id) = hit_test_source(pos, canvas, em_sources) {
                let factor = if delta_y > 0.0 {
                    FREQ_SCROLL_UP
                } else {
                    FREQ_SCROLL_DOWN
                };
                out.commands
                    .push(SimCommand::AdjustEmSourceFreq { id, factor });
                out.actions.push(UiAction::ShowSourceFreqPill(id));
                return;
            }
        }
        let step: i32 = if delta_y > 0.0 { 2 } else { -2 };
        self.brush_radius = (i32::from(self.brush_radius) + step).clamp(2, 32) as u16;
        out.actions
            .push(UiAction::ShowBrushRadiusPill(self.brush_radius));
    }

    fn resolve_key(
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

    fn erase_cmd(&self, mode: Mode, x: f32, y: f32) -> SimCommand {
        match mode {
            Mode::Fluid => SimCommand::EraseFluid {
                x,
                y,
                radius_cells: self.brush_radius,
            },
            Mode::Em => SimCommand::EraseEm {
                x,
                y,
                radius_cells: self.brush_radius,
            },
        }
    }

    fn right_paint_cmd(&self, mode: Mode, x: f32, y: f32) -> SimCommand {
        match mode {
            Mode::Fluid => SimCommand::PaintFluidSolid {
                x,
                y,
                radius_cells: self.brush_radius,
            },
            Mode::Em if self.em_pec_brush => SimCommand::PaintPec {
                x,
                y,
                radius_cells: self.brush_radius,
            },
            Mode::Em => SimCommand::PaintDielectric {
                x,
                y,
                radius_cells: self.brush_radius,
                eps_r: self.em_permittivity,
            },
        }
    }
}
