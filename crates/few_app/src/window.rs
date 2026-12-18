//! Window shell: frameless geometry, edge resize hit-testing, edge snap and edge-peek.
//!
//! Pure state machine: it reads a [`ShellInput`] snapshot per frame and returns
//! viewport commands. No egui context access here, so every rule is unit-testable.

use eframe::egui::{self, CursorIcon, Pos2, Rect, ResizeDirection, Vec2, ViewportCommand};

/// Resize hit zone in logical pixels.
pub const BORDER: f32 = 6.0;
/// Snap distance to a screen edge.
pub const SNAP: f32 = 16.0;
/// Pointer-leave delay before an edge-snapped window peeks.
pub const PEEK_DELAY: f64 = 1.5;
/// Position must be stable this long before snapping (the OS drag has ended).
pub const SNAP_SETTLE: f64 = 0.25;
/// Height of the hover zone that reveals the top strip.
pub const TOP_ZONE: f32 = 36.0;
pub const PEEK_SIZE: Vec2 = Vec2::new(10.0, 120.0);
pub const COMPACT_SIZE: Vec2 = Vec2::new(360.0, 360.0);
pub const COMPACT_MIN: Vec2 = Vec2::new(240.0, 240.0);
pub const EXPANDED_SIZE: Vec2 = Vec2::new(640.0, 440.0);
pub const EXPANDED_MIN: Vec2 = Vec2::new(480.0, 360.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Normal,
    Peeked { restore: Rect },
}

/// Per-frame snapshot the shell needs. Built by the app from `egui::InputState`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShellInput {
    pub now: f64,
    pub outer: Option<Rect>,
    pub monitor: Option<Vec2>,
    pub pointer_inside: bool,
    pub button_down: bool,
}

#[derive(Debug)]
pub struct Shell {
    pub expanded: bool,
    pub pinned: bool,
    /// Window opacity in [0.2, 1.0].
    pub opacity: f32,
    pub edge_peek: bool,
    state: State,
    snapped: Option<Edge>,
    leave_since: Option<f64>,
    last_outer: Option<Rect>,
    stable_since: f64,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            expanded: false,
            pinned: true,
            opacity: 0.96,
            edge_peek: false,
            state: State::Normal,
            snapped: None,
            leave_since: None,
            last_outer: None,
            stable_since: 0.0,
        }
    }
}

impl Shell {
    pub fn is_peeked(&self) -> bool {
        matches!(self.state, State::Peeked { .. })
    }

    #[cfg_attr(not(test), allow(dead_code))] // read by c0003 controls
    pub fn snapped(&self) -> Option<Edge> {
        self.snapped
    }

    pub fn min_size(&self) -> Vec2 {
        if self.is_peeked() {
            PEEK_SIZE
        } else if self.expanded {
            EXPANDED_MIN
        } else {
            COMPACT_MIN
        }
    }

    #[cfg_attr(not(test), allow(dead_code))] // set by c0003 slider and a0003 settings
    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = opacity.clamp(0.2, 1.0);
    }

    /// Advance timers and return the viewport commands for this frame.
    pub fn update(&mut self, inp: ShellInput) -> Vec<ViewportCommand> {
        let mut cmds = Vec::new();
        let (Some(outer), Some(monitor)) = (inp.outer, inp.monitor) else {
            return cmds;
        };
        if let State::Peeked { restore } = self.state {
            if inp.pointer_inside {
                self.state = State::Normal;
                self.leave_since = None;
                self.last_outer = Some(restore);
                self.stable_since = inp.now;
                cmds.push(ViewportCommand::MinInnerSize(self.min_size()));
                cmds.push(ViewportCommand::OuterPosition(restore.min));
                cmds.push(ViewportCommand::InnerSize(restore.size()));
            }
            return cmds;
        }

        if self.last_outer != Some(outer) {
            self.last_outer = Some(outer);
            self.stable_since = inp.now;
        }
        let settled = !inp.button_down && inp.now - self.stable_since >= SNAP_SETTLE;
        if settled {
            match snap_target(outer, monitor, SNAP) {
                Some((edge, pos)) => {
                    self.snapped = edge;
                    if pos.distance(outer.min) > 0.5 {
                        cmds.push(ViewportCommand::OuterPosition(pos));
                    }
                }
                None => self.snapped = None,
            }
        }

        match (self.edge_peek, self.snapped, inp.pointer_inside) {
            (true, Some(edge), false) if settled => {
                let since = *self.leave_since.get_or_insert(inp.now);
                if inp.now - since >= PEEK_DELAY {
                    let peek = peek_rect(edge, outer, monitor);
                    self.state = State::Peeked { restore: outer };
                    self.leave_since = None;
                    cmds.push(ViewportCommand::MinInnerSize(PEEK_SIZE));
                    cmds.push(ViewportCommand::InnerSize(peek.size()));
                    cmds.push(ViewportCommand::OuterPosition(peek.min));
                }
            }
            _ => self.leave_since = None,
        }
        cmds
    }

    /// Seconds until the next timer fires, if one is pending (for `request_repaint_after`).
    pub fn next_deadline(&self, now: f64) -> Option<f64> {
        if self.is_peeked() {
            return None;
        }
        if let Some(since) = self.leave_since {
            return Some((since + PEEK_DELAY - now).max(0.0));
        }
        let settle_left = self.stable_since + SNAP_SETTLE - now;
        (settle_left > 0.0).then_some(settle_left)
    }

    pub fn toggle_expanded(
        &mut self,
        outer: Option<Rect>,
        monitor: Option<Vec2>,
    ) -> Vec<ViewportCommand> {
        if self.is_peeked() {
            return Vec::new();
        }
        self.expanded = !self.expanded;
        let size = if self.expanded {
            EXPANDED_SIZE
        } else {
            COMPACT_SIZE
        };
        let mut cmds = vec![
            ViewportCommand::MinInnerSize(self.min_size()),
            ViewportCommand::InnerSize(size),
        ];
        if let (Some(Edge::Right), Some(outer), Some(monitor)) = (self.snapped, outer, monitor) {
            cmds.push(ViewportCommand::OuterPosition(Pos2::new(
                monitor.x - size.x,
                outer.min.y,
            )));
        }
        cmds
    }

    pub fn toggle_pin(&mut self) -> ViewportCommand {
        self.pinned = !self.pinned;
        ViewportCommand::WindowLevel(if self.pinned {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        })
    }
}

/// Resize direction when `pos` (window-local) is inside the border zone of `rect`.
pub fn resize_direction(pos: Pos2, rect: Rect, border: f32) -> Option<ResizeDirection> {
    if !rect.contains(pos) {
        return None;
    }
    let w = pos.x - rect.min.x < border;
    let e = rect.max.x - pos.x < border;
    let n = pos.y - rect.min.y < border;
    let s = rect.max.y - pos.y < border;
    use ResizeDirection as D;
    match (n, s, w, e) {
        (true, _, true, _) => Some(D::NorthWest),
        (true, _, _, true) => Some(D::NorthEast),
        (_, true, true, _) => Some(D::SouthWest),
        (_, true, _, true) => Some(D::SouthEast),
        (true, ..) => Some(D::North),
        (_, true, ..) => Some(D::South),
        (_, _, true, _) => Some(D::West),
        (_, _, _, true) => Some(D::East),
        _ => None,
    }
}

pub fn cursor_for(dir: ResizeDirection) -> CursorIcon {
    use ResizeDirection as D;
    match dir {
        D::North | D::South => CursorIcon::ResizeVertical,
        D::East | D::West => CursorIcon::ResizeHorizontal,
        D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
        D::NorthEast | D::SouthWest => CursorIcon::ResizeNeSw,
    }
}

/// Snapped position when a window side is within `threshold` of a primary monitor edge.
/// Sides snap independently, so corners snap on both axes. The returned edge is the
/// left or right side (the only sides that peek); top and bottom snap without one.
/// Windows far outside the primary monitor never snap, so a secondary monitor is left alone.
pub fn snap_target(outer: Rect, monitor: Vec2, threshold: f32) -> Option<(Option<Edge>, Pos2)> {
    let overlaps_x = outer.max.x >= 0.0 && outer.min.x <= monitor.x;
    let overlaps_y = outer.max.y >= 0.0 && outer.min.y <= monitor.y;
    if !(overlaps_x && overlaps_y) {
        return None;
    }
    let near = |a: f32, b: f32| (a - b).abs() <= threshold;
    let (edge, x) = if near(outer.min.x, 0.0) {
        (Some(Edge::Left), Some(0.0))
    } else if near(outer.max.x, monitor.x) {
        (Some(Edge::Right), Some(monitor.x - outer.width()))
    } else {
        (None, None)
    };
    let y = if near(outer.min.y, 0.0) {
        Some(0.0)
    } else if near(outer.max.y, monitor.y) {
        Some(monitor.y - outer.height())
    } else {
        None
    };
    if x.is_none() && y.is_none() {
        return None;
    }
    Some((
        edge,
        Pos2::new(x.unwrap_or(outer.min.x), y.unwrap_or(outer.min.y)),
    ))
}

/// Rectangle of the peek handle on `edge`, vertically centered on the window.
pub fn peek_rect(edge: Edge, outer: Rect, monitor: Vec2) -> Rect {
    let y = (outer.center().y - PEEK_SIZE.y / 2.0).clamp(0.0, (monitor.y - PEEK_SIZE.y).max(0.0));
    let x = match edge {
        Edge::Left => 0.0,
        Edge::Right => monitor.x - PEEK_SIZE.x,
    };
    Rect::from_min_size(Pos2::new(x, y), PEEK_SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Vec2 = Vec2::new(1920.0, 1080.0);

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
    }

    fn input(now: f64, outer: Rect, inside: bool) -> ShellInput {
        ShellInput {
            now,
            outer: Some(outer),
            monitor: Some(MON),
            pointer_inside: inside,
            button_down: false,
        }
    }

    #[test]
    fn resize_zones() {
        let r = rect(0.0, 0.0, 360.0, 360.0);
        assert_eq!(
            resize_direction(Pos2::new(2.0, 2.0), r, BORDER),
            Some(ResizeDirection::NorthWest)
        );
        assert_eq!(
            resize_direction(Pos2::new(358.0, 358.0), r, BORDER),
            Some(ResizeDirection::SouthEast)
        );
        assert_eq!(
            resize_direction(Pos2::new(180.0, 2.0), r, BORDER),
            Some(ResizeDirection::North)
        );
        assert_eq!(
            resize_direction(Pos2::new(357.0, 180.0), r, BORDER),
            Some(ResizeDirection::East)
        );
        assert_eq!(resize_direction(Pos2::new(180.0, 180.0), r, BORDER), None);
        assert_eq!(resize_direction(Pos2::new(-1.0, 180.0), r, BORDER), None);
    }

    #[test]
    fn snap_sides_top_bottom_corners_and_none() {
        let s = |x, y| snap_target(rect(x, y, 360.0, 360.0), MON, SNAP);
        assert_eq!(
            s(10.0, 100.0),
            Some((Some(Edge::Left), Pos2::new(0.0, 100.0)))
        );
        assert_eq!(
            s(1550.0, 100.0),
            Some((Some(Edge::Right), Pos2::new(1560.0, 100.0)))
        );
        assert_eq!(s(800.0, 5.0), Some((None, Pos2::new(800.0, 0.0))));
        assert_eq!(s(800.0, 712.0), Some((None, Pos2::new(800.0, 720.0))));
        assert_eq!(
            s(-4.0, 714.0),
            Some((Some(Edge::Left), Pos2::new(0.0, 720.0)))
        );
        assert_eq!(
            s(1562.0, -3.0),
            Some((Some(Edge::Right), Pos2::new(1560.0, 0.0)))
        );
        assert_eq!(s(500.0, 100.0), None);
        // Secondary monitor to the right: far from primary edges.
        assert_eq!(s(2400.0, 100.0), None);
    }

    #[test]
    fn top_snap_does_not_enable_peek() {
        let mut s = Shell {
            edge_peek: true,
            ..Shell::default()
        };
        let r = rect(800.0, 0.0, 360.0, 360.0);
        s.update(input(0.0, r, false));
        s.update(input(5.0, r, false));
        assert!(!s.is_peeked());
        assert_eq!(s.snapped(), None);
    }

    #[test]
    fn snap_waits_for_position_to_settle() {
        let mut s = Shell::default();
        let r = rect(8.0, 100.0, 360.0, 360.0);
        assert!(s.update(input(0.0, r, true)).is_empty());
        assert!(s.update(input(0.1, r, true)).is_empty());
        let cmds = s.update(input(0.3, r, true));
        assert!(
            matches!(cmds.as_slice(), [ViewportCommand::OuterPosition(p)] if *p == Pos2::new(0.0, 100.0))
        );
        assert_eq!(s.snapped(), Some(Edge::Left));
    }

    #[test]
    fn no_snap_while_button_down() {
        let mut s = Shell::default();
        let r = rect(8.0, 100.0, 360.0, 360.0);
        s.update(input(0.0, r, true));
        let mut inp = input(1.0, r, true);
        inp.button_down = true;
        assert!(s.update(inp).is_empty());
    }

    #[test]
    fn peek_after_leave_delay_and_restore_on_hover() {
        let mut s = Shell {
            edge_peek: true,
            ..Shell::default()
        };
        let r = rect(0.0, 100.0, 360.0, 360.0);
        s.update(input(0.0, r, true));
        s.update(input(0.5, r, false));
        assert!(!s.is_peeked());
        assert!(s.next_deadline(1.0).is_some());
        let cmds = s.update(input(2.1, r, false));
        assert!(s.is_peeked());
        assert!(cmds.contains(&ViewportCommand::InnerSize(PEEK_SIZE)));
        assert_eq!(s.min_size(), PEEK_SIZE);
        let peek = peek_rect(Edge::Left, r, MON);
        let cmds = s.update(input(3.0, peek, true));
        assert!(!s.is_peeked());
        assert!(cmds.contains(&ViewportCommand::OuterPosition(r.min)));
        assert!(cmds.contains(&ViewportCommand::InnerSize(r.size())));
    }

    #[test]
    fn no_peek_when_disabled_or_unsnapped() {
        let mut s = Shell::default();
        let r = rect(0.0, 100.0, 360.0, 360.0);
        s.update(input(0.0, r, true));
        s.update(input(5.0, r, false));
        assert!(!s.is_peeked());
        let mut s = Shell {
            edge_peek: true,
            ..Shell::default()
        };
        let r = rect(600.0, 100.0, 360.0, 360.0);
        s.update(input(0.0, r, false));
        s.update(input(5.0, r, false));
        assert!(!s.is_peeked());
    }

    #[test]
    fn peek_rect_right_edge_clamped() {
        let p = peek_rect(Edge::Right, rect(1560.0, 1000.0, 360.0, 360.0), MON);
        assert_eq!(p.min, Pos2::new(1910.0, 960.0));
        assert_eq!(p.size(), PEEK_SIZE);
    }

    #[test]
    fn expand_keeps_right_edge_when_snapped_right() {
        let mut s = Shell::default();
        let r = rect(1560.0, 100.0, 360.0, 360.0);
        s.update(input(0.0, r, true));
        s.update(input(1.0, r, true));
        assert_eq!(s.snapped(), Some(Edge::Right));
        let cmds = s.toggle_expanded(Some(r), Some(MON));
        assert!(s.expanded);
        assert!(cmds.contains(&ViewportCommand::InnerSize(EXPANDED_SIZE)));
        assert!(cmds.contains(&ViewportCommand::OuterPosition(Pos2::new(1280.0, 100.0))));
    }

    #[test]
    fn pin_toggles_window_level_and_opacity_clamps() {
        let mut s = Shell::default();
        assert_eq!(
            s.toggle_pin(),
            ViewportCommand::WindowLevel(egui::WindowLevel::Normal)
        );
        assert_eq!(
            s.toggle_pin(),
            ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop)
        );
        s.set_opacity(0.0);
        assert_eq!(s.opacity, 0.2);
        s.set_opacity(3.0);
        assert_eq!(s.opacity, 1.0);
    }
}
