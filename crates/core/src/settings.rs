use crate::{
    keys::{Chord, KeyError, Mods},
    layout::Position,
    visible::AutoOpen,
};
use serde::{Deserialize, Serialize};
use std::{fs, io, ops::RangeInclusive, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    De,
    Ru,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub map_key: Chord,
    pub settings_key: Chord,
    /// Percent.
    pub opacity: u8,
    /// Height of the map in percent of the screen height.
    pub size: u8,
    pub position: Position,
    /// Write the map's name below the map.
    pub show_name: bool,
    pub language: Language,
    /// Ignore the map key unless the game is the active window.
    pub only_in_game: bool,
    /// Look for the map name on the screen when a match starts.
    pub read_screen: bool,
    /// What happens once that name was read.
    pub auto_open: AutoOpen,
}

impl Default for Settings {
    fn default() -> Self {
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        Self {
            map_key: Chord::new("KeyM", "M", Mods::default()),
            settings_key: Chord::new("F1", "F1", shift),
            opacity: 60,
            size: 40,
            position: Position::TopRight,
            show_name: false,
            language: Language::En,
            only_in_game: true,
            read_screen: true,
            auto_open: AutoOpen::Briefly,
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
    /// Brings numbers into range and replaces key pairs that can't work.
    pub fn repaired(mut self) -> Self {
        self.opacity = self.opacity.clamp(*OPACITY.start(), *OPACITY.end());
        self.size = self.size.clamp(*SIZE.start(), *SIZE.end());
        if crate::keys::check_pair(&self.map_key, &self.settings_key).is_err() {
            let defaults = Self::default();
            self.map_key = defaults.map_key;
            self.settings_key = defaults.settings_key;
        }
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

    /// Writes to a temporary file first, so a crash can't leave half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, serde_json::to_string_pretty(self)?)?;
        fs::rename(temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
