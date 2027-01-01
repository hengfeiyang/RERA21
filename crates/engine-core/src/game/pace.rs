//! Single-player simulation deadlines. A paint, a simulation step and an
//! operating-system wakeup are independent events. Network turns stay external.
use crate::config::{DEFAULT_SPEED, MAX_SPEED, MIN_SPEED};
use rera21_match::clock::playback_hz;
use web_time::{Duration, Instant};

const QUANTUM: Duration = Duration::from_millis(16);
const UNIT: u128 = 1_000_000_000;

/// Elapsed play time uses 60 whole 16 ms intervals per displayed second.
/// Measure both ends against one origin so redraws never round away time.
/// Simulation steps, speed changes and countdowns do not use this clock.
#[derive(Default)]
pub(super) struct MatchTime {
    origin: Option<Instant>,
    running_since: Option<u128>,
    banked: u128,
}

impl MatchTime {
    /// Preserve the partial second as well as the displayed integer counter.
    pub(super) fn saved_quanta(&mut self, now: Instant) -> u64 {
        self.sample(now, false);
        self.banked.min(u128::from(u64::MAX)) as u64
    }

    pub(super) fn restored(quanta: u64) -> Self {
        Self {
            banked: quanta.into(),
            ..Self::default()
        }
    }

    pub(super) fn sample(&mut self, now: Instant, running: bool) -> u32 {
        if !running && self.running_since.is_none() {
            return (self.banked / 60) as u32;
        }
        let origin = *self.origin.get_or_insert(now);
        let current = now.saturating_duration_since(origin).as_millis() / QUANTUM.as_millis();
        let active = self
            .running_since
            .map_or(0, |start| current.saturating_sub(start));
        let total = self.banked + active;
        if running {
            self.running_since.get_or_insert(current);
        } else {
            self.running_since = None;
            self.banked = total;
        }
        (total / 60) as u32
    }
}

/// Count billionths of a step. Repeated polls, renders and input events at
/// the same instant cannot create additional work or change the step phase.
pub(super) struct LocalPace {
    level: u32,
    last: Option<Instant>,
    credit: u128,
}

impl Default for LocalPace {
    fn default() -> Self {
        Self {
            level: DEFAULT_SPEED,
            last: None,
            credit: 0,
        }
    }
}

impl LocalPace {
    pub(super) fn reset(&mut self) {
        self.last = None;
        self.credit = 0;
    }

    /// Pair turns with paints only when a turn lasts one to two frames.
    /// Slow speeds still allow extra frames for input and interpolation.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub(super) fn presentation_period(&self, frame: Duration) -> Option<Duration> {
        let period = Duration::from_secs(1) / playback_hz(self.level);
        (frame..frame * 2).contains(&period).then_some(period)
    }

    pub(super) fn speed(&self) -> u32 {
        self.level
    }

    pub(super) fn set_local_speed(&mut self, level: u32) {
        self.change_at(level, Instant::now());
    }

    fn change_at(&mut self, level: u32, now: Instant) {
        let level = level.clamp(MIN_SPEED, MAX_SPEED);
        if self.level != level {
            // Time up to the click still belongs to the previous gear.
            self.account(now);
            self.level = level;
        }
    }

    pub(super) fn suspend(&mut self, now: Instant) {
        self.account(now);
        self.last = None;
    }

    fn earned(&self, now: Instant) -> u128 {
        self.last.map_or(0, |last| {
            now.saturating_duration_since(last).as_nanos() * u128::from(playback_hz(self.level))
        })
    }

    fn account(&mut self, now: Instant) {
        if self.last.is_some() {
            self.credit += self.earned(now);
            self.last = Some(now);
        }
    }

    /// Dispatch bounded batches so input and presentation can interrupt catch-up.
    pub(super) fn poll(&mut self, now: Instant, batch: u32) -> (u32, Instant) {
        debug_assert_ne!(batch, 0);
        self.credit += self.earned(now);
        self.last = Some(now);
        let due = (self.credit / UNIT).min(u128::from(batch)) as u32;
        self.credit -= u128::from(due) * UNIT;
        let remaining = UNIT.saturating_sub(self.credit);
        let nanos = remaining.div_ceil(u128::from(playback_hz(self.level)));
        (due, now + Duration::from_nanos(nanos as u64))
    }

    pub(super) fn alpha(&self) -> f64 {
        self.fraction(Instant::now())
    }

    fn fraction(&self, now: Instant) -> f64 {
        (self.credit + self.earned(now)).min(UNIT) as f64 / UNIT as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_clock_counts_whole_intervals_across_redraws_and_speed_changes() {
        let mut time = MatchTime::default();
        let mut pace = LocalPace::default();
        let start = Instant::now();
        for ms in 0..=1920 {
            let now = start + Duration::from_millis(ms);
            if ms == 200 {
                pace.change_at(5, now);
            }
            if ms == 900 {
                pace.change_at(6, now);
            }
            if ms == 1200 {
                pace.change_at(1, now);
            }
            let _ = pace.poll(now, 1);
            assert_eq!(time.sample(now, true), (ms / 960) as u32);
        }
    }

    #[test]
    fn inactive_intervals_do_not_accumulate_or_discard_partial_seconds() {
        let mut time = MatchTime::default();
        let origin = Instant::now();
        let at = |ms| origin + Duration::from_millis(ms);
        assert_eq!(time.sample(at(0), false), 0);
        assert_eq!(time.sample(at(2000), true), 0);
        assert_eq!(time.sample(at(2487), false), 0);
        assert_eq!(time.sample(at(8050), false), 0);
        assert_eq!(time.sample(at(8464), true), 0);
        assert_eq!(time.sample(at(8943), true), 0);
        assert_eq!(time.sample(at(8944), true), 1);
        assert_eq!(time.sample(at(9904), false), 2);
        assert_eq!(time.sample(at(80000), false), 2);
        let mut rematch = MatchTime::default();
        assert_eq!(rematch.sample(at(80000), true), 0);
    }

    #[test]
    fn presentation_tracks_single_frame_intervals_across_speed_changes() {
        let mut clock = LocalPace::default();
        let frame = Duration::from_millis(15);
        for level in MIN_SPEED..=MAX_SPEED {
            clock.set_local_speed(level);
            let expected = match level {
                5 => Some(Duration::from_secs(1) / 45),
                6 => Some(Duration::from_secs(1) / 60),
                _ => None,
            };
            assert_eq!(clock.presentation_period(frame), expected);
        }
    }

    #[test]
    fn six_gears_are_monotonic_and_independent_of_poll_frequency() {
        for (level, hz) in [(1, 12), (2, 15), (3, 20), (4, 30), (5, 45), (6, 60)] {
            for polls in [24, 60, 144, 2_000] {
                let mut clock = LocalPace::default();
                let start = Instant::now();
                clock.change_at(level, start);
                let mut steps = 0;
                for i in 0..=polls {
                    let now = start + Duration::from_secs(1) * i / polls;
                    let (count, deadline) = clock.poll(now, 8);
                    steps += count;
                    assert!(deadline > now);
                    assert_eq!(clock.poll(now, 8), (0, deadline));
                }
                assert_eq!(steps, hz);
            }
        }
    }

    #[test]
    fn late_wake_preserves_the_render_phase_inside_a_timed_turn() {
        let mut c = LocalPace::default();
        let start = Instant::now();
        c.change_at(3, start);
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(c.poll(start, 1), (0, at(50)));
        assert_eq!(c.fraction(at(25)), 0.5);
        assert_eq!(c.poll(at(60), 1), (1, at(100)));
        assert_eq!(c.fraction(at(60)), 0.2);
        assert_eq!(c.fraction(at(75)), 0.5);
        assert_eq!(c.fraction(at(108)), 1.0);
    }

    #[test]
    fn changing_gears_mid_step_preserves_the_fraction_and_deadline() {
        let mut c = LocalPace::default();
        let start = Instant::now();
        c.poll(start, 8);
        let switch = start + Duration::from_millis(25);
        c.change_at(6, switch);
        assert_eq!(c.fraction(switch), 0.75);
        let (count, deadline) = c.poll(switch, 8);
        assert_eq!(count, 0);
        assert_eq!(deadline - switch, Duration::from_nanos(4_166_667));
        assert_eq!(c.poll(deadline - Duration::from_nanos(1), 8).0, 0);
        assert_eq!(c.poll(deadline, 8).0, 1);
    }

    #[test]
    fn all_gears_keep_every_step_through_late_wakes() {
        for (level, hz) in [(1, 12), (2, 15), (3, 20), (4, 30), (5, 45), (6, 60)] {
            let mut c = LocalPace::default();
            let t = Instant::now();
            c.change_at(level, t);
            let mut sum = 0;
            for n in [0, 1, 8, 21, 119, 998, 999, 1000, 2001, 3037, 9000] {
                let now = t + Duration::from_millis(n);
                loop {
                    let (count, deadline) = c.poll(now, 8);
                    sum += count;
                    if deadline > now {
                        break;
                    }
                    assert_eq!(count, 8);
                }
                assert_eq!(sum as u64, hz * n / 1000);
            }
        }
    }

    #[test]
    fn change_speed_and_pause_keep_earned_time_only() {
        let mut c = LocalPace::default();
        let t = Instant::now();
        c.change_at(6, t);
        c.poll(t, 8);
        c.suspend(t + Duration::from_millis(375)); // 22.5 steps
        let resume = t + Duration::from_secs(22);
        c.change_at(1, resume);
        assert_eq!(c.poll(resume, 8), (8, resume));
        assert_eq!(c.poll(resume, 8), (8, resume));
        assert_eq!(c.poll(resume, 8).0, 6);
        assert_eq!(c.fraction(resume), 0.5);
        c.change_at(3, resume + Duration::from_millis(25));
        assert_eq!(c.poll(resume + Duration::from_millis(85), 8).0, 2);
        c.reset();
        assert_eq!(c.poll(resume + Duration::from_secs(10), 8).0, 0);
    }
}
