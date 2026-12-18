//! Touch gesture state machine (`350 ms` hold / `8 px` move threshold) for [`InputResolver`].

use eframe::egui::{Pos2, Rect};
use few_core::command::{EmSource, Mode, SimCommand};

use super::{
    hit_test_source, screen_to_norm, InputResolver, ResolvedFrame, DEFAULT_EM_SOURCE_FREQ,
    TOUCH_LONG_PRESS_SECS, TOUCH_MOVE_THRESHOLD_PX,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TouchState {
    Idle,
    Pending {
        start: Pos2,
        start_time: f64,
        hit_source: Option<u32>,
    },
    LeftDrag {
        last: Pos2,
        source_id: Option<u32>,
    },
    RightDrag,
}

impl InputResolver {
    pub(super) fn on_touch_down(
        &mut self,
        pos: Pos2,
        time: f64,
        mode: Mode,
        canvas: Rect,
        em_sources: &[EmSource],
    ) {
        if !canvas.contains(pos) {
            return;
        }
        let hit_source = if mode == Mode::Em {
            hit_test_source(pos, canvas, em_sources)
        } else {
            None
        };
        self.touch = TouchState::Pending {
            start: pos,
            start_time: time,
            hit_source,
        };
    }

    pub(super) fn on_touch_hold(
        &mut self,
        time: f64,
        mode: Mode,
        canvas: Rect,
        out: &mut ResolvedFrame,
    ) {
        if let TouchState::Pending {
            start, start_time, ..
        } = self.touch
        {
            if time - start_time >= TOUCH_LONG_PRESS_SECS {
                self.touch = TouchState::RightDrag;
                if let Some((nx, ny)) = screen_to_norm(start, canvas) {
                    out.commands.push(self.right_paint_cmd(mode, nx, ny));
                }
            }
        }
    }

    pub(super) fn on_touch_move(
        &mut self,
        pos: Pos2,
        time: f64,
        mode: Mode,
        canvas: Rect,
        out: &mut ResolvedFrame,
    ) {
        let Some((nx, ny)) = screen_to_norm(pos, canvas) else {
            return;
        };
        match self.touch {
            TouchState::Idle => {}
            TouchState::Pending {
                start,
                start_time,
                hit_source,
            } => {
                if time - start_time >= TOUCH_LONG_PRESS_SECS {
                    self.touch = TouchState::RightDrag;
                    out.commands.push(self.right_paint_cmd(mode, nx, ny));
                } else if pos.distance(start) > TOUCH_MOVE_THRESHOLD_PX {
                    // Moved > 8 px before 350 ms -> commit to Left-drag.
                    self.touch = TouchState::LeftDrag {
                        last: pos,
                        source_id: hit_source,
                    };
                    match (mode, hit_source) {
                        (Mode::Fluid, _) => {
                            if let Some((sx, sy)) = screen_to_norm(start, canvas) {
                                out.commands.push(SimCommand::FluidStroke {
                                    x0: sx,
                                    y0: sy,
                                    x1: nx,
                                    y1: ny,
                                    radius_cells: self.brush_radius,
                                    dye: 1.0,
                                });
                            }
                        }
                        (Mode::Em, Some(id)) => {
                            out.commands
                                .push(SimCommand::MoveEmSource { id, x: nx, y: ny });
                        }
                        (Mode::Em, None) => {}
                    }
                }
            }
            TouchState::LeftDrag { last, source_id } => {
                match (mode, source_id) {
                    (Mode::Fluid, _) => {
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
                    }
                    (Mode::Em, Some(id)) => {
                        out.commands
                            .push(SimCommand::MoveEmSource { id, x: nx, y: ny });
                    }
                    (Mode::Em, None) => {}
                }
                self.touch = TouchState::LeftDrag {
                    last: pos,
                    source_id,
                };
            }
            TouchState::RightDrag => {
                out.commands.push(self.right_paint_cmd(mode, nx, ny));
            }
        }
    }

    pub(super) fn on_touch_up(
        &mut self,
        pos: Pos2,
        time: f64,
        mode: Mode,
        canvas: Rect,
        out: &mut ResolvedFrame,
    ) {
        let prev = std::mem::replace(&mut self.touch, TouchState::Idle);
        let Some((nx, ny)) = screen_to_norm(pos, canvas) else {
            return;
        };
        match prev {
            TouchState::Pending {
                start_time,
                hit_source,
                ..
            } => {
                if time - start_time >= TOUCH_LONG_PRESS_SECS {
                    out.commands.push(self.right_paint_cmd(mode, nx, ny));
                } else {
                    match (mode, hit_source) {
                        (Mode::Fluid, _) => out.commands.push(SimCommand::FluidBurst {
                            x: nx,
                            y: ny,
                            radius_cells: self.brush_radius,
                            impulse: 1.5,
                            dye: 1.0,
                        }),
                        (Mode::Em, Some(id)) => {
                            out.commands.push(SimCommand::ToggleEmSourceWaveform { id });
                        }
                        (Mode::Em, None) => out.commands.push(SimCommand::PlaceEmSource {
                            x: nx,
                            y: ny,
                            waveform: self.em_waveform,
                            freq: DEFAULT_EM_SOURCE_FREQ,
                            phase_rad: 0.0,
                        }),
                    }
                }
            }
            TouchState::LeftDrag {
                source_id: None, ..
            } if mode == Mode::Em => {
                out.commands.push(SimCommand::PlaceEmSource {
                    x: nx,
                    y: ny,
                    waveform: self.em_waveform,
                    freq: DEFAULT_EM_SOURCE_FREQ,
                    phase_rad: 0.0,
                });
            }
            _ => {}
        }
    }
}
