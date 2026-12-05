//! Frame pacing shared by the game loop and any future background service.
//!
//! The original sleeps away most of the frame and spins out the last
//! millisecond because `Sleep` overshoots. The same strategy is kept so the
//! game feels identical; 0 or a negative limit disables pacing.

use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct FrameLimiter {
    period: Option<Duration>,
    deadline: Instant,
}

impl FrameLimiter {
    pub fn new(fps: i32) -> Self {
        Self {
            period: frame_period(fps),
            deadline: Instant::now(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.period.is_some()
    }

    /// Call once per completed frame. Returns immediately when disabled.
    pub fn wait(&mut self) {
        let Some(period) = self.period else {
            return;
        };
        let now = Instant::now();
        let remaining = self.deadline.saturating_duration_since(now);
        if remaining > Duration::from_millis(2) {
            thread::sleep(remaining - Duration::from_millis(2));
        }
        while Instant::now() < self.deadline {
            std::hint::spin_loop();
        }
        self.deadline = advance(self.deadline, Instant::now(), period);
    }
}

/// The editable FPS limit and the engine's own maximum tick rate. Zero means
/// unlimited on either side; the slower limit wins.
pub fn effective_fps(user_fps: i32, engine_max_tick: f32) -> i32 {
    let user = user_fps.max(0);
    let engine = if engine_max_tick > 0.0 {
        engine_max_tick.round() as i32
    } else {
        0
    };
    match (user, engine) {
        (0, 0) => 0,
        (0, engine) => engine,
        (user, 0) => user,
        (user, engine) => user.min(engine),
    }
}

pub fn frame_period(fps: i32) -> Option<Duration> {
    if fps <= 0 {
        return None;
    }
    Some(Duration::from_secs_f64(1.0 / f64::from(fps)))
}

/// Next deadline; if a frame took longer than its budget the schedule resets
/// instead of accumulating debt and running a burst of catch-up frames.
fn advance(deadline: Instant, now: Instant, period: Duration) -> Instant {
    let next = deadline + period;
    if next < now { now } else { next }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disables_for_zero_and_negative_limits() {
        assert!(!FrameLimiter::new(0).enabled());
        assert!(!FrameLimiter::new(-5).enabled());
    }

    #[test]
    fn converts_fps_to_period() {
        assert_eq!(
            frame_period(120),
            Some(Duration::from_secs_f64(1.0 / 120.0))
        );
    }

    #[test]
    fn effective_limit_takes_the_slower_cap() {
        assert_eq!(effective_fps(120, 0.0), 120);
        assert_eq!(effective_fps(0, 60.0), 60);
        assert_eq!(effective_fps(120, 30.0), 30);
        assert_eq!(effective_fps(0, 0.0), 0);
    }

    #[test]
    fn late_frames_reset_instead_of_accumulating() {
        let base = Instant::now();
        let period = Duration::from_millis(10);
        let late = base + Duration::from_millis(35);
        assert_eq!(advance(base, late, period), late);
        let on_time = base + Duration::from_millis(5);
        assert_eq!(advance(base, on_time, period), base + period);
    }
}
