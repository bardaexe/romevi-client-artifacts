//! Recent completion speed for the loading display; this never schedules work.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_secs(2);
const SAMPLES: usize = 48;

pub(super) struct Timing {
    began: Instant,
    changed: Instant,
    made: u64,
    samples: VecDeque<(Instant, u64)>,
}

pub(super) struct Reading {
    pub elapsed: Duration,
    pub per_second: Option<f64>,
    pub remaining: Option<Duration>,
}

impl Timing {
    pub fn new(now: Instant) -> Self {
        let mut timing = Self {
            began: now,
            changed: now,
            made: 0,
            samples: VecDeque::with_capacity(SAMPLES),
        };
        timing.samples.push_back((now, 0));
        timing
    }

    pub fn reset(&mut self, now: Instant) {
        self.began = now;
        self.changed = now;
        self.made = 0;
        self.samples.clear();
        self.samples.push_back((now, 0));
    }

    pub fn observe(&mut self, now: Instant, made: u64, waiting: u64) -> Reading {
        if made != self.made {
            self.changed = now;
            self.made = made;
        }
        // Keep the sample just before the window boundary, with a fixed
        // capacity even if the caller refreshes faster than the usual 4 Hz.
        while self.samples.len() >= SAMPLES
            || self.samples.get(1).is_some_and(|(at, _)| now.saturating_duration_since(*at) >= WINDOW)
        {
            self.samples.pop_front();
        }
        self.samples.push_back((now, made));
        let elapsed = now.saturating_duration_since(self.began);
        let mut reading = Reading { elapsed, per_second: None, remaining: None };
        if waiting == 0 {
            reading.remaining = Some(Duration::ZERO);
        }
        let Some(&(at, before)) = self.samples.front() else { return reading };
        let period = now.saturating_duration_since(at);
        let completed = made.saturating_sub(before);
        if period < SETTLE || completed < 4 || now.saturating_duration_since(self.changed) >= WINDOW {
            return reading;
        }
        let Ok(completed_rate) = u32::try_from(completed) else { return reading };
        reading.per_second = Some(f64::from(completed_rate) / period.as_secs_f64());
        // Integer arithmetic avoids NaN/infinite ETAs and rounding a
        // positive fraction of a second down to "finished".
        reading.remaining = period.as_nanos()
            .checked_mul(u128::from(waiting))
            .map(|nanos| nanos / u128::from(completed))
            .and_then(|nanos| u64::try_from(nanos).ok())
            .map(Duration::from_nanos);
        reading
    }
}

pub(super) fn clock(duration: Duration, round_up: bool) -> String {
    let seconds = duration.as_secs().saturating_add(u64::from(round_up && duration.subsec_nanos() != 0));
    if seconds >= 360_000 {
        "99h+".into()
    } else if seconds >= 3_600 {
        format!("{:02}:{:02}:{:02}", seconds / 3_600, seconds / 60 % 60, seconds % 60)
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_from_observed_completion_speed() {
        // Given a fresh batch.
        let start = Instant::now();
        let mut timing = Timing::new(start);
        // When 20 pipelines finish in two seconds, with 80 still queued.
        let reading = timing.observe(start + Duration::from_secs(2), 20, 80);
        // Then the estimate is eight seconds at ten pipelines a second.
        assert_eq!(reading.remaining, Some(Duration::from_secs(8)));
        assert!(reading.per_second.is_some_and(|rate| (rate - 10.0).abs() < f64::EPSILON));
    }

    #[test]
    fn uses_recent_speed_when_compiles_slow_down() {
        // Given an initially fast batch that slows to ten pipelines a second.
        let start = Instant::now();
        let mut timing = Timing::new(start);
        timing.observe(start + Duration::from_secs(5), 100, 300);
        timing.observe(start + Duration::from_secs(10), 200, 200);
        timing.observe(start + Duration::from_secs(15), 250, 150);
        // When the next sample arrives at the slower speed.
        let reading = timing.observe(start + Duration::from_secs(20), 300, 100);
        // Then the estimate uses the recent ten seconds, not the lifetime mean.
        assert_eq!(reading.remaining, Some(Duration::from_secs(10)));
    }

    #[test]
    fn increases_estimate_when_more_work_is_queued() {
        // Given ten completions per second and an expanding queue.
        let start = Instant::now();
        let mut timing = Timing::new(start);
        timing.observe(start + Duration::from_secs(2), 20, 80);
        // When 900 pipelines remain after the next ten finish.
        let reading = timing.observe(start + Duration::from_secs(3), 30, 900);
        // Then the estimate includes the new work.
        assert_eq!(reading.remaining, Some(Duration::from_secs(90)));
    }

    #[test]
    fn withdraws_stale_estimate_when_no_pipeline_finishes() {
        // Given a batch that was progressing.
        let start = Instant::now();
        let mut timing = Timing::new(start);
        timing.observe(start + Duration::from_secs(2), 20, 80);
        // When no further pipeline has finished for ten seconds.
        let reading = timing.observe(start + Duration::from_secs(12), 20, 80);
        // Then a stale countdown is not shown.
        assert!(reading.remaining.is_none());
        assert!(reading.per_second.is_none());
        assert_eq!(reading.elapsed, Duration::from_secs(12));
    }

    #[test]
    fn waits_for_a_useful_sample_before_estimating() {
        // Given a new batch with a fast initial cache hit.
        let start = Instant::now();
        let mut timing = Timing::new(start);
        // When less than two seconds have been measured.
        let reading = timing.observe(start + Duration::from_secs(1), 100, 100);
        // Then the short burst is not projected across the whole queue.
        assert!(reading.remaining.is_none());
    }

    #[test]
    fn resets_elapsed_and_speed_between_batches() {
        // Given a completed batch and a later batch starting.
        let start = Instant::now();
        let mut timing = Timing::new(start);
        timing.observe(start + Duration::from_secs(2), 20, 0);
        let next = start + Duration::from_secs(60);
        timing.reset(next);
        // When the later batch has run for one second.
        let reading = timing.observe(next + Duration::from_secs(1), 1, 100);
        // Then the previous batch's time and speed do not carry over.
        assert_eq!(reading.elapsed, Duration::from_secs(1));
        assert!(reading.remaining.is_none());
    }

    #[test]
    fn completes_without_needing_a_speed_sample() {
        // Given a small batch.
        let start = Instant::now();
        let mut timing = Timing::new(start);
        // When all work finishes before the estimate settles.
        let reading = timing.observe(start + Duration::from_millis(250), 1, 0);
        // Then no time remains.
        assert_eq!(reading.remaining, Some(Duration::ZERO));
    }

    #[test]
    fn rounds_positive_remaining_time_up() {
        // Given less than one second remaining.
        let remaining = Duration::from_millis(100);
        // When formatting the estimate.
        let text = clock(remaining, true);
        // Then it does not display zero before completion.
        assert_eq!(text, "00:01");
    }
}
