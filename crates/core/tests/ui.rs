//! Checks that the screens in `ui` agree with the core on what both need to know.

use overlay_core::{
    crosshair::{Killer, Shape, CROSSHAIR_OPACITY, CROSSHAIR_SIZE, FARTHEST},
    keys::KeyError,
    killers::killers,
    layout::{Position, DRAWER_CLOSING, MAP_CLOSING},
    maps,
    overlay::Overlay,
    pictures::{PictureError, LONGEST_SIDE},
    settings::{Language, SaveError, Settings, OPACITY, SIZE},
    streaks::{LONGEST_STREAK_NAME, MOST, OWN, SURVIVOR, WRONG_KEY},
    timers::{Color, Effect, LONGEST_NAME, MOST_TIMERS, SECONDS, TIMER_OPACITY, TIMER_SIZE},
    visible::{AutoOpen, BRIEFLY},
    widgets::{WidgetKind, WidgetLook, WIDGET_OPACITY, WIDGET_SIZE},
};
use serde::Serialize;
use std::{ops::RangeInclusive, time::Duration};

const TEXTS: &str = include_str!("../../../ui/i18n.js");
const SETTINGS: &str = include_str!("../../../ui/settings.html");
const MAP_CODE: &str = include_str!("../../../ui/map.js");
const SETTINGS_CODE: &str = include_str!("../../../ui/settings.js");
const TIMERS_CODE: &str = include_str!("../../../ui/timers.js");
const TIMER_LIST: &str = include_str!("../../../ui/timer-list.js");
const KILLERS: &str = include_str!("../../../ui/killers.js");
const CROSSHAIR_CODE: &str = include_str!("../../../ui/crosshair.js");
const CROSSHAIR_SHAPE: &str = include_str!("../../../ui/crosshair-shape.js");
const CROSSHAIR_STYLE: &str = include_str!("../../../ui/crosshair.css");
const ICONS: &str = include_str!("../../../ui/effects.js");
const LOOK: &str = include_str!("../../../ui/look.css");
const OWN_PICTURE: &str = include_str!("../../../ui/own-picture.js");
const MAP_STYLE: &str = include_str!("../../../ui/map.css");
const TIMERS_STYLE: &str = include_str!("../../../ui/timers.css");
const SETTINGS_STYLE: &str = include_str!("../../../ui/settings.css");
const WIDGET_CARDS: &str = include_str!("../../../ui/widget-cards.js");
const STREAK_NAMES: &str = include_str!("../../../ui/streak-names.js");
const WIDGETS_CODE: &str = include_str!("../../../ui/widgets.js");
const WIDGETS_STYLE: &str = include_str!("../../../ui/widgets.css");
const WIDGET_CODE: &str = include_str!("../../../ui/widget.js");
const STREAKS_TAB: &str = include_str!("../../../ui/streaks-tab.js");
const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const LANGUAGES: [Language; 6] = [
    Language::En,
    Language::De,
    Language::Ru,
    Language::Pt,
    Language::Es,
    Language::Pl,
];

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
fn own_pictures_fit_both_sides() {
    for error in [
        PictureError::PictureUnusable,
        PictureError::PictureNotChanged,
    ] {
        match error {
            PictureError::PictureUnusable | PictureError::PictureNotChanged => {}
        }
        assert!(is_translated(&name(error)), "{error:?}");
    }
    assert!(OWN_PICTURE.contains(&format!("LONGEST_SIDE = {LONGEST_SIDE};")));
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
        let choice = format!("[\"{language}\", ");
        assert!(SETTINGS_CODE.contains(&choice), "{language}");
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
    assert!(has_slider("crosshair-size", CROSSHAIR_SIZE));
    assert!(has_slider("crosshair-opacity", CROSSHAIR_OPACITY));
}

#[test]
fn every_timer_can_be_chosen() {
    for effect in Effect::ALL {
        let id = name(effect);
        assert!(is_translated(&id), "{effect:?}");
        let choice = format!("\n  {id}: {},", effect.seconds());
        assert!(TIMER_LIST.contains(&choice), "{effect:?}");
        // Without the game's picture there is a short name or an own drawing.
        let has_short_name = ICONS.contains(&format!("\n  {id}: \""));
        let drawing = std::fs::read_to_string(format!("{ROOT}/../../ui/effects/{id}.svg"));
        assert_ne!(has_short_name, drawing.is_ok(), "{effect:?}");
        // The app's security rules block them.
        assert!(!drawing.is_ok_and(|drawing| drawing.contains(" style=")));
    }
    let list = |text: String| assert!(TIMER_LIST.contains(&text), "{text}");
    let (min, max) = SECONDS.into_inner();
    list(format!("min: {min}, max: {max},"));
    list(format!("Math.max({min}, Math.min({max}, "));
    let (min, max) = TIMER_SIZE.into_inner();
    list(format!("size: {{ min: {min}, max: {max},"));
    let (min, max) = TIMER_OPACITY.into_inner();
    list(format!("opacity: {{ min: {min}, max: {max},"));
    list(format!("MOST_TIMERS = {MOST_TIMERS};"));
    list(format!("maxLength: {LONGEST_NAME},"));
}

#[test]
fn every_color_can_be_chosen() {
    use Color::*;
    for color in [Violet, Blue, Green, Orange, Red, White] {
        let color = name(color);
        for list in [TIMER_LIST, KILLERS] {
            assert!(list.contains(&format!("\"{color}\"")), "{color}");
        }
        assert!(LOOK.contains(&format!("[data-color=\"{color}\"]")));
        let translations = TEXTS.matches(&format!(" {color}: \"")).count();
        assert_eq!(translations, LANGUAGES.len());
    }
}

#[test]
fn every_killer_can_be_chosen() {
    for killer in Killer::ALL {
        let id = name(killer);
        let translations = TEXTS.matches(&format!("\n      {id}: \"")).count();
        assert_eq!(translations, LANGUAGES.len(), "{killer:?}");
        let choice = format!("\n  {id}: \"{}\",", name(killer.shape()));
        assert!(KILLERS.contains(&choice), "{killer:?}");
        let has_short_name = ICONS.contains(&format!("\n  {id}: \""));
        assert_ne!(has_short_name, killer == Killer::Other, "{killer:?}");
    }
    assert!(KILLERS.contains(&format!("FARTHEST = {FARTHEST};")));
    assert!(SETTINGS.contains("data-key=\"crosshair_key\""));
}

#[test]
fn every_crosshair_is_drawn() {
    use Shape::*;
    for shape in [Dot, Cross, Circle, Line, Steps] {
        match shape {
            Dot | Cross | Circle | Line | Steps => {}
        }
        let id = name(shape);
        assert!(CROSSHAIR_SHAPE.contains(&format!("\n  {id}: {{")), "{id}");
        let translations = TEXTS.matches(&format!(" {id}: \"")).count();
        assert_eq!(translations, LANGUAGES.len(), "{id}");
    }
}

#[test]
fn every_widget_can_be_chosen() {
    use WidgetKind::*;
    for kind in [Streak, Score, Run] {
        match kind {
            Streak | Score | Run => {}
        }
        let kind = name(kind);
        assert!(is_translated(&kind) && is_translated(&format!("{kind}Note")));
        assert!(WIDGET_CARDS.contains(&format!("\n  {kind}: [")), "{kind}");
        assert!(WIDGET_CODE.contains(&format!("\n  {kind}({{")), "{kind}");
    }
    for look in [WidgetLook::Card, WidgetLook::Plain].map(name) {
        assert!(is_translated(&format!("{look}Look")), "{look}");
        assert!(WIDGET_CARDS.contains(&format!("\"{look}\"")), "{look}");
    }
    let has = |text: String| assert!(WIDGET_CARDS.contains(&text), "{text}");
    let (min, max) = WIDGET_SIZE.into_inner();
    has(format!("size: {{ min: {min}, max: {max},"));
    let (min, max) = WIDGET_OPACITY.into_inner();
    has(format!("opacity: {{ min: {min}, max: {max},"));
    has(format!("MOST = {MOST};"));
}

#[test]
fn the_screens_know_the_streaks() {
    for id in SURVIVOR {
        assert!(is_translated(id), "{id}");
        assert!(STREAK_NAMES.contains(&format!("\"{id}\"")), "{id}");
    }
    assert!(STREAK_NAMES.contains(&format!("OWN = \"{OWN}\";")));
    let longest = format!("maxlength=\"{LONGEST_STREAK_NAME}\"");
    assert!(SETTINGS.contains(&longest));
    let time = format!(" {} ", WRONG_KEY.as_secs());
    let lines: Vec<_> = TEXTS.lines().collect();
    let hints = lines
        .windows(2)
        .filter(|pair| pair[0].contains(" wrongKey:"));
    let right = hints.filter(|pair| pair.concat().contains(&time)).count();
    assert_eq!(right, LANGUAGES.len());
    for key in ["won_key", "lost_key"] {
        assert!(SETTINGS.contains(&format!("data-key=\"{key}\"")), "{key}");
        assert!(SETTINGS_CODE.contains(&format!("{key}: ")), "{key}");
    }
}

/// The folder can be taken out, but it can't be there in part.
#[test]
fn every_killer_has_a_picture_or_none_has() {
    let folder = format!("{ROOT}/../../ui/game-icons/killers");
    let Ok(files) = std::fs::read_dir(&folder) else {
        return;
    };
    assert_eq!(files.count(), killers().len());
    for killer in killers() {
        let file = format!("{folder}/{}.webp", killer.id);
        assert!(std::path::Path::new(&file).exists(), "{file}");
    }
}

#[test]
fn windows_stay_until_their_closing_animation_ends() {
    let closing = |style: &str| {
        let (_, value) = style.split_once("--closing: ").unwrap();
        let (millis, _) = value.split_once("ms;").unwrap();
        Duration::from_millis(millis.parse().unwrap())
    };
    assert!(closing(MAP_STYLE) < MAP_CLOSING);
    assert!(closing(TIMERS_STYLE) < MAP_CLOSING);
    assert!(closing(CROSSHAIR_STYLE) < MAP_CLOSING);
    assert!(closing(WIDGETS_STYLE) < MAP_CLOSING);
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
        let screens = [
            MAP_CODE,
            TIMERS_CODE,
            CROSSHAIR_CODE,
            WIDGETS_CODE,
            SETTINGS_CODE,
            STREAKS_TAB,
            WIDGET_CARDS,
        ];
        assert!(screens.into_iter().any(known), "{name}");
    }
}

#[test]
fn every_drawing_fits_the_screens() {
    for map in maps::realms().iter().flat_map(|realm| &realm.maps) {
        let file = format!("{}/../../ui/maps/{}.svg", ROOT, map.id);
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
