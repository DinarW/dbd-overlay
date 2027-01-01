//! The timers that are running.

use std::time::{Duration, Instant};

/// Pressing the key again within this time stops the timer.
pub const TWICE: Duration = Duration::from_millis(500);
/// How long a timer still shows that its time is over.
pub const OVER: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    /// The timer's place in the settings.
    pub timer: usize,
    /// Another number means that the time started again.
    pub round: u32,
    pub over: bool,
    /// How much time was left when this round started.
    pub left: Duration,
    started: Instant,
}

/// Each timer of the settings runs at most once at a time.
#[derive(Default)]
pub struct Countdowns {
    running: Vec<Countdown>,
    /// The number of the last start.
    round: u32,
}

impl Countdowns {
    /// In the order of the settings.
    pub fn running(&self) -> &[Countdown] {
        &self.running
    }

    /// The key of a timer was pressed. Starts it, also when it is running
    /// already, unless a second press makes it shorter. A quick second press
    /// stops it instead. Returns the round that started.
    pub fn press(
        &mut self,
        timer: usize,
        time: Duration,
        shortened_by: Option<Duration>,
        now: Instant,
    ) -> Option<Countdown> {
        let place = self.running.partition_point(|c| c.timer < timer);
        let mut left = time;
        if self.running.get(place).is_some_and(|c| c.timer == timer) {
            let old = self.running.remove(place);
            let passed = now.duration_since(old.started);
            if passed < TWICE {
                return None;
            }
            if let Some(shorter) = shortened_by.filter(|_| !old.over) {
                left = old.left.saturating_sub(passed + shorter);
            }
        }
        self.round += 1;
        let started = Countdown {
            timer,
            round: self.round,
            over: false,
            left,
            started: now,
        };
        self.running.insert(place, started);
        Some(started)
    }

    /// The time of a round is over. Returns false if it was stopped or started
    /// again before.
    pub fn end(&mut self, round: u32) -> bool {
        let ended = self.running.iter_mut().find(|c| c.round == round);
        ended.map(|countdown| countdown.over = true).is_some()
    }

    /// Takes a round away that has shown for long enough that it is over.
    pub fn remove(&mut self, round: u32) {
        self.running.retain(|countdown| countdown.round != round);
    }

    pub fn clear(&mut self) {
        self.running.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timers(countdowns: &Countdowns) -> Vec<usize> {
        countdowns.running().iter().map(|c| c.timer).collect()
    }

    const TIME: Duration = Duration::from_secs(45);

    fn press(countdowns: &mut Countdowns, timer: usize, now: Instant) -> Option<u32> {
        let started = countdowns.press(timer, TIME, None, now)?;
        assert_eq!(started.left, TIME);
        Some(started.round)
    }

    #[test]
    fn a_second_press_starts_again_and_a_quick_one_stops() {
        let mut countdowns = Countdowns::default();
        let now = Instant::now();
        let first = press(&mut countdowns, 0, now).unwrap();
        let later = now + Duration::from_secs(20);
        let second = press(&mut countdowns, 0, later).unwrap();
        assert_ne!(first, second);
        assert_eq!(timers(&countdowns), [0]);
        assert!(!countdowns.end(first), "it started again since");
        assert!(!countdowns.running()[0].over);

        let quick = later + TWICE / 2;
        assert_eq!(press(&mut countdowns, 0, quick), None);
        assert!(countdowns.running().is_empty());
        assert!(!countdowns.end(second));
        assert!(press(&mut countdowns, 0, quick).is_some());
    }

    #[test]
    fn timers_keep_the_order_of_the_settings() {
        let mut countdowns = Countdowns::default();
        let now = Instant::now();
        for timer in [2, 0, 3, 1] {
            press(&mut countdowns, timer, now);
        }
        assert_eq!(timers(&countdowns), [0, 1, 2, 3]);
        let later = now + Duration::from_secs(1);
        press(&mut countdowns, 2, later);
        assert_eq!(timers(&countdowns), [0, 1, 2, 3]);
        countdowns.clear();
        assert!(countdowns.running().is_empty());
    }

    #[test]
    fn a_timer_that_is_over_stays_for_a_moment() {
        let mut countdowns = Countdowns::default();
        let round = press(&mut countdowns, 0, Instant::now()).unwrap();
        assert!(countdowns.end(round));
        assert!(countdowns.running()[0].over);
        countdowns.remove(round);
        assert!(countdowns.running().is_empty());
    }

    #[test]
    fn a_second_press_can_take_time_away() {
        let mut countdowns = Countdowns::default();
        let mut now = Instant::now();
        let mut press = |after| {
            now += Duration::from_secs(after);
            let seven = Some(Duration::from_secs(7));
            let started = countdowns.press(0, TIME, seven, now).unwrap();
            if started.left.is_zero() {
                countdowns.end(started.round);
            }
            started.left.as_secs()
        };
        assert_eq!([0, 10, 10, 10, 1].map(&mut press), [45, 28, 11, 0, 45]);
    }
}
