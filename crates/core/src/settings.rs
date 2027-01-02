use crate::{
    crosshair::{Crosshair, Crosshairs, Killer},
    duel::Players,
    files,
    keys::{check_other, check_pair, Bindings, Chord, KeyError, Mods},
    layout::Position,
    pages::{self, Page},
    presets::Presets,
    timers::{Effect, PerkTimer, MOST_TIMERS},
    visible::AutoOpen,
    widgets::Widgets,
};
use serde::{Deserialize, Deserializer, Serialize};
use std::{fs, io, ops::RangeInclusive, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    De,
    Ru,
    Pt,
    Es,
    Pl,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub map_key: Chord,
    pub settings_key: Chord,
    pub crosshair_key: Option<Chord>,
    /// Counts a match that was won.
    pub won_key: Option<Chord>,
    pub lost_key: Option<Chord>,
    /// Show these two keys for a moment after a match.
    pub match_reminder: bool,
    /// List the streaks of the other killers between matches.
    pub other_killers: bool,
    /// The keys of the 1v1 timer, as in `DuelKey`.
    pub duel_clock_key: Option<Chord>,
    pub duel_back_key: Option<Chord>,
    pub duel_swap_key: Option<Chord>,
    /// Percent.
    pub opacity: u8,
    /// Height of the map in percent of the screen height.
    pub size: u8,
    pub position: Position,
    /// Write the map's name below the map.
    pub show_name: bool,
    pub language: Language,
    /// Ignore all keys except the one for the settings unless the game is the
    /// active window.
    pub only_in_game: bool,
    /// Look for the map name on the screen when a match starts.
    pub read_screen: bool,
    /// What happens once that name was read.
    pub auto_open: AutoOpen,
    #[serde(deserialize_with = "known_timers")]
    pub timers: Vec<PerkTimer>,
    /// Write the seconds that are left below the timers.
    pub timer_seconds: bool,
    /// Whose crosshair is shown, if the player wants one.
    pub killer: Option<Killer>,
    pub crosshairs: Crosshairs,
    /// Change the crosshair to that of the killer whose name is in the lobby.
    pub crosshair_by_killer: bool,
    /// The same for the streak that the next match counts for.
    pub streak_by_killer: bool,
    pub widgets: Widgets,
    /// Web pages over the game.
    pub pages: Vec<Page>,
    /// The player opened the sign-in of a website, and hasn't signed out since.
    pub signed_in: bool,
    /// Who plays the 1v1.
    pub duel: Players,
    /// Change ReShade's preset with the map.
    pub reshade: Presets,
    /// Give the overlay to programs for streams, as `stream` describes.
    pub stream: bool,
}

/// Leaves out timers that this version of the overlay doesn't have, so the other
/// settings in the file stay.
fn known_timers<'de, D: Deserializer<'de>>(file: D) -> Result<Vec<PerkTimer>, D::Error> {
    let timers = Vec::<serde_json::Value>::deserialize(file)?.into_iter();
    Ok(timers
        .filter_map(|timer| serde_json::from_value(timer).ok())
        .collect())
}

impl Default for Settings {
    fn default() -> Self {
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        // Both start when a survivor is unhooked.
        let unhooked = Chord::new("F2", "F2", Mods::default());
        Self {
            map_key: Chord::new("KeyM", "M", Mods::default()),
            settings_key: Chord::new("F1", "F1", shift),
            crosshair_key: Some(Chord::new("F3", "F3", Mods::default())),
            won_key: Some(Chord::new("F6", "F6", Mods::default())),
            lost_key: Some(Chord::new("F7", "F7", Mods::default())),
            match_reminder: true,
            other_killers: true,
            duel_clock_key: Some(Chord::new("F4", "F4", Mods::default())),
            duel_back_key: Some(Chord::new("F5", "F5", Mods::default())),
            duel_swap_key: Some(Chord::new("F8", "F8", Mods::default())),
            opacity: 60,
            size: 30,
            position: Position::TopRight,
            show_name: false,
            language: Language::En,
            only_in_game: true,
            read_screen: true,
            auto_open: AutoOpen::Briefly,
            timers: [Effect::OffTheRecord, Effect::DecisiveStrike]
                .map(|effect| PerkTimer::new(effect, Some(unhooked.clone())))
                .into(),
            timer_seconds: false,
            killer: None,
            crosshairs: Crosshairs::new(),
            crosshair_by_killer: true,
            streak_by_killer: true,
            widgets: Widgets::default(),
            pages: vec![],
            signed_in: false,
            duel: Players::default(),
            reshade: Presets::default(),
            stream: false,
        }
    }
}

/// Why new settings weren't taken over completely. The names are translated in
/// ui/i18n.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveError {
    CouldNotSave,
    #[serde(untagged)]
    Key(KeyError),
}

/// The ends of the sliders in ui/settings.html.
pub const OPACITY: RangeInclusive<u8> = 10..=100;
pub const SIZE: RangeInclusive<u8> = 15..=95;

impl Settings {
    pub fn bindings(&self) -> Bindings {
        // Few players need the 1v1 timer, so its keys are free while it is off.
        let duel = [
            &self.duel_clock_key,
            &self.duel_back_key,
            &self.duel_swap_key,
        ]
        .map(|key| key.clone().filter(|_| self.widgets.duel.shown));
        Bindings {
            map: self.map_key.clone(),
            settings: self.settings_key.clone(),
            crosshair: self.crosshair_key.clone(),
            won: self.won_key.clone(),
            lost: self.lost_key.clone(),
            duel,
            timers: self.timers.iter().map(|timer| timer.key.clone()).collect(),
        }
    }

    /// The crosshair to show, if the player wants one.
    pub fn crosshair(&self) -> Option<Crosshair> {
        let killer = self.killer?;
        let changed = self.crosshairs.get(&killer).copied();
        Some(changed.unwrap_or_else(|| Crosshair::of(killer)))
    }

    /// Brings numbers into range and replaces keys that can't work.
    pub fn repaired(mut self) -> Self {
        self.opacity = self.opacity.clamp(*OPACITY.start(), *OPACITY.end());
        self.size = self.size.clamp(*SIZE.start(), *SIZE.end());
        if check_pair(&self.map_key, &self.settings_key).is_err() {
            let defaults = Self::default();
            self.map_key = defaults.map_key;
            self.settings_key = defaults.settings_key;
        }
        self.timers.truncate(MOST_TIMERS);
        let mut taken = vec![self.map_key.clone(), self.settings_key.clone()];
        for timer in &mut self.timers {
            timer.repair(&taken);
        }
        for (killer, crosshair) in &mut self.crosshairs {
            crosshair.repair(*killer);
        }
        // Can also happen when an older version of the overlay had no
        // crosshairs, streaks or 1v1 timer and the player already uses their keys.
        taken.extend(self.timers.iter().filter_map(|timer| timer.key.clone()));
        let others = [
            &mut self.crosshair_key,
            &mut self.won_key,
            &mut self.lost_key,
            &mut self.duel_clock_key,
            &mut self.duel_back_key,
            &mut self.duel_swap_key,
        ];
        for key in others {
            *key = (key.take()).filter(|key| check_other(key, &taken).is_ok());
            taken.extend(key.clone());
        }
        self.widgets.repair();
        self.duel.repair();
        pages::repair(&mut self.pages);
        self
    }

    /// Reads the settings file. An unreadable file is kept as
    /// `settings.broken.json` and the defaults are used.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(settings) => settings.repaired(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timers::{FreePlace, LONGEST_NAME};

    #[test]
    fn survives_a_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new-folder/settings.json");
        let settings = Settings {
            opacity: 35,
            language: Language::Ru,
            position: Position::BottomLeft,
            auto_open: AutoOpen::Stay,
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
    }

    #[test]
    fn missing_file_or_fields_use_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        fs::write(&path, r#"{"opacity": 80}"#).unwrap();
        assert_eq!(
            Settings::load(&path),
            Settings {
                opacity: 80,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{oops").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert_eq!(
            fs::read_to_string(dir.path().join("settings.broken.json")).unwrap(),
            "{oops"
        );
    }

    #[test]
    fn repairs_values_edited_by_hand() {
        let mut bad = Settings {
            opacity: 0,
            size: 255,
            ..Settings::default()
        };
        bad.settings_key = bad.map_key.clone();
        let fixed = bad.repaired();
        assert_eq!((fixed.opacity, fixed.size), (10, 95));
        assert_eq!(fixed.settings_key, Settings::default().settings_key);
    }

    #[test]
    fn repairs_timers_edited_by_hand() {
        let timer = |seconds, name: &str| PerkTimer {
            seconds,
            name: name.into(),
            size: 0,
            opacity: 0,
            place: Some(FreePlace { x: 7, y: 9999 }),
            ..PerkTimer::new(Effect::Own, None)
        };
        let bad = Settings {
            timers: vec![timer(0, &"\u{44f}".repeat(99)); MOST_TIMERS + 1],
            ..Settings::default()
        };
        let good = PerkTimer {
            size: 50,
            opacity: 20,
            place: Some(FreePlace { x: 7, y: 1000 }),
            ..timer(1, &"\u{44f}".repeat(LONGEST_NAME))
        };
        assert_eq!(bad.repaired().timers, vec![good; MOST_TIMERS]);
    }

    #[test]
    fn a_timer_that_is_gone_leaves_the_other_settings_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let old = Settings {
            size: 77,
            ..Settings::default()
        };
        let mut file = serde_json::to_value(&old).unwrap();
        let mut gone = file["timers"][0].clone();
        gone["effect"] = "hook_stage".into();
        file["timers"].as_array_mut().unwrap().insert(1, gone);
        fs::write(&path, file.to_string()).unwrap();
        assert_eq!(Settings::load(&path), old);
    }

    #[test]
    fn timers_that_are_new_leave_the_players_keys_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut old = serde_json::to_value(Settings {
            map_key: Chord::new("F2", "F2", Mods::default()),
            ..Settings::default()
        })
        .unwrap();
        old.as_object_mut().unwrap().remove("timers");
        fs::write(&path, old.to_string()).unwrap();
        let settings = Settings::load(&path);
        assert_eq!(settings.map_key.code, "F2");
        assert!(settings.timers.iter().all(|timer| timer.key.is_none()));
        assert_eq!(settings.bindings().check(), Ok(()));
    }

    #[test]
    fn a_crosshair_leaves_the_players_keys_alone() {
        let f3 = Settings::default().crosshair_key;
        let old = Settings {
            timers: vec![PerkTimer::new(Effect::Own, f3.clone())],
            ..Settings::default()
        };
        let settings = old.repaired();
        assert_eq!(settings.timers[0].key, f3);
        assert_eq!(settings.crosshair_key, None);
        assert_eq!(settings.bindings().check(), Ok(()));
    }

    #[test]
    fn the_keys_of_the_1v1_timer_are_free_while_it_is_off() {
        let f4 = Settings::default().duel_clock_key;
        let mut settings = Settings {
            timers: vec![PerkTimer::new(Effect::Own, f4.clone())],
            ..Settings::default()
        };
        assert_eq!(settings.bindings().check(), Ok(()));
        settings.widgets.duel.shown = true;
        assert_eq!(settings.bindings().check(), Err(KeyError::SameKey));
        let settings = settings.repaired();
        assert_eq!(settings.timers[0].key, f4);
        assert_eq!(settings.duel_clock_key, None);
        assert_eq!(settings.bindings().check(), Ok(()));
        assert!(settings.bindings().duel[1].is_some());
    }

    #[test]
    fn every_killer_keeps_an_own_crosshair() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let changed = Crosshair {
            size: 0,
            x: -999,
            y: 30,
            ..Crosshair::of(Killer::PyramidHead)
        };
        let mut settings = Settings {
            killer: Some(Killer::PyramidHead),
            crosshairs: [(Killer::PyramidHead, changed)].into(),
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        settings = Settings::load(&path);
        let repaired = Crosshair {
            size: 50,
            x: -200,
            ..changed
        };
        assert_eq!(settings.crosshair(), Some(repaired));
        settings.killer = Some(Killer::Huntress);
        assert_eq!(settings.crosshair(), Some(Crosshair::of(Killer::Huntress)));
        settings.killer = None;
        assert_eq!(settings.crosshair(), None);
    }

    #[test]
    fn the_defaults_need_no_repair() {
        let defaults = Settings::default();
        assert_eq!(defaults.clone().repaired(), defaults);
        assert_eq!(defaults.bindings().check(), Ok(()));
    }
}
