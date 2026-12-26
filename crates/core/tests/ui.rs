//! Checks that the screens in `ui` agree with the core on what both need to know.

use overlay_core::{
    keys::KeyError,
    layout::{Position, DRAWER_CLOSING, MAP_CLOSING},
    maps,
    overlay::Overlay,
    settings::{Language, SaveError, Settings, OPACITY, SIZE},
    visible::{AutoOpen, BRIEFLY},
};
use serde::Serialize;
use std::{ops::RangeInclusive, time::Duration};

const TEXTS: &str = include_str!("../../../ui/i18n.js");
const SETTINGS: &str = include_str!("../../../ui/settings.html");
const MAP_CODE: &str = include_str!("../../../ui/map.js");
const SETTINGS_CODE: &str = include_str!("../../../ui/settings.js");
const MAP_STYLE: &str = include_str!("../../../ui/map.css");
const SETTINGS_STYLE: &str = include_str!("../../../ui/settings.css");
const LANGUAGES: [Language; 3] = [Language::En, Language::De, Language::Ru];

/// The name a value has in the messages between the app and the screens.
fn name(value: impl Serialize) -> String {
    let name = serde_json::to_value(value).unwrap();
    name.as_str().unwrap().to_owned()
}

/// Whether each language has a text with this name.
fn is_translated(name: &str) -> bool {
    let named = |line: &&str| {
        let line = line.trim_start().replace('"', "");
        line.starts_with(&format!("{name}:"))
    };
    TEXTS.lines().filter(named).count() == LANGUAGES.len()
}

#[test]
fn every_error_is_translated() {
    let errors = [
        SaveError::CouldNotSave,
        SaveError::Key(KeyError::UnsupportedKey),
        SaveError::Key(KeyError::SettingsKeyTooPlain),
        SaveError::Key(KeyError::SameKey),
        SaveError::Key(KeyError::KeyTaken),
    ];
    for error in errors {
        // Doesn't compile with a new error until it is added here and above.
        match error {
            SaveError::CouldNotSave
            | SaveError::Key(
                KeyError::UnsupportedKey
                | KeyError::SettingsKeyTooPlain
                | KeyError::SameKey
                | KeyError::KeyTaken,
            ) => {}
        }
        assert!(is_translated(&name(error)), "{error:?}");
    }
}

#[test]
fn every_position_is_translated() {
    use Position::*;
    for position in [
        TopLeft,
        Top,
        TopRight,
        Left,
        Center,
        Right,
        BottomLeft,
        Bottom,
        BottomRight,
    ] {
        assert!(is_translated(&name(position)), "{position:?}");
    }
}

#[test]
fn every_language_can_be_chosen() {
    for language in LANGUAGES.map(name) {
        assert!(TEXTS.contains(&format!("\n  {language}: {{")), "{language}");
        let choice = format!("name=\"language\" value=\"{language}\"");
        assert!(SETTINGS.contains(&choice), "{language}");
    }
}

#[test]
fn every_way_to_open_the_map_can_be_chosen() {
    for open in [AutoOpen::Never, AutoOpen::Briefly, AutoOpen::Stay].map(name) {
        assert!(is_translated(&open), "{open}");
        let choice = format!("name=\"auto-open\" value=\"{open}\"");
        assert!(SETTINGS.contains(&choice), "{open}");
    }
    let time = format!("briefly: \"{} ", BRIEFLY.as_secs());
    assert_eq!(TEXTS.matches(&time).count(), LANGUAGES.len());
}

#[test]
fn sliders_have_the_right_ends() {
    let has_slider = |name: &str, ends: RangeInclusive<u8>| {
        let (min, max) = ends.into_inner();
        SETTINGS.contains(&format!(
            "id=\"{name}\" type=\"range\" min=\"{min}\" max=\"{max}\""
        ))
    };
    assert!(has_slider("opacity", OPACITY));
    assert!(has_slider("size", SIZE));
}

#[test]
fn windows_stay_until_their_closing_animation_ends() {
    let closing = |style: &str| {
        let (_, value) = style.split_once("--closing: ").unwrap();
        let (millis, _) = value.split_once("ms;").unwrap();
        Duration::from_millis(millis.parse().unwrap())
    };
    assert!(closing(MAP_STYLE) < MAP_CLOSING);
    assert!(closing(SETTINGS_STYLE) < DRAWER_CLOSING);
}

#[test]
fn the_screens_know_everything_they_get() {
    let overlay: Overlay<()> = Overlay::new(Settings::default(), false);
    let view = serde_json::to_value(overlay.view()).unwrap();
    for name in view.as_object().unwrap().keys() {
        let known = |code: &str| {
            let words = code.split(|c: char| !c.is_alphanumeric() && c != '_');
            words.into_iter().any(|word| word == name)
        };
        assert!(known(MAP_CODE) || known(SETTINGS_CODE), "{name}");
    }
}

#[test]
fn every_drawing_fits_the_screens() {
    for map in maps::realms().iter().flat_map(|realm| &realm.maps) {
        let file = format!(
            "{}/../../ui/maps/{}.svg",
            env!("CARGO_MANIFEST_DIR"),
            map.id
        );
        let drawing = std::fs::read_to_string(&file).unwrap();
        for class in ["ground", "labels", "numbers"] {
            let group = format!("<g class=\"{class}\"");
            assert_eq!(drawing.matches(&group).count(), 1, "{class} in {file}");
        }
        assert!(drawing.contains(" viewBox=\""), "{file}");
        // The app's security rules block the first. The second would clash,
        // because a map can be on the screen more than once.
        for attribute in [" style=", " id="] {
            assert!(!drawing.contains(attribute), "{attribute} in {file}");
        }
    }
}
