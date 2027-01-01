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
    /// What the player wants to reach, such as a record. 0 is nothing.
    pub goal: u16,
}

/// Matches since the player last started again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Score {
    pub won: u16,
    pub lost: u16,
}

/// A try to win with every killer, without losing in between.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    /// The killers that won since it started.
    pub done: BTreeSet<String>,
    /// The killers that the player can't play or leaves out.
    pub without: BTreeSet<String>,
    /// The most killers that won in one run.
    pub best: u16,
    /// The runs that ended with a lost match.
    pub lost: u16,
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
    pub run: Run,
}

impl Default for Streaks {
    fn default() -> Self {
        Self {
            playing: SURVIVOR[0].into(),
            streaks: BTreeMap::new(),
            score: Score::default(),
            run: Run::default(),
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
    Run(Run),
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
        }
        for count in [
            &mut self.score.won,
            &mut self.score.lost,
            &mut self.run.lost,
        ] {
            *count = (*count).min(MOST);
        }
        let run = &mut self.run;
        run.done.retain(|id| killers::exists(id));
        run.without
            .retain(|id| killers::exists(id) && !run.done.contains(id));
        let most = killers::killers().len() as u16;
        run.best = run.best.clamp(run.done.len() as u16, most);
        if !self.knows(&self.playing) {
            self.playing = Self::default().playing;
        }
    }

    /// Counts a match. `in_run` tells whether the player tries to win with every
    /// killer.
    fn count(&mut self, outcome: Outcome, in_run: bool) {
        let in_run = in_run && killers::exists(&self.playing);
        let streak = self.streaks.entry(self.playing.clone()).or_default();
        match outcome {
            Outcome::Won => {
                streak.now += 1;
                self.score.won += 1;
                if in_run {
                    self.run.without.remove(&self.playing);
                    self.run.done.insert(self.playing.clone());
                }
            }
            Outcome::Lost => {
                streak.now = 0;
                self.score.lost += 1;
                if in_run {
                    self.run.done.clear();
                    self.run.lost += 1;
                }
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

    fn count(&mut self, outcome: Outcome, in_run: bool) {
        self.before = Some(self.streaks.clone());
        self.streaks.count(outcome, in_run);
    }

    fn undo(&mut self) {
        if let Some(before) = self.before.take() {
            self.streaks = before;
        }
    }

    /// The key for a match that was won or lost was pressed. Returns whether
    /// that changed anything.
    pub fn press(&mut self, outcome: Outcome, in_run: bool, now: Instant) -> bool {
        if let Some((last, time)) = self.pressed {
            let passed = now.duration_since(time);
            if last == outcome && passed < TWICE {
                return false;
            }
            if last != outcome && passed < WRONG_KEY {
                self.undo();
            }
        }
        self.count(outcome, in_run);
        self.pressed = Some((outcome, now));
        true
    }

    /// The player changed something in the settings.
    pub fn change(&mut self, change: Change, in_run: bool) {
        self.pressed = None;
        let streaks = &mut self.streaks;
        match change {
            Change::Won => return self.count(Outcome::Won, in_run),
            Change::Lost => return self.count(Outcome::Lost, in_run),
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
            Change::Run(run) => streaks.run = run,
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
        tally.change(Change::Play(id.into()), false);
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
            assert!(tally.press(outcome, false, start + minutes(index as u64)));
        }
        assert_eq!(numbers(&tally), (1, 3));
        assert_eq!(tally.streaks().score, Score { won: 4, lost: 1 });
        assert_eq!(tally.streaks().run, Run::default(), "not tried");
        // Every streak has its own numbers.
        tally.change(Change::Play("solo".into()), false);
        assert_eq!(numbers(&tally), (0, 0));
        tally.change(Change::Play("huntress".into()), false);
        assert_eq!(numbers(&tally), (1, 3));
    }

    #[test]
    fn the_other_key_corrects_a_mistake() {
        let mut tally = playing("solo");
        let mut now = Instant::now();
        for _ in 0..5 {
            now += minutes(10);
            tally.press(Won, false, now);
        }
        now += minutes(10);
        assert!(tally.press(Lost, false, now));
        assert_eq!(numbers(&tally), (0, 5));
        assert!(tally.press(Won, false, now + Duration::from_secs(4)));
        assert_eq!(numbers(&tally), (6, 6));
        assert_eq!(tally.streaks().score, Score { won: 6, lost: 0 });
        // And back again.
        assert!(tally.press(Lost, false, now + Duration::from_secs(8)));
        assert_eq!(numbers(&tally), (0, 5));
        // Later it is another match.
        assert!(tally.press(Won, false, now + minutes(10)));
        assert_eq!(numbers(&tally), (1, 5));
        assert_eq!(tally.streaks().score, Score { won: 6, lost: 1 });
    }

    #[test]
    fn the_same_key_twice_counts_once() {
        let mut tally = playing("solo");
        let now = Instant::now();
        assert!(tally.press(Won, false, now));
        assert!(!tally.press(Won, false, now + TWICE / 2));
        assert_eq!(numbers(&tally), (1, 1));
        assert!(tally.press(Won, false, now + TWICE));
        assert_eq!(numbers(&tally), (2, 2));
    }

    #[test]
    fn a_run_goes_through_the_killers() {
        let mut tally = playing("trapper");
        for id in ["trapper", "nurse", "nurse", "solo"] {
            tally.change(Change::Play(id.into()), true);
            tally.change(Change::Won, true);
        }
        let run = tally.streaks().run.clone();
        assert_eq!((run.done.len(), run.best, run.lost), (2, 2, 0));
        tally.change(Change::Lost, true);
        assert_eq!(tally.streaks().run, run, "a survivor doesn't end it");
        tally.change(Change::Play("pig".into()), true);
        tally.change(Change::Lost, true);
        let after = &tally.streaks().run;
        assert_eq!((after.done.len(), after.best, after.lost), (0, 2, 1));
        tally.change(Change::Undo, true);
        assert_eq!(tally.streaks().run, run);
    }

    #[test]
    fn a_killer_that_wins_is_not_left_out() {
        let mut tally = playing("pig");
        let without = ["pig", "hag"].map(String::from).into();
        let run = Run {
            without,
            ..Run::default()
        };
        tally.change(Change::Run(run), true);
        tally.change(Change::Won, true);
        let run = &tally.streaks().run;
        assert!(run.done.contains("pig"));
        assert_eq!(run.without, ["hag".to_owned()].into());
    }

    #[test]
    fn only_the_last_match_can_be_taken_back() {
        let mut tally = playing("solo");
        assert!(!tally.can_undo());
        tally.change(Change::Won, false);
        tally.change(Change::Won, false);
        // Choosing the next killer first doesn't change that.
        tally.change(Change::Play("hag".into()), false);
        tally.change(Change::Undo, false);
        assert_eq!(tally.streaks().streaks["solo"].now, 1);
        assert_eq!(tally.streaks().playing, "hag");
        assert!(!tally.can_undo());
        tally.change(Change::Won, false);
        let score = Score { won: 7, lost: 7 };
        tally.change(Change::Score(score), false);
        assert!(!tally.can_undo(), "it would undo that as well");
        assert_eq!(tally.streaks().score, score);
    }

    #[test]
    fn players_can_have_their_own_streaks() {
        let mut tally = Tally::default();
        tally.change(Change::Add("  4K, no perks ".into()), false);
        assert_eq!(tally.streaks().playing, "own:4K, no perks");
        tally.change(Change::Won, false);
        tally.change(Change::Add("4K, no perks".into()), false);
        assert_eq!(numbers(&tally), (1, 1), "it keeps its numbers");
        for name in ["", "   "] {
            tally.change(Change::Add(name.into()), false);
        }
        assert_eq!(tally.streaks().streaks.len(), 1);
        tally.change(Change::Remove("own:4K, no perks".into()), false);
        assert_eq!(
            tally.streaks(),
            &Streaks {
                score: Score { won: 1, lost: 0 },
                ..Streaks::default()
            }
        );
        for index in 0..=MOST_OWN {
            tally.change(Change::Add(format!("{index} {}", "я".repeat(50))), false);
        }
        assert_eq!(tally.streaks().streaks.len(), MOST_OWN);
        tally.change(Change::Play("own:nope".into()), false);
        assert_ne!(tally.streaks().playing, "own:nope");
    }

    #[test]
    fn numbers_stay_in_range() {
        let mut tally = playing("solo");
        let streak = |now, best, goal| Streak { now, best, goal };
        tally.change(Change::Streak(streak(12, 5, 50)), false);
        assert_eq!(tally.streaks().streaks["solo"], streak(12, 12, 50));
        let most = u16::MAX;
        tally.change(Change::Streak(streak(most, most, most)), false);
        tally.change(
            Change::Score(Score {
                won: most,
                lost: most,
            }),
            false,
        );
        tally.change(Change::Won, false);
        tally.change(Change::Lost, false);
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
        tally.change(Change::Won, true);
        tally.change(Change::Add("Свой".into()), true);
        tally.streaks().save(&path).unwrap();
        assert_eq!(&Streaks::load(&path), tally.streaks());

        let odd = r#"{"playing": "nope", "streaks": {"nope": {}, "own:": {}, "pig": {"now": 3}},
            "run": {"done": ["pig", "nope"], "without": ["pig"], "best": 900}}"#;
        fs::write(&path, odd).unwrap();
        let streaks = Streaks::load(&path);
        assert_eq!(streaks.playing, "solo");
        assert_eq!(streaks.streaks.len(), 1);
        assert_eq!(streaks.streaks["pig"].best, 3);
        assert_eq!((streaks.run.done.len(), streaks.run.without.len()), (1, 0));
        assert_eq!(usize::from(streaks.run.best), killers::killers().len());

        fs::write(&path, "{oops").unwrap();
        assert_eq!(Streaks::load(&path), Streaks::default());
        assert!(dir.path().join("streaks.broken.json").exists());
    }
}
