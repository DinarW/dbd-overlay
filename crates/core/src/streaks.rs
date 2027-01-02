//! The matches that the player has won and lost. The overlay doesn't notice how
//! a match went: the player tells it with a key or in the settings.

use crate::{files, killers};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

/// The streaks of a survivor. The names are translated in ui/i18n.js.
pub const SURVIVOR: [&str; 3] = ["solo", "three_out", "four_out"];
/// What the ids of the player's own streaks start with. The rest is the name.
/// Also in ui/streak-names.js.
pub const OWN: &str = "own:";
/// Letters in the name of an own streak. Also in ui/settings.html.
pub const LONGEST_STREAK_NAME: usize = 24;
pub const MOST_OWN: usize = 20;
/// The largest number that fits a widget. Also in ui/widget-cards.js.
pub const MOST: u16 = 9999;

/// A match takes minutes, so the same key again within this time was pressed by
/// accident.
const TWICE: Duration = Duration::from_secs(2);
/// The other key within this time corrects the first one. The number is also in
/// ui/i18n.js.
pub const WRONG_KEY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Streak {
    pub now: u16,
    pub best: u16,
    /// What the player wants to reach. 0 is nothing.
    pub goal: u16,
    /// The world record, if the player typed it. 0 is nothing.
    pub record: u16,
}

/// Matches since the player last started again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Score {
    pub won: u16,
    pub lost: u16,
}

/// What 0.0.3 saved for a panel that is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OldRun {
    without: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Streaks {
    /// The streak that the next match counts for. That is the id of a killer,
    /// one of `SURVIVOR`, or an own one.
    pub playing: String,
    /// Has an entry for each own streak. The others can be missing.
    pub streaks: BTreeMap<String, Streak>,
    pub score: Score,
    /// The killers that are never chosen at random, because the player doesn't
    /// have them or leaves them out.
    pub without: BTreeSet<String>,
    #[serde(skip_serializing)]
    pub run: OldRun,
}

impl Default for Streaks {
    fn default() -> Self {
        Self {
            playing: SURVIVOR[0].into(),
            streaks: BTreeMap::new(),
            score: Score::default(),
            without: BTreeSet::new(),
            run: OldRun::default(),
        }
    }
}

/// What the player does in the settings.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Won,
    Lost,
    /// Takes the last match back.
    Undo,
    Play(String),
    /// Has the name of a new own streak, which is played from now on.
    Add(String),
    /// Has the id of an own streak.
    Remove(String),
    /// New numbers for the streak that is played.
    Streak(Streak),
    Score(Score),
    Without(BTreeSet<String>),
}

impl Streaks {
    fn knows(&self, id: &str) -> bool {
        SURVIVOR.contains(&id)
            || killers::exists(id)
            || (id.starts_with(OWN) && self.streaks.contains_key(id))
    }

    /// Brings numbers into range and forgets what doesn't exist.
    fn repair(&mut self) {
        let is_own = |id: &str| {
            let name = id.strip_prefix(OWN);
            name.is_some_and(|name| (1..=LONGEST_STREAK_NAME).contains(&name.chars().count()))
        };
        let exists = |id: &str| SURVIVOR.contains(&id) || killers::exists(id) || is_own(id);
        self.streaks.retain(|id, _| exists(id));
        for streak in self.streaks.values_mut() {
            streak.now = streak.now.min(MOST);
            streak.best = streak.best.clamp(streak.now, MOST);
            streak.goal = streak.goal.min(MOST);
            streak.record = streak.record.min(MOST);
        }
        for count in [&mut self.score.won, &mut self.score.lost] {
            *count = (*count).min(MOST);
        }
        self.without.append(&mut self.run.without);
        self.without.retain(|id| killers::exists(id));
        if !self.knows(&self.playing) {
            self.playing = Self::default().playing;
        }
    }

    fn count(&mut self, outcome: Outcome) {
        let streak = self.streaks.entry(self.playing.clone()).or_default();
        match outcome {
            Outcome::Won => {
                streak.now += 1;
                self.score.won += 1;
            }
            Outcome::Lost => {
                streak.now = 0;
                self.score.lost += 1;
            }
        }
        self.repair();
    }

    /// Reads the file. An unreadable one is kept as `streaks.broken.json`.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(mut streaks) => {
                streaks.repair();
                streaks
            }
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("broken.json"));
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        files::write(path, serde_json::to_string_pretty(self)?.as_bytes())
    }
}

/// The streaks, and what is needed to correct a mistake.
#[derive(Default)]
pub struct Tally {
    streaks: Streaks,
    /// The streaks before the last match that was counted.
    before: Option<Streaks>,
    /// The last key press that counted.
    pressed: Option<(Outcome, Instant)>,
}

impl Tally {
    pub fn new(streaks: Streaks) -> Self {
        Self {
            streaks,
            ..Self::default()
        }
    }

    pub fn streaks(&self) -> &Streaks {
        &self.streaks
    }

    pub fn can_undo(&self) -> bool {
        self.before.is_some()
    }

    fn count(&mut self, outcome: Outcome) {
        self.before = Some(self.streaks.clone());
        self.streaks.count(outcome);
    }

    fn undo(&mut self) {
        if let Some(before) = self.before.take() {
            self.streaks = before;
        }
    }

    /// The key for a match that was won or lost was pressed. Returns whether
    /// that changed anything.
    pub fn press(&mut self, outcome: Outcome, now: Instant) -> bool {
        if let Some((last, time)) = self.pressed {
            let passed = now.duration_since(time);
            if last == outcome && passed < TWICE {
                return false;
            }
            if last != outcome && passed < WRONG_KEY {
                self.undo();
            }
        }
        self.count(outcome);
        self.pressed = Some((outcome, now));
        true
    }

    /// The player changed something in the settings.
    pub fn change(&mut self, change: Change) {
        self.pressed = None;
        let streaks = &mut self.streaks;
        match change {
            Change::Won => return self.count(Outcome::Won),
            Change::Lost => return self.count(Outcome::Lost),
            Change::Undo => return self.undo(),
            Change::Play(id) => {
                if streaks.knows(&id) {
                    streaks.playing = id;
                }
                // The last match can still be taken back.
                if let Some(before) = &mut self.before {
                    before.playing.clone_from(&self.streaks.playing);
                }
                return;
            }
            Change::Add(name) => {
                let own = streaks.streaks.keys().filter(|id| id.starts_with(OWN));
                let name: String = name.trim().chars().take(LONGEST_STREAK_NAME).collect();
                let name = name.trim_end();
                if name.is_empty() || own.count() >= MOST_OWN {
                    return;
                }
                let id = format!("{OWN}{name}");
                streaks.streaks.entry(id.clone()).or_default();
                streaks.playing = id;
            }
            Change::Remove(id) => {
                if id.starts_with(OWN) {
                    streaks.streaks.remove(&id);
                }
            }
            Change::Streak(streak) => {
                streaks.streaks.insert(streaks.playing.clone(), streak);
            }
            Change::Score(score) => streaks.score = score,
            Change::Without(killers) => streaks.without = killers,
        }
        self.streaks.repair();
        // Taking a match back would undo this too.
        self.before = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Outcome::{Lost, Won};

    fn playing(id: &str) -> Tally {
        let mut tally = Tally::default();
        tally.change(Change::Play(id.into()));
        assert_eq!(tally.streaks.playing, id);
        tally
    }

    /// The streak that is played and its best.
    fn numbers(tally: &Tally) -> (u16, u16) {
        let streaks = tally.streaks();
        let streak = streaks.streaks.get(&streaks.playing);
        streak.map_or((0, 0), |streak| (streak.now, streak.best))
    }

    fn minutes(count: u64) -> Duration {
        Duration::from_secs(60 * count)
    }

    #[test]
    fn a_lost_match_ends_the_streak_and_the_best_stays() {
        let mut tally = playing("huntress");
        let start = Instant::now();
        for (index, outcome) in [Won, Won, Won, Lost, Won].into_iter().enumerate() {
            assert!(tally.press(outcome, start + minutes(index as u64)));
        }
        assert_eq!(numbers(&tally), (1, 3));
        assert_eq!(tally.streaks().score, Score { won: 4, lost: 1 });
        // Every streak has its own numbers.
        tally.change(Change::Play("solo".into()));
        assert_eq!(numbers(&tally), (0, 0));
        tally.change(Change::Play("huntress".into()));
        assert_eq!(numbers(&tally), (1, 3));
    }

    #[test]
    fn the_other_key_corrects_a_mistake() {
        let mut tally = playing("solo");
        let mut now = Instant::now();
        for _ in 0..5 {
            now += minutes(10);
            tally.press(Won, now);
        }
        now += minutes(10);
        assert!(tally.press(Lost, now));
        assert_eq!(numbers(&tally), (0, 5));
        assert!(tally.press(Won, now + Duration::from_secs(4)));
        assert_eq!(numbers(&tally), (6, 6));
        assert_eq!(tally.streaks().score, Score { won: 6, lost: 0 });
        // And back again.
        assert!(tally.press(Lost, now + Duration::from_secs(8)));
        assert_eq!(numbers(&tally), (0, 5));
        // Later it is another match.
        assert!(tally.press(Won, now + minutes(10)));
        assert_eq!(numbers(&tally), (1, 5));
        assert_eq!(tally.streaks().score, Score { won: 6, lost: 1 });
    }

    #[test]
    fn the_same_key_twice_counts_once() {
        let mut tally = playing("solo");
        let now = Instant::now();
        assert!(tally.press(Won, now));
        assert!(!tally.press(Won, now + TWICE / 2));
        assert_eq!(numbers(&tally), (1, 1));
        assert!(tally.press(Won, now + TWICE));
        assert_eq!(numbers(&tally), (2, 2));
    }

    #[test]
    fn only_the_last_match_can_be_taken_back() {
        let mut tally = playing("solo");
        assert!(!tally.can_undo());
        tally.change(Change::Won);
        tally.change(Change::Won);
        // Choosing the next killer first doesn't change that.
        tally.change(Change::Play("hag".into()));
        tally.change(Change::Undo);
        assert_eq!(tally.streaks().streaks["solo"].now, 1);
        assert_eq!(tally.streaks().playing, "hag");
        assert!(!tally.can_undo());
        tally.change(Change::Won);
        let score = Score { won: 7, lost: 7 };
        tally.change(Change::Score(score));
        assert!(!tally.can_undo(), "it would undo that as well");
        assert_eq!(tally.streaks().score, score);
    }

    #[test]
    fn players_can_have_their_own_streaks() {
        let mut tally = Tally::default();
        tally.change(Change::Add("  4K, no perks ".into()));
        assert_eq!(tally.streaks().playing, "own:4K, no perks");
        tally.change(Change::Won);
        tally.change(Change::Add("4K, no perks".into()));
        assert_eq!(numbers(&tally), (1, 1), "it keeps its numbers");
        for name in ["", "   "] {
            tally.change(Change::Add(name.into()));
        }
        assert_eq!(tally.streaks().streaks.len(), 1);
        tally.change(Change::Remove("own:4K, no perks".into()));
        assert_eq!(
            tally.streaks(),
            &Streaks {
                score: Score { won: 1, lost: 0 },
                ..Streaks::default()
            }
        );
        for index in 0..=MOST_OWN {
            tally.change(Change::Add(format!("{index} {}", "я".repeat(50))));
        }
        assert_eq!(tally.streaks().streaks.len(), MOST_OWN);
        tally.change(Change::Play("own:nope".into()));
        assert_ne!(tally.streaks().playing, "own:nope");
    }

    #[test]
    fn numbers_stay_in_range() {
        let mut tally = playing("solo");
        let streak = |now, best, goal| Streak {
            now,
            best,
            goal,
            record: 0,
        };
        tally.change(Change::Streak(streak(12, 5, 50)));
        assert_eq!(tally.streaks().streaks["solo"], streak(12, 12, 50));
        let most = u16::MAX;
        tally.change(Change::Streak(streak(most, most, most)));
        tally.change(Change::Score(Score {
            won: most,
            lost: most,
        }));
        tally.change(Change::Won);
        tally.change(Change::Lost);
        let score = Score {
            won: MOST,
            lost: MOST,
        };
        assert_eq!(tally.streaks().streaks["solo"], streak(0, MOST, MOST));
        assert_eq!(tally.streaks().score, score);
    }

    #[test]
    fn the_streaks_are_there_again_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("streaks.json");
        assert_eq!(Streaks::load(&path), Streaks::default());
        let mut tally = playing("skull-merchant");
        tally.change(Change::Won);
        tally.change(Change::Add("Свой".into()));
        tally.streaks().save(&path).unwrap();
        assert_eq!(&Streaks::load(&path), tally.streaks());

        let odd = r#"{"playing": "nope", "streaks": {"nope": {}, "own:": {}, "pig": {"now": 3}},
            "run": {"done": ["hag"], "without": ["pig", "nope"], "best": 9}}"#;
        fs::write(&path, odd).unwrap();
        let streaks = Streaks::load(&path);
        assert_eq!(streaks.playing, "solo");
        assert_eq!(streaks.streaks.len(), 1);
        assert_eq!(streaks.streaks["pig"].best, 3);
        // From the panel of 0.0.3 that is gone, only this is still needed.
        assert_eq!(streaks.without, ["pig".to_owned()].into());
        streaks.save(&path).unwrap();
        assert!(!fs::read_to_string(&path).unwrap().contains("run"));
        assert_eq!(Streaks::load(&path), streaks);

        fs::write(&path, "{oops").unwrap();
        assert_eq!(Streaks::load(&path), Streaks::default());
        assert!(dir.path().join("streaks.broken.json").exists());
    }
}
