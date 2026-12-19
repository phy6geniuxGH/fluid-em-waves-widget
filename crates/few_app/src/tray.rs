//! System tray (UX.md "Hidden State"): left-click toggles visibility; the context menu
//! holds short verbs only. Tray events arrive on OS callbacks, are queued on a channel and
//! wake the egui loop, so a hidden window costs no repaints. Windows only for now: other
//! platforms report no tray host, and closing the window quits (UX.md tray fallback).

use std::sync::mpsc::Receiver;

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    ToggleVisible,
    Mode,
    Pause,
    Reset,
    Pin,
    Quit,
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Menu order and verbs (icon + short verb, rule 2).
pub const MENU: [TrayAction; 6] = [
    TrayAction::ToggleVisible,
    TrayAction::Mode,
    TrayAction::Pause,
    TrayAction::Reset,
    TrayAction::Pin,
    TrayAction::Quit,
];

#[cfg_attr(not(windows), allow(dead_code))]
/// Menu text for an action given current state.
pub fn verb(action: TrayAction, visible: bool, paused: bool) -> &'static str {
    match action {
        TrayAction::ToggleVisible if visible => "Hide",
        TrayAction::ToggleVisible => "Show",
        TrayAction::Mode => "Mode",
        TrayAction::Pause if paused => "Play",
        TrayAction::Pause => "Pause",
        TrayAction::Reset => "Reset",
        TrayAction::Pin => "Pin",
        TrayAction::Quit => "Quit",
    }
}

/// What a window close request does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseOutcome {
    Hide,
    Quit,
}

/// Close hides to the tray when a host exists, unless the user chose Quit.
pub fn close_outcome(tray_available: bool, quitting: bool) -> CloseOutcome {
    if tray_available && !quitting {
        CloseOutcome::Hide
    } else {
        CloseOutcome::Quit
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
/// 32 x 32 straight-alpha RGBA ring in `rgb`, transparent outside.
pub fn icon_rgba(rgb: [u8; 3]) -> Vec<u8> {
    const N: usize = 32;
    let mut out = vec![0u8; N * N * 4];
    let c = (N as f32 - 1.0) / 2.0;
    for y in 0..N {
        for x in 0..N {
            let r = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            // Ring between radius 9 and 15 with a one-pixel soft edge.
            let a = (1.0 - (r - 12.0).abs() / 3.0).clamp(0.0, 1.0);
            let i = (y * N + x) * 4;
            out[i..i + 3].copy_from_slice(&rgb);
            out[i + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

pub struct Tray {
    rx: Receiver<TrayAction>,
    #[cfg(windows)]
    os: imp::OsTray,
}

impl Tray {
    /// Create the tray icon; `None` when no tray host is available.
    pub fn new(ctx: &egui::Context, rgb: [u8; 3]) -> Option<Self> {
        #[cfg(windows)]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let os = imp::OsTray::new(ctx.clone(), tx, rgb)?;
            Some(Self { rx, os })
        }
        #[cfg(not(windows))]
        {
            let _ = (ctx, rgb);
            None
        }
    }

    /// Drain queued tray actions.
    pub fn poll(&self) -> Vec<TrayAction> {
        self.rx.try_iter().collect()
    }

    /// Keep menu verbs in step with state (Show/Hide, Pause/Play, Pin check).
    pub fn sync(&self, visible: bool, paused: bool, pinned: bool) {
        #[cfg(windows)]
        self.os.sync(visible, paused, pinned);
        #[cfg(not(windows))]
        let _ = (visible, paused, pinned);
    }
}

#[cfg(windows)]
mod imp {
    use std::sync::mpsc::Sender;

    use eframe::egui;
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    use super::{icon_rgba, verb, TrayAction, MENU};

    pub struct OsTray {
        _icon: TrayIcon,
        show: MenuItem,
        pause: MenuItem,
        pin: CheckMenuItem,
    }

    impl OsTray {
        pub fn new(ctx: egui::Context, tx: Sender<TrayAction>, rgb: [u8; 3]) -> Option<Self> {
            let item = |a| MenuItem::new(verb(a, true, false), true, None);
            let show = item(TrayAction::ToggleVisible);
            let mode = item(TrayAction::Mode);
            let pause = item(TrayAction::Pause);
            let reset = item(TrayAction::Reset);
            let pin = CheckMenuItem::new(verb(TrayAction::Pin, true, false), true, true, None);
            let quit = item(TrayAction::Quit);
            let menu = Menu::new();
            let sep = PredefinedMenuItem::separator();
            menu.append_items(&[&show, &mode, &pause, &reset, &pin, &sep, &quit])
                .ok()?;
            let ids = [
                show.id().clone(),
                mode.id().clone(),
                pause.id().clone(),
                reset.id().clone(),
                pin.id().clone(),
                quit.id().clone(),
            ];

            let (menu_tx, menu_ctx) = (tx.clone(), ctx.clone());
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                if let Some(i) = ids.iter().position(|id| *id == e.id) {
                    let _ = menu_tx.send(MENU[i]);
                    menu_ctx.request_repaint();
                }
            })));
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = e
                {
                    let _ = tx.send(TrayAction::ToggleVisible);
                    ctx.request_repaint();
                }
            }));

            let icon = Icon::from_rgba(icon_rgba(rgb), 32, 32).ok()?;
            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip("fluid_em_waves_widget")
                .with_icon(icon)
                .build()
                .ok()?;
            Some(Self {
                _icon: tray,
                show,
                pause,
                pin,
            })
        }

        pub fn sync(&self, visible: bool, paused: bool, pinned: bool) {
            let show = verb(TrayAction::ToggleVisible, visible, paused);
            if self.show.text() != show {
                self.show.set_text(show);
            }
            let pause = verb(TrayAction::Pause, visible, paused);
            if self.pause.text() != pause {
                self.pause.set_text(pause);
            }
            if self.pin.is_checked() != pinned {
                self.pin.set_checked(pinned);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_hides_only_with_tray_and_not_quitting() {
        assert_eq!(close_outcome(true, false), CloseOutcome::Hide);
        assert_eq!(close_outcome(true, true), CloseOutcome::Quit);
        assert_eq!(close_outcome(false, false), CloseOutcome::Quit);
    }

    #[test]
    fn verbs_follow_state_and_stay_single_words() {
        assert_eq!(verb(TrayAction::ToggleVisible, true, false), "Hide");
        assert_eq!(verb(TrayAction::ToggleVisible, false, false), "Show");
        assert_eq!(verb(TrayAction::Pause, true, true), "Play");
        for a in MENU {
            for (v, p) in [(true, true), (false, false)] {
                assert!(!verb(a, v, p).contains(' '), "rule 2: short verb only");
            }
        }
    }

    #[test]
    fn icon_is_32_square_ring_with_clear_corners() {
        let px = icon_rgba([1, 2, 3]);
        assert_eq!(px.len(), 32 * 32 * 4);
        assert_eq!(px[3], 0, "corner transparent");
        let centre = (16 * 32 + 16) * 4;
        assert_eq!(px[centre + 3], 0, "centre transparent");
        let ring = (16 * 32 + 28) * 4;
        assert!(px[ring + 3] > 200, "ring opaque");
        assert_eq!(&px[ring..ring + 3], &[1, 2, 3]);
    }
}
