//! Fixed-step scheduler (ARCHITECTURE.md section 4).
//!
//! An elapsed-time accumulator turns wall time times `speed` into whole simulation ticks,
//! so speed does not depend on monitor refresh rate, focus or extra egui layout passes.

/// Nominal tick period at 1x speed.
pub const BASE_STEP: f64 = 1.0 / 60.0;
/// Largest wall-time gap credited per frame (a stalled frame does not cause a burst).
pub const CATCH_UP: f64 = 0.05;
/// Most ticks advanced in one displayed frame (covers 4x at 30 FPS: 8 ticks).
pub const MAX_STEPS: u32 = 8;
/// Presentation period while the window is unfocused (30 FPS cap).
pub const UNFOCUSED_PERIOD: f64 = 1.0 / 30.0;
/// Speed ladder used by `[` and `]`.
pub const SPEEDS: [f32; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];
const EPS: f64 = 1e-9;

#[derive(Debug, Default)]
pub struct Clock {
    acc: f64,
    last: Option<f64>,
    single_step: bool,
    next_present: f64,
}

impl Clock {
    /// Forget the previous frame time (resume from pause, hide or peek).
    pub fn reset(&mut self) {
        self.last = None;
        self.acc = 0.0;
    }

    /// Queue exactly one tick for the next `advance` call.
    pub fn request_single_step(&mut self) {
        self.single_step = true;
    }

    /// True while a requested single step has not been consumed.
    pub fn step_pending(&self) -> bool {
        self.single_step
    }

    /// Ticks to advance this displayed frame. `running` is false when paused, hidden or peeked.
    pub fn advance(&mut self, now: f64, speed: f32, running: bool) -> u32 {
        let single = std::mem::take(&mut self.single_step);
        if !running {
            self.reset();
            return u32::from(single);
        }
        let Some(last) = self.last.replace(now) else {
            return u32::from(single);
        };
        self.acc += (now - last).clamp(0.0, CATCH_UP) * f64::from(speed.max(0.0));
        let mut ticks = 0;
        while self.acc + EPS >= BASE_STEP && ticks < MAX_STEPS {
            self.acc -= BASE_STEP;
            ticks += 1;
        }
        if ticks == MAX_STEPS {
            // Overload: drop excess debt so the UI stays responsive.
            self.acc = self.acc.min(BASE_STEP);
        }
        self.acc = self.acc.max(0.0);
        ticks.max(u32::from(single))
    }

    /// Presentation gate: true when a frame should be produced now. Unfocused windows
    /// present at most every `UNFOCUSED_PERIOD`, however often input wakes the loop.
    pub fn should_present(&mut self, now: f64, focused: bool) -> bool {
        if focused || now + EPS >= self.next_present {
            self.next_present = now + if focused { 0.0 } else { UNFOCUSED_PERIOD };
            true
        } else {
            false
        }
    }

    /// Seconds until the unfocused gate opens again.
    pub fn until_present(&self, now: f64) -> f64 {
        (self.next_present - now).max(0.0)
    }
}

/// Nearest ladder speed (settings may hold any value).
pub fn snap_speed(speed: f32) -> f32 {
    SPEEDS
        .into_iter()
        .min_by(|a, b| (a - speed).abs().total_cmp(&(b - speed).abs()))
        .unwrap_or(1.0)
}

/// Next speed on the ladder, up (`]`) or down (`[`).
pub fn step_speed(speed: f32, up: bool) -> f32 {
    let i = SPEEDS
        .iter()
        .position(|&s| s >= speed - 1e-6)
        .unwrap_or(SPEEDS.len() - 1);
    let j = if up {
        (i + 1).min(SPEEDS.len() - 1)
    } else {
        i.saturating_sub(1)
    };
    SPEEDS[j]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run `seconds` of frames at `fps` and return the total ticks.
    fn run(fps: f64, speed: f32, seconds: f64) -> u32 {
        let mut c = Clock::default();
        let frames = (seconds * fps).round() as u32;
        (0..=frames)
            .map(|k| c.advance(f64::from(k) / fps, speed, true))
            .sum()
    }

    #[test]
    fn quarter_speed() {
        let t = run(60.0, 0.25, 4.0);
        assert!((59..=60).contains(&t), "{t}");
    }

    #[test]
    fn four_x_at_60_and_30_fps() {
        let a = run(60.0, 4.0, 2.0);
        let b = run(30.0, 4.0, 2.0);
        assert!((479..=480).contains(&a), "{a}");
        assert!((479..=480).contains(&b), "{b}");
    }

    #[test]
    fn tick_count_independent_of_refresh_rate() {
        for speed in SPEEDS {
            let rates: Vec<u32> = [30.0, 60.0, 144.0]
                .iter()
                .map(|&f| run(f, speed, 3.0))
                .collect();
            let lo = *rates.iter().min().unwrap();
            let hi = *rates.iter().max().unwrap();
            assert!(hi - lo <= 1, "speed {speed}: {rates:?}");
        }
    }

    #[test]
    fn stall_is_capped_and_overload_drops_debt() {
        let mut c = Clock::default();
        c.advance(0.0, 4.0, true);
        // A 2 s stall credits only CATCH_UP * 4 = 0.2 s = 12 ticks, capped at 8.
        assert_eq!(c.advance(2.0, 4.0, true), MAX_STEPS);
        // Debt beyond one step was dropped, so the next normal frame is not a burst.
        assert!(c.advance(2.0 + 1.0 / 60.0, 4.0, true) <= 5);
    }

    #[test]
    fn pause_resets_and_resume_starts_clean() {
        let mut c = Clock::default();
        c.advance(0.0, 1.0, true);
        c.advance(0.1, 1.0, true);
        assert_eq!(c.advance(5.0, 1.0, false), 0);
        // First frame after resume credits no time.
        assert_eq!(c.advance(9.0, 1.0, true), 0);
        assert_eq!(c.advance(9.0 + 1.0 / 60.0, 1.0, true), 1);
    }

    #[test]
    fn single_step_consumed_exactly_once() {
        let mut c = Clock::default();
        c.request_single_step();
        assert!(c.step_pending());
        assert_eq!(c.advance(1.0, 1.0, false), 1);
        assert!(!c.step_pending());
        assert_eq!(c.advance(1.1, 1.0, false), 0);
    }

    #[test]
    fn unfocused_gate_caps_presentation() {
        let mut c = Clock::default();
        let presented = (0..1000)
            .filter(|&k| c.should_present(f64::from(k) * 0.001, false))
            .count();
        assert!((30..=31).contains(&presented), "{presented}");
        let mut c = Clock::default();
        assert!((0..10).all(|k| c.should_present(f64::from(k) * 0.001, true)));
    }

    #[test]
    fn speed_ladder() {
        assert_eq!(step_speed(1.0, true), 2.0);
        assert_eq!(step_speed(4.0, true), 4.0);
        assert_eq!(step_speed(0.25, false), 0.25);
        assert_eq!(step_speed(1.0, false), 0.5);
        assert_eq!(snap_speed(3.1), 4.0);
        assert_eq!(snap_speed(f32::NAN), 0.25);
    }
}
