//! The timer for a 1v1. Two players take turns at being chased, and the longer
//! chase gets the point of the round. The overlay doesn't see the chases: a
//! player starts and stops the clock with a key.

use crate::keys::DuelKey;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Letters in the name of a player. Also in ui/duel-tab.js.
pub const LONGEST_PLAYER: usize = 14;
/// The most points of a player, as far as the settings go. Also in
/// ui/duel-tab.js.
pub const MOST_POINTS: u8 = 99;
/// The clock stops there, in tenths of a second. Also in ui/duel.js.
pub const LONGEST_CHASE: u32 = 59 * 600 + 599;

/// Nobody goes down that fast, so the key was pressed twice by accident.
const TWICE: Duration = Duration::from_millis(500);
/// Presses that can be taken back.
const MOST_BACK: usize = 50;

/// What the player sets up for the timer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Players {
    /// The one who is chased first stands first. Empty ones get a name from the
    /// screens.
    pub names: [String; 2],
    /// Points that win the set. 0 means that it goes on.
    pub first_to: u8,
}

impl Players {
    pub(crate) fn repair(&mut self) {
        for name in &mut self.names {
            *name = name.trim_start().chars().take(LONGEST_PLAYER).collect();
        }
        self.first_to = self.first_to.min(MOST_POINTS);
    }
}

/// What the player corrects in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuelChange {
    Points([u8; 2]),
    NewSet,
}

/// A set at one moment. The players are 0 and 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Set {
    /// Who is chased, or will be next.
    runner: usize,
    started: Option<Instant>,
    /// The chases of this round, in tenths of a second. Only what the panel shows
    /// counts, so two that look the same are a draw.
    chases: [Option<u32>; 2],
    points: [u8; 2],
    /// Rounds before this one.
    rounds: u16,
}

impl Set {
    fn round_is_over(&self) -> bool {
        self.chases.iter().all(Option::is_some)
    }

    fn winner(&self, first_to: u8) -> Option<usize> {
        let [one, other] = self.points;
        let won = first_to > 0 && one != other && one.max(other) >= first_to;
        won.then_some(usize::from(other > one))
    }

    fn start(&mut self, first_to: u8, now: Instant) {
        if self.winner(first_to).is_some() {
            let runner = self.runner;
            *self = Self {
                runner,
                ..Self::default()
            };
        } else if self.round_is_over() {
            self.chases = [None; 2];
            self.rounds = self.rounds.saturating_add(1);
        }
        self.started = Some(now);
    }

    fn stop(&mut self, started: Instant, now: Instant) {
        let tenths = now.duration_since(started).as_millis() / 100;
        let chase = u32::try_from(tenths).unwrap_or(LONGEST_CHASE);
        self.started = None;
        self.chases[self.runner] = Some(chase.min(LONGEST_CHASE));
        self.runner = 1 - self.runner;
        if let [Some(one), Some(other)] = self.chases {
            if one != other {
                let points = &mut self.points[usize::from(other > one)];
                *points = points.saturating_add(1).min(MOST_POINTS);
            }
        }
    }

    /// Corrects which of the players is chased. Once a round is over, that is
    /// about the next one.
    fn swap(&mut self) {
        self.runner = 1 - self.runner;
        if !self.round_is_over() {
            self.chases.swap(0, 1);
        }
    }
}

/// The running clock on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ShownClock {
    /// Another number means that the clock starts again at `millis`.
    pub run: u32,
    pub millis: u64,
}

/// What the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ShownDuel {
    pub runner: usize,
    pub clock: Option<ShownClock>,
    pub chases: [Option<u32>; 2],
    pub points: [u8; 2],
    pub round: u16,
    /// Who won the set.
    pub winner: Option<usize>,
    pub can_go_back: bool,
}

/// The set that is played. It isn't saved.
#[derive(Default)]
pub struct Duel {
    set: Set,
    /// The set before each change, the last one at the end.
    before: Vec<Set>,
    /// When the clock was started or stopped last, unless that was taken back.
    pressed: Option<Instant>,
    /// See `ShownClock`.
    clock: Option<ShownClock>,
    /// Counts them since the start of the overlay.
    runs: u32,
}

impl Duel {
    /// Returns whether the key changed anything.
    pub fn press(&mut self, key: DuelKey, first_to: u8, now: Instant) -> bool {
        match key {
            DuelKey::Clock => {
                let twice = |last| now.duration_since(last) < TWICE;
                if self.pressed.is_some_and(twice) {
                    return false;
                }
                self.pressed = Some(now);
                self.alter(now, |set| match set.started {
                    Some(started) => set.stop(started, now),
                    None => set.start(first_to, now),
                });
            }
            DuelKey::Back => {
                let Some(before) = self.before.pop() else {
                    return false;
                };
                self.pressed = None;
                self.show(before, now);
            }
            DuelKey::Swap => self.alter(now, Set::swap),
        }
        true
    }

    pub fn change(&mut self, change: DuelChange, now: Instant) {
        self.alter(now, |set| match change {
            DuelChange::Points(points) => set.points = points.map(|n| n.min(MOST_POINTS)),
            DuelChange::NewSet => *set = Set::default(),
        });
    }

    fn alter(&mut self, now: Instant, change: impl FnOnce(&mut Set)) {
        let mut set = self.set;
        change(&mut set);
        if self.before.len() == MOST_BACK {
            self.before.remove(0);
        }
        self.before.push(self.set);
        self.show(set, now);
    }

    /// Goes on with this set. A clock that was stopped by mistake goes on as if it
    /// had never stopped.
    fn show(&mut self, set: Set, now: Instant) {
        if set.started != self.set.started {
            self.clock = set.started.map(|started| {
                self.runs += 1;
                ShownClock {
                    run: self.runs,
                    millis: now.duration_since(started).as_millis() as u64,
                }
            });
        }
        self.set = set;
    }

    pub fn shown(&self, first_to: u8) -> ShownDuel {
        ShownDuel {
            runner: self.set.runner,
            clock: self.clock,
            chases: self.set.chases,
            points: self.set.points,
            round: self.set.rounds + 1,
            winner: self.set.winner(first_to),
            can_go_back: !self.before.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DuelKey::{Back, Clock, Swap};

    /// A 1v1 whose time passes when `wait` is called.
    struct Game {
        duel: Duel,
        now: Instant,
        first_to: u8,
    }

    impl Game {
        fn new(first_to: u8) -> Self {
            Self {
                duel: Duel::default(),
                now: Instant::now(),
                first_to,
            }
        }

        fn wait(&mut self, millis: u64) -> &mut Self {
            self.now += Duration::from_millis(millis);
            self
        }

        fn press(&mut self, key: DuelKey) -> ShownDuel {
            assert!(self.duel.press(key, self.first_to, self.now), "{key:?}");
            self.shown()
        }

        fn shown(&self) -> ShownDuel {
            self.duel.shown(self.first_to)
        }

        /// A chase, and the break after it.
        fn chase(&mut self, millis: u64) -> ShownDuel {
            self.press(Clock);
            let shown = self.wait(millis).press(Clock);
            self.wait(30_000);
            shown
        }
    }

    #[test]
    fn the_longer_chase_gets_the_point() {
        let mut game = Game::new(0);
        let first = game.chase(62_480);
        assert_eq!(first.chases, [Some(624), None]);
        assert_eq!((first.runner, first.points), (1, [0, 0]));
        let second = game.chase(70_000);
        assert_eq!(second.chases, [Some(624), Some(700)]);
        assert_eq!((second.points, second.round), ([0, 1], 1));
        // The chases stay on the screen until the next round starts.
        let next = game.press(Clock);
        assert_eq!((next.chases, next.round, next.runner), ([None; 2], 2, 0));
        assert_eq!(next.points, [0, 1]);
    }

    #[test]
    fn chases_that_look_the_same_are_a_draw() {
        let mut game = Game::new(3);
        game.chase(20_010);
        assert_eq!(game.chase(20_090).points, [0, 0]);
        game.chase(20_000);
        assert_eq!(game.chase(20_100).points, [0, 1]);
    }

    #[test]
    fn the_same_key_twice_counts_once() {
        let mut game = Game::new(0);
        game.press(Clock);
        game.wait(300);
        assert!(!game.duel.press(Clock, 0, game.now));
        assert!(game.shown().clock.is_some());
        game.wait(200).press(Clock);
        game.wait(300);
        assert!(!game.duel.press(Clock, 0, game.now));
        assert_eq!(game.shown().clock, None);
    }

    #[test]
    fn a_wrong_start_can_be_taken_back() {
        let mut game = Game::new(0);
        assert!(!game.duel.press(Back, 0, game.now), "nothing happened yet");
        let before = game.shown();
        game.press(Clock);
        assert_eq!(game.wait(100).press(Back), before);
        // The real one can follow at once.
        assert!(game.wait(100).press(Clock).clock.is_some());
    }

    #[test]
    fn a_clock_that_was_stopped_too_early_runs_on() {
        let mut game = Game::new(0);
        game.chase(10_000);
        game.press(Clock);
        let stopped = game.wait(12_000).press(Clock);
        assert_eq!(stopped.points, [0, 1]);
        let runs = game.wait(3_000).press(Back);
        assert_eq!((runs.points, runs.runner), ([0, 0], 1));
        assert_eq!(runs.clock.unwrap().millis, 15_000);
        assert_eq!(game.wait(1_000).press(Clock).chases[1], Some(160));
        // Twice takes the whole chase back.
        game.press(Back);
        let again = game.press(Back);
        assert_eq!((again.clock, again.runner), (None, 1));
        assert_eq!(again.chases, [Some(100), None]);
    }

    #[test]
    fn the_other_player_can_be_the_runner() {
        let mut game = Game::new(0);
        assert_eq!(game.press(Swap).runner, 1);
        let clock = game.press(Clock).clock;
        // The clock doesn't start again.
        let swapped = game.wait(5_000).press(Swap);
        assert_eq!((swapped.runner, swapped.clock), (0, clock));
        game.wait(5_000).press(Clock);
        game.wait(5_000);
        // The first chase was the other player's.
        let swapped = game.press(Swap);
        assert_eq!(swapped.chases, [None, Some(100)]);
        assert_eq!(swapped.runner, 0);
        let over = game.chase(8_000);
        assert_eq!((over.chases, over.points), ([Some(80), Some(100)], [0, 1]));
        // That round stays as it was, and the next one starts the other way.
        let next = game.press(Swap);
        assert_eq!((next.chases, next.points), (over.chases, over.points));
        assert_eq!(next.runner, 1 - over.runner);
        assert_eq!(game.press(Back), over);
    }

    #[test]
    fn a_set_ends_and_the_next_one_starts_by_itself() {
        let mut game = Game::new(2);
        for _ in 0..2 {
            assert_eq!(game.shown().winner, None);
            game.chase(30_000);
            game.chase(20_000);
        }
        let won = game.shown();
        assert_eq!((won.winner, won.points), (Some(0), [2, 0]));
        let next = game.press(Clock);
        assert_eq!((next.winner, next.points, next.round), (None, [0, 0], 1));
        let back = game.press(Back);
        assert_eq!((back.winner, back.points), (Some(0), [2, 0]));
    }

    #[test]
    fn points_can_be_corrected() {
        let mut game = Game::new(5);
        game.chase(9_000);
        let clock = game.press(Clock).clock;
        game.duel.change(DuelChange::Points([4, 255]), game.now);
        let shown = game.shown();
        assert_eq!((shown.points, shown.clock), ([4, MOST_POINTS], clock));
        assert_eq!(shown.winner, Some(1));
        game.duel.change(DuelChange::NewSet, game.now);
        let new = ShownDuel {
            can_go_back: true,
            ..Duel::default().shown(5)
        };
        assert_eq!(game.shown(), new);
        // Also a set that was ended by mistake comes back.
        assert_eq!(game.press(Back).points, [4, MOST_POINTS]);
    }

    #[test]
    fn a_forgotten_clock_does_not_break_the_panel() {
        let mut game = Game::new(0);
        let shown = game.chase(5 * 3_600_000);
        assert_eq!(shown.chases[0], Some(LONGEST_CHASE));
        for _ in 0..=MOST_BACK {
            game.press(Swap);
        }
        assert_eq!(game.duel.before.len(), MOST_BACK);
    }

    #[test]
    fn names_and_points_are_brought_into_range() {
        let mut players = Players {
            names: [format!(" {}", "я".repeat(30)), String::new()],
            first_to: 255,
        };
        players.repair();
        assert_eq!(players.names[0], "я".repeat(LONGEST_PLAYER));
        assert_eq!(players.first_to, MOST_POINTS);
    }
}
