//! Pure bridge from `egui::Event` streams to `input::InputEvent` (`c0012-input_bridge`).
//!
//! Keeps `app.rs` integration thin: call [`translate_events`] per frame and feed the output to
//! `InputResolver::resolve`, scheduling a repaint with [`touch_hold_deadline`] while a touch is
//! pending long-press.

use eframe::egui::{self, Event, Key, PointerButton, Pos2, Rect, TouchPhase};

use crate::input::{InputEvent, KeyEvent, Modifiers, MouseButton, TOUCH_LONG_PRESS_SECS};

#[cfg(test)]
#[path = "input_bridge_tests.rs"]
mod tests;

/// Converts `egui::Modifiers` to `input::Modifiers`.
pub fn map_modifiers(m: egui::Modifiers) -> Modifiers {
    Modifiers {
        shift: m.shift,
        ctrl: m.ctrl || m.command,
        alt: m.alt,
    }
}

/// Converts an `egui::Key` press (with modifiers) into a `KeyEvent`, if mapped in `docs/UX.md`.
///
/// Modified keys are ignored (preserving OS/egui shortcuts) except `Escape`, which always cancels.
pub fn map_key(key: Key, mods: egui::Modifiers) -> Option<KeyEvent> {
    if key == Key::Escape {
        return Some(KeyEvent::Escape);
    }
    if mods.ctrl || mods.command || mods.alt || mods.shift {
        return None;
    }
    match key {
        Key::M => Some(KeyEvent::ModeSwitch),
        Key::Space => Some(KeyEvent::PausePlay),
        Key::Period | Key::ArrowRight => Some(KeyEvent::SingleStep),
        Key::R => Some(KeyEvent::Reset),
        Key::Num1 => Some(KeyEvent::Preset(1)),
        Key::Num2 => Some(KeyEvent::Preset(2)),
        Key::Num3 => Some(KeyEvent::Preset(3)),
        Key::Num4 => Some(KeyEvent::Preset(4)),
        Key::Num5 => Some(KeyEvent::Preset(5)),
        Key::OpenBracket => Some(KeyEvent::SpeedDown),
        Key::CloseBracket => Some(KeyEvent::SpeedUp),
        Key::E => Some(KeyEvent::ExpandToggle),
        Key::P => Some(KeyEvent::PinToggle),
        Key::I => Some(KeyEvent::ProbeToggle),
        Key::W => Some(KeyEvent::WaveformToggle),
        Key::C => Some(KeyEvent::ColormapCycle),
        Key::T => Some(KeyEvent::ThemeToggle),
        _ => None,
    }
}

/// Returns seconds remaining until a pending touch reaches `TOUCH_LONG_PRESS_SECS` (`350 ms`),
/// or `None` when no touch is pending or the deadline has already passed.
///
/// Pass the result to `ctx.request_repaint_after(Duration::from_secs_f64(secs))` so a stationary
/// touch wakes the event loop right on time.
pub fn touch_hold_deadline(pending_touch_start: Option<f64>, now: f64) -> Option<f64> {
    let start = pending_touch_start?;
    let remaining = start + TOUCH_LONG_PRESS_SECS - now;
    (remaining > 0.0 && remaining.is_finite()).then_some(remaining)
}

/// Translates a frame's `egui::Event` slice into ordered [`InputEvent`]s for `InputResolver`.
///
/// - Tracks the latest pointer position across `PointerMoved` / `PointerButton` events so
///   `MouseWheel` events always carry an accurate position even when coalesced in one frame.
/// - Emits a trailing [`InputEvent::TouchHoldTick`] when `pending_touch_start` is `Some(t)`
///   and `now - t >= TOUCH_LONG_PRESS_SECS` with no touch event in this frame.
/// - `canvas` is checked only to guard `MouseWheel` fallback when `hover_pos` is absent;
///   canvas-boundary rejection remains in `InputResolver`.
pub fn translate_events(
    events: &[Event],
    canvas: Rect,
    hover_pos: Option<Pos2>,
    now: f64,
    frame_mods: egui::Modifiers,
    pending_touch_start: Option<f64>,
) -> Vec<InputEvent> {
    let mut out = Vec::with_capacity(events.len() + 1);
    let mut last_pos = hover_pos;
    let mut saw_touch = false;

    for ev in events {
        match *ev {
            Event::PointerMoved(pos) => {
                last_pos = Some(pos);
                out.push(InputEvent::MouseMove {
                    pos,
                    mods: map_modifiers(frame_mods),
                });
            }
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            } => {
                last_pos = Some(pos);
                let Some(btn) = map_button(button) else {
                    continue;
                };
                let mods = map_modifiers(modifiers);
                out.push(if pressed {
                    InputEvent::MouseDown {
                        pos,
                        button: btn,
                        mods,
                    }
                } else {
                    InputEvent::MouseUp {
                        pos,
                        button: btn,
                        mods,
                    }
                });
            }
            Event::MouseWheel {
                delta, modifiers, ..
            } => {
                if let Some(pos) = last_pos {
                    if canvas.width() > 0.0 && canvas.height() > 0.0 {
                        out.push(InputEvent::Scroll {
                            pos,
                            delta_y: delta.y,
                            mods: map_modifiers(modifiers),
                        });
                    }
                }
            }
            Event::Touch { phase, pos, .. } => {
                saw_touch = true;
                last_pos = Some(pos);
                match phase {
                    TouchPhase::Start => out.push(InputEvent::TouchDown { pos, time: now }),
                    TouchPhase::Move => out.push(InputEvent::TouchMove { pos, time: now }),
                    TouchPhase::End => out.push(InputEvent::TouchUp { pos, time: now }),
                    TouchPhase::Cancel => out.push(InputEvent::TouchCancel),
                }
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                if let Some(mapped) = map_key(key, modifiers) {
                    out.push(InputEvent::Key(mapped));
                }
            }
            _ => {}
        }
    }

    if !saw_touch {
        if let Some(start) = pending_touch_start {
            if now - start >= TOUCH_LONG_PRESS_SECS {
                out.push(InputEvent::TouchHoldTick { time: now });
            }
        }
    }

    out
}

fn map_button(button: PointerButton) -> Option<MouseButton> {
    match button {
        PointerButton::Primary => Some(MouseButton::Primary),
        PointerButton::Secondary => Some(MouseButton::Secondary),
        _ => None,
    }
}
