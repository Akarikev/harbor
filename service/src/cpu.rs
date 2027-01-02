use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(10);
const RECENT: Duration = Duration::from_millis(1500);
const MIN_GAP: Duration = Duration::from_millis(250);
const JUMP: f64 = 10.0;

pub struct Samples(VecDeque<(Instant, u64)>);

impl Samples {
    pub fn since(process_start: Instant) -> Self {
        Self(VecDeque::from([(process_start, 0)]))
    }

    pub fn percent(&mut self, now: Instant, ticks: u64, ticks_per_second: u64) -> f64 {
        let age = |at: Instant| now.duration_since(at);
        while self.0.len() > 1 && age(self.0[0].0) > WINDOW && age(self.0[1].0) >= RECENT {
            self.0.pop_front();
        }

        let since = |(at, before): (Instant, u64)| {
            let seconds = ticks.saturating_sub(before) as f64 / ticks_per_second as f64;
            100.0 * seconds / age(at).as_secs_f64()
        };
        let mut percent = -1.0;
        if let Some(&oldest) = self.0.front()
            && age(oldest.0) >= MIN_GAP
        {
            percent = since(oldest);
            let recent = self.0.iter().rposition(|(at, _)| age(*at) >= RECENT);
            if let Some(index) = recent
                && (since(self.0[index]) - percent).abs() >= JUMP
            {
                percent = since(self.0[index]);
                self.0.drain(..index);
            }
        }

        if self.0.back().is_none_or(|(at, _)| age(*at) >= MIN_GAP) {
            self.0.push_back((now, ticks));
        }
        percent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readings(polls: &[(u64, u64)]) -> Vec<f64> {
        let start = Instant::now();
        let mut samples = Samples::since(start);
        let read = |&(milliseconds, ticks)| {
            samples.percent(start + Duration::from_millis(milliseconds), ticks, 100)
        };
        polls.iter().map(read).collect()
    }

    fn rounded(polls: &[(u64, u64)]) -> Vec<i64> {
        readings(polls)
            .iter()
            .map(|percent| percent.round() as i64)
            .collect()
    }

    #[test]
    fn starts_with_the_average_since_the_process_started() {
        assert_eq!(readings(&[(100, 5)]), [-1.0]);
        assert_eq!(rounded(&[(100_000, 500), (100_300, 503)]), [5, 5]);
    }

    #[test]
    fn single_ticks_do_not_show() {
        let polls: Vec<_> = (0..20)
            .map(|poll| (60_000 + poll * 2000, poll / 3))
            .collect();
        assert!(rounded(&polls).iter().all(|percent| *percent == 0));
    }

    #[test]
    fn a_stuck_process_shows_at_the_next_poll_and_so_does_its_end() {
        let ticks = [0, 0, 0, 0, 0, 0, 200, 400, 400, 400];
        let polls: Vec<_> = (0..).map(|poll| 60_000 + poll * 2000).zip(ticks).collect();
        assert_eq!(readings(&polls)[5..], [0.0, 100.0, 100.0, 0.0, 0.0]);
    }

    #[test]
    fn a_process_stuck_since_long_after_its_start_shows_at_the_second_poll() {
        assert_eq!(readings(&[(100_000, 200), (102_000, 400)])[1], 100.0);
    }
}
