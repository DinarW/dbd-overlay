//! Checks that the screens in `ui` agree with the core on what both need to know.

use overlay_core::{
    crosshair::{Killer, Shape, CHARGE, CROSSHAIR_OPACITY, CROSSHAIR_SIZE, FARTHEST, FOV},
    duel::{LONGEST_CHASE, LONGEST_PLAYER, MOST_POINTS},
    keys::KeyError,
    killers::killers,
    layout::{Position, MAP_CLOSING, SETTINGS_CLOSING},
    maps,
    overlay::Overlay,
    pages::{
        PageState, LEAST_LEFT, LONGEST_LINK, MOST_PAGES, PAGE_HEIGHT, PAGE_SIZE, PAGE_WIDTH,
        REFRESH,
    },
    pictures::{PictureError, LONGEST_SIDE},
    reshade::Progress,
    settings::{Language, SaveError, Settings, OPACITY, SIZE},
    streaks::{LONGEST_STREAK_NAME, MOST, OWN, SURVIVOR, WRONG_KEY},
    timers::{
        Color, Effect, LONGEST_NAME, MOST_TIMERS, NEW_TIMER, SECONDS, TIMER_OPACITY, TIMER_SIZE,
    },
    visible::{AutoOpen, BRIEFLY},
    widgets::{
        Motion, Third, WidgetKind, WidgetLook, LONGEST_HEADING, WIDGET_OPACITY, WIDGET_SIZE,
    },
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
const LANDING: &str = include_str!("../../../ui/landing.js");
const CROSSHAIR_STYLE: &str = include_str!("../../../ui/crosshair.css");
const ICONS: &str = include_str!("../../../ui/effects.js");
const LOOK: &str = include_str!("../../../ui/look.css");
const OWN_PICTURE: &str = include_str!("../../../ui/own-picture.js");
const MAP_STYLE: &str = include_str!("../../../ui/map.css");
const TIMERS_STYLE: &str = include_str!("../../../ui/timers.css");
const SETTINGS_STYLE: &str = include_str!("../../../ui/settings.css");
const WIDGET_CARDS: &str = include_str!("../../../ui/widget-cards.js");
const STREAM_CARD: &str = include_str!("../../../ui/stream-card.js");
const STREAK_NAMES: &str = include_str!("../../../ui/streak-names.js");
const WIDGETS_CODE: &str = include_str!("../../../ui/widgets.js");
const WIDGETS_STYLE: &str = include_str!("../../../ui/widgets.css");
const WIDGET_CODE: &str = include_str!("../../../ui/widget.js");
const DUEL_CODE: &str = include_str!("../../../ui/duel.js");
const DUEL_TAB: &str = include_str!("../../../ui/duel-tab.js");
const PAGES_TAB: &str = include_str!("../../../ui/pages-tab.js");
const UPDATES: &str = include_str!("../../../ui/updates.js");
const CAPABILITIES: &str = include_str!("../../../src-tauri/capabilities/default.json");
const CONFIG: &str = include_str!("../../../src-tauri/tauri.conf.json");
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
    let has_slider = |name: &str, ends: RangeInclusive<u16>| {
        let (min, max) = ends.into_inner();
        SETTINGS.contains(&format!(
            "id=\"{name}\" type=\"range\" min=\"{min}\" max=\"{max}\""
        ))
    };
    let wide = |ends: RangeInclusive<u8>| u16::from(*ends.start())..=u16::from(*ends.end());
    assert!(has_slider("opacity", wide(OPACITY)));
    assert!(has_slider("size", wide(SIZE)));
    assert!(has_slider("crosshair-size", wide(CROSSHAIR_SIZE)));
    assert!(has_slider("crosshair-opacity", wide(CROSSHAIR_OPACITY)));
    assert!(has_slider("crosshair-charge", CHARGE));
    assert!(has_slider("crosshair-fov", wide(FOV)));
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
    list(format!("size: {NEW_TIMER}, opacity: 100"));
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
        let charge = killer.charge().map(|time| format!("\n  {id}: {time},"));
        let charges = KILLERS.matches(&format!("\n  {id}: ")).count() - 1;
        assert_eq!(charges, usize::from(charge.is_some()), "{killer:?}");
        assert!(charge.is_none_or(|charge| KILLERS.contains(&charge)));
        let has_short_name = ICONS.contains(&format!("\n  {id}: \""));
        assert_ne!(has_short_name, killer == Killer::Other, "{killer:?}");
    }
    assert!(KILLERS.contains(&format!("FARTHEST = {FARTHEST};")));
    assert!(SETTINGS.contains("data-key=\"crosshair_key\""));
}

#[test]
fn every_crosshair_is_drawn() {
    use Shape::*;
    for shape in [Dot, Cross, Circle, Line, Steps, Landing] {
        match shape {
            Dot | Cross | Circle | Line | Steps | Landing => {}
        }
        let id = name(shape);
        assert!(CROSSHAIR_SHAPE.contains(&format!("\n  {id}: {{")), "{id}");
        let translations = TEXTS.matches(&format!(" {id}: \"")).count();
        assert_eq!(translations, LANGUAGES.len(), "{id}");
    }
}

#[test]
fn the_window_has_space_for_the_marks_of_the_weakest_throw() {
    // FARTHEST_AHEAD in crosshair.rs is made of the same numbers.
    assert!(LANDING.contains("weak: { speed: 25,"));
    assert!(LANDING.contains("RUN = 4;"));
    assert!(KILLERS.contains(&format!("fov: {},", FOV.end())));
}

#[test]
fn every_widget_can_be_chosen() {
    use WidgetKind::*;
    for kind in [Streak, Score, Duel] {
        match kind {
            Streak | Score | Duel => {}
        }
        let kind = name(kind);
        assert!(is_translated(&kind) && is_translated(&format!("{kind}Note")));
        assert!(WIDGET_CARDS.contains(&format!("\n  {kind}: [")), "{kind}");
        assert_eq!(
            WIDGET_CODE.contains(&format!("\n  {kind}(")),
            kind != "duel",
            "{kind}"
        );
    }
    for look in WidgetLook::ALL {
        let (width, height) = look.space(Streak);
        let id = name(look);
        assert!(is_translated(&format!("{id}Look")), "{id}");
        let space = format!("\n  {id}: [{width}, {height}],");
        assert!(WIDGET_CODE.contains(&space), "{space}");
    }
    let quoted = |ids: Vec<String>| format!("[\"{}\"]", ids.join("\", \""));
    let for_score = quoted(WidgetLook::FOR_SCORE.map(name).into());
    let thirds = quoted([Third::Goal, Third::Record, Third::None].map(name).into());
    let motions = quoted(
        [Motion::Always, Motion::Matches, Motion::Off]
            .map(name)
            .into(),
    );
    let has = |text: String| assert!(WIDGET_CARDS.contains(&text), "{text}");
    let (min, max) = WIDGET_SIZE.into_inner();
    has(format!("size: {{ min: {min}, max: {max},"));
    let (min, max) = WIDGET_OPACITY.into_inner();
    has(format!("opacity: {{ min: {min}, max: {max},"));
    has(format!("MOST = {MOST};"));
    has(format!("LONGEST_HEADING = {LONGEST_HEADING};"));
    for list in [for_score, thirds, motions] {
        has(list);
    }
}

#[test]
fn the_screens_know_the_1v1_timer() {
    for look in WidgetLook::FOR_DUEL {
        let (width, height) = look.space(WidgetKind::Duel);
        let space = format!("\n  {}: [{width}, {height}],", name(look));
        assert!(DUEL_CODE.contains(&space), "{space}");
    }
    let looks = WidgetLook::FOR_DUEL.map(name).join("\", \"");
    assert!(WIDGET_CARDS.contains(&format!("duel: [\"{looks}\"]")));
    assert!(DUEL_CODE.contains(&format!("LONGEST_CHASE = {LONGEST_CHASE};")));
    assert!(DUEL_TAB.contains(&format!("LONGEST_PLAYER = {LONGEST_PLAYER};")));
    assert!(DUEL_TAB.contains(&format!("MOST_POINTS = {MOST_POINTS};")));
    for key in ["duel_clock_key", "duel_back_key", "duel_swap_key"] {
        assert!(SETTINGS.contains(&format!("data-key=\"{key}\"")), "{key}");
        assert!(SETTINGS_CODE.contains(&format!("{key}: ")), "{key}");
        assert!(DUEL_TAB.contains(&format!("\"{key}\"")), "{key}");
    }
}

#[test]
fn the_screens_know_the_web_pages() {
    assert!(PAGES_TAB.contains(&format!("MOST_PAGES = {MOST_PAGES};")));
    assert!(PAGES_TAB.contains(&format!("LONGEST_LINK = {LONGEST_LINK};")));
    assert!(PAGES_TAB.contains(&format!("REFRESH = {REFRESH:?};")));
    let has_ends = |name: &str, min: u16, max: u16| {
        assert!(
            PAGES_TAB.contains(&format!("{name}: {{ min: {min}, max: {max}")),
            "{name}"
        );
    };
    has_ends("width", *PAGE_WIDTH.start(), *PAGE_WIDTH.end());
    has_ends("height", *PAGE_HEIGHT.start(), *PAGE_HEIGHT.end());
    let (width, height) = LEAST_LEFT;
    let least = format!("LEAST_LEFT = {{ width: {width}, height: {height} }};");
    assert!(PAGES_TAB.contains(&least), "{least}");
    for (name, ends) in [("size", PAGE_SIZE), ("opacity", WIDGET_OPACITY)] {
        has_ends(name, (*ends.start()).into(), (*ends.end()).into());
    }
    for state in [
        PageState::WrongLink,
        PageState::Loading,
        PageState::NotFound,
    ] {
        assert!(is_translated(&name(state)), "{state:?}");
    }
}

/// Otherwise any website that the player adds could control the overlay.
#[test]
fn web_pages_cannot_ask_the_app_for_anything() {
    assert!(!CAPABILITIES.contains("page"));
    assert!(!CAPABILITIES.contains("sign"));
    assert!(!CAPABILITIES.contains("records"));
    assert!(!CAPABILITIES.contains('*'));
    assert!(!CAPABILITIES.contains("remote"));
}

/// The app's security rules only let the screens go where updates are found.
#[test]
fn updates_come_from_the_projects_own_page() {
    let project = env!("CARGO_PKG_REPOSITORY")
        .strip_prefix("https://github.com/")
        .unwrap();
    let asked = format!("\"https://api.github.com/repos/{project}/releases/latest\"");
    assert!(UPDATES.contains(&asked), "{asked}");
    let page = format!("\"github.com/{project}/releases/latest\"");
    assert!(UPDATES.contains(&page), "{page}");
    assert_eq!(UPDATES.matches("https://").count(), 1);
    assert!(
        CONFIG.contains("connect-src 'self' ipc: http://ipc.localhost https://api.github.com\"")
    );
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

#[test]
fn the_player_knows_why_presets_stay() {
    for progress in [Progress::Ready, Progress::GameRuns, Progress::Failed] {
        match progress {
            Progress::Ready | Progress::GameRuns | Progress::Failed => {}
        }
        assert!(is_translated(&name(progress)), "{progress:?}");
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
    assert!(closing(SETTINGS_STYLE) < SETTINGS_CLOSING);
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
            STREAM_CARD,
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
