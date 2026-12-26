//! Decides what the overlay does. Everything that happens comes in here: keys,
//! what was read from the screen, what the player does in the settings, and time
//! that has passed. What to do about it goes out as actions, which the app
//! carries out in their order.

use crate::{
    layout::{glide, place_drawer, place_map, Rect, DRAWER_CLOSING, MAP_CLOSING},
    maps,
    reader::{Readable, Sighting, Sightings, Spot},
    settings::{Language, Settings},
    visible::{Announcement, Closing, Show, Visible},
};
use serde::Serialize;
use std::time::{Duration, Instant};

/// Width of the settings drawer before screen scaling.
const DRAWER_WIDTH: f64 = 500.0;

/// The window that the player is using. The app decides what `W` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active<W> {
    pub window: W,
    pub is_game: bool,
    /// A point on the screen that the window is on.
    pub center: Option<(i32, i32)>,
}

/// Something for the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action<W> {
    /// Call `Overlay::lay_out`, and let both windows draw what `view` returns.
    Redraw,
    MoveMap(Move),
    HideMap,
    /// Show the settings, so that the player can type there.
    ShowSettings,
    HideSettings,
    /// Listen for the keys again, in case the player was choosing a new one.
    ResumeKeys,
    /// Give this window the focus.
    Activate(W),
    TranslateMenu(Language),
    /// Call `Overlay::time_is_up` after this time.
    Wait(Duration, Timer),
}

/// What the overlay is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timer {
    /// An announcement was on screen for long enough.
    Announced(Announcement),
    /// The map's closing animation is over. Has the value of `map_moves`.
    MapClosed(u32),
    /// The settings' closing animation is over.
    SettingsClosed,
}

/// The way of the map window to a new place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    from: Rect,
    to: Rect,
    /// The value of `map_moves`.
    number: u32,
}

impl Move {
    /// Whether the window glides. Otherwise it is at its new place at once.
    pub fn glides(self) -> bool {
        self.from != self.to
    }
}

/// What the two windows draw.
#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub show: Show,
    pub unit: f64,
    pub caption: f64,
    pub settings_open: bool,
    pub settings: Settings,
    pub map: Option<String>,
    pub map_is_old: bool,
    /// Set while the map closes by itself.
    pub closing: Option<Closing>,
    pub settings_key_taken: bool,
    /// Windows lacks text recognition for the chosen language.
    pub cannot_read: bool,
}

pub struct Overlay<W> {
    settings: Settings,
    /// The chosen map. Not saved, because it is wrong once the match is over.
    map: Option<String>,
    /// Another match may have started since the map was read.
    map_is_old: bool,
    /// The map was read since the last match ended. A map that the player chooses
    /// before that is meant for the next match.
    in_match: bool,
    sightings: Sightings,
    readable: Readable,
    visible: Visible,
    /// Where the next match shows the name of its map.
    title_area: Option<Rect>,
    /// Where the map is drawn while it is visible.
    map_area: Option<Rect>,
    /// One percent of the screen height, as a share of the map window's height.
    map_unit: f64,
    /// Height of the space for the map's name, as a share of the same height.
    map_caption: f64,
    /// Where the map window should be, or `None` when it should be hidden.
    map_target: Option<Rect>,
    /// Where the map window is, or `None` once it is hidden.
    map_window: Option<Rect>,
    /// Counts the changes of `map_target`, so a new one ends older animations.
    map_moves: u32,
    /// Set when another program had the settings key at startup.
    settings_key_taken: bool,
    /// A point on the screen the game is on.
    screen_point: Option<(i32, i32)>,
    /// What to return to when the settings close.
    previous: Option<W>,
}

impl<W> Overlay<W> {
    pub fn new(settings: Settings, settings_key_taken: bool) -> Self {
        Self {
            settings,
            map: None,
            map_is_old: false,
            in_match: false,
            sightings: Sightings::default(),
            readable: Readable::default(),
            visible: Visible::default(),
            title_area: None,
            map_area: None,
            map_unit: 0.0,
            map_caption: 0.0,
            map_target: None,
            map_window: None,
            map_moves: 0,
            settings_key_taken,
            screen_point: None,
            previous: None,
        }
    }

    pub fn set_readable(&mut self, readable: Readable) {
        self.readable = readable;
    }

    /// A point on the screen that the overlay belongs on, if that is known.
    pub fn screen_point(&self) -> Option<(i32, i32)> {
        self.screen_point
    }

    pub fn view(&self) -> View {
        View {
            show: self.visible.show(),
            unit: self.map_unit,
            caption: self.map_caption,
            settings_open: self.visible.settings(),
            settings: self.settings.clone(),
            map: self.map.clone(),
            map_is_old: self.map_is_old,
            closing: self.visible.closing(),
            settings_key_taken: self.settings_key_taken,
            cannot_read: match self.settings.language {
                Language::Ru => !self.readable.cyrillic,
                Language::En | Language::De => !self.readable.latin,
            },
        }
    }

    pub fn press_map_key(&mut self, active: Option<Active<W>>) -> Vec<Action<W>> {
        let in_game = active.as_ref().is_some_and(|active| active.is_game);
        let may_open = in_game || !self.settings.only_in_game;
        let hint = if self.map.is_some() || self.visible.show() == Show::Map {
            None
        } else if may_open {
            self.visible.hint()
        } else {
            return vec![];
        };
        if hint.is_none() && !self.visible.toggle(may_open) {
            return vec![];
        }
        self.screen_point = active.and_then(|active| active.center);
        redraw_until(hint)
    }

    pub fn press_settings_key(&mut self, active: Option<Active<W>>) -> Vec<Action<W>> {
        if self.visible.settings() {
            self.close_settings()
        } else {
            self.open_settings(active)
        }
    }

    /// Opens the settings, or brings them to the front.
    pub fn open_settings(&mut self, active: Option<Active<W>>) -> Vec<Action<W>> {
        if self.visible.set_settings(true) {
            self.screen_point = active.as_ref().and_then(|active| active.center);
            self.previous = active.map(|active| active.window);
        }
        vec![Action::Redraw, Action::ShowSettings]
    }

    pub fn close_settings(&mut self) -> Vec<Action<W>> {
        if !self.visible.set_settings(false) {
            return vec![];
        }
        let mut actions = vec![Action::ResumeKeys];
        // Hand focus back before the drawer slides away, so the game never waits
        // for it. Only the active window may do that.
        actions.extend(self.previous.take().map(Action::Activate));
        actions.push(Action::Redraw);
        actions.push(Action::Wait(DRAWER_CLOSING, Timer::SettingsClosed));
        actions
    }

    /// Whether these settings have other keys than now. The app has to listen
    /// for those before `take_settings`.
    pub fn has_new_keys(&self, settings: &Settings) -> bool {
        let old = &self.settings;
        old.map_key != settings.map_key || old.settings_key != settings.settings_key
    }

    pub fn take_settings(&mut self, settings: Settings) -> Vec<Action<W>> {
        // The app could listen for the new keys, so they aren't taken.
        self.settings_key_taken &= !self.has_new_keys(&settings);
        let language = settings.language;
        let translate = language != self.settings.language;
        self.settings = settings;
        let translate = translate.then_some(Action::TranslateMenu(language));
        translate.into_iter().chain([Action::Redraw]).collect()
    }

    /// The player chose a map in the settings, or none.
    pub fn choose_map(&mut self, map: Option<String>) -> Vec<Action<W>> {
        self.map = map.filter(|id| maps::exists(id));
        self.map_is_old = false;
        vec![Action::Redraw]
    }

    /// Whether to look for something in this part of the screen now.
    pub fn wants_reading(&mut self, spot: Spot, area: Rect) -> bool {
        if spot == Spot::Title {
            self.title_area = Some(area);
        }
        // The map would cover the name, or be read itself.
        let covered = self.map_area.is_some_and(|map| map.overlaps(area));
        self.settings.read_screen && !covered
    }

    /// A map was found on the screen. Also returns how it was seen.
    pub fn see_map(
        &mut self,
        spot: Spot,
        map: &'static str,
        active: Option<Active<W>>,
        now: Instant,
    ) -> (Sighting, Vec<Action<W>>) {
        // The details can be opened at any time. They only matter if the title
        // was missed.
        if spot == Spot::Details && self.map.as_deref() == Some(map) {
            self.in_match = true;
            let was_old = std::mem::take(&mut self.map_is_old);
            let redraw = was_old.then_some(Action::Redraw);
            return (Sighting::Known, redraw.into_iter().collect());
        }
        let sighting = self.sightings.see(map, now);
        if sighting != Sighting::New {
            return (sighting, vec![]);
        }
        self.map = Some(map.to_owned());
        self.map_is_old = false;
        self.in_match = true;
        let announcement = self.visible.announce(self.settings.auto_open);
        if announcement.is_some() {
            // Nobody pressed a key, so this may be the first time that the
            // screen with the game matters.
            let game = active.filter(|active| active.is_game);
            self.screen_point = game.and_then(|game| game.center).or(self.screen_point);
        }
        (sighting, redraw_until(announcement))
    }

    /// A match may have started without its map being found, so the last map may
    /// be the wrong one.
    pub fn miss_map(&mut self) -> Vec<Action<W>> {
        self.map_is_old = self.in_match;
        vec![Action::Redraw]
    }

    /// The match is over. Its map would be wrong in the next one.
    pub fn end_match(&mut self) -> Vec<Action<W>> {
        self.map = None;
        self.map_is_old = false;
        self.in_match = false;
        self.sightings = Sightings::default();
        self.visible.match_over();
        vec![Action::Redraw]
    }

    pub fn time_is_up(&mut self, timer: Timer) -> Vec<Action<W>> {
        match timer {
            Timer::Announced(announcement) => {
                let hides_title = self.hides_title();
                self.visible.end(announcement, hides_title);
                vec![Action::Redraw]
            }
            Timer::MapClosed(number) if number == self.map_moves => {
                self.map_window = None;
                self.map_area = None;
                vec![Action::HideMap]
            }
            Timer::SettingsClosed if !self.visible.settings() => vec![Action::HideSettings],
            // It was opened again meanwhile.
            Timer::MapClosed(_) | Timer::SettingsClosed => vec![],
        }
    }

    /// Finds the place of the map on a screen, which has these bounds and this
    /// scale. Returns what to do if that place is a new one.
    pub fn lay_out(&mut self, screen: Option<(Rect, f64)>) -> Option<Action<W>> {
        let shown = screen.filter(|_| self.visible.show() != Show::Nothing);
        let place = shown.map(|(screen, scale)| {
            let taken = if self.visible.settings() {
                drawer(screen, scale).width
            } else {
                0
            };
            let settings = &self.settings;
            let (size, position) = (settings.size, settings.position);
            // The question whether the map is old stands beside its name.
            let named = settings.show_name || (self.map.is_some() && self.map_is_old);
            place_map(screen, size, position, named, taken)
        });
        if let Some(place) = place {
            self.map_area = Some(place.drawn);
            self.map_unit = place.unit;
            self.map_caption = place.caption;
        }
        let target = place.map(|place| place.window);
        if target == self.map_target {
            return None;
        }
        self.map_target = target;
        self.map_moves += 1;
        let number = self.map_moves;
        let Some(to) = target else {
            return Some(Action::Wait(MAP_CLOSING, Timer::MapClosed(number)));
        };
        // The window can only glide if nothing but its place changes.
        let same_size = |from: &Rect| (from.width, from.height) == (to.width, to.height);
        let from = self.map_window.filter(same_size).unwrap_or(to);
        Some(Action::MoveMap(Move { from, to, number }))
    }

    /// The next place of the map window. `done` runs from 0 to 1. Returns `None`
    /// if the window is there already, or should be somewhere else by now.
    pub fn step(&mut self, way: Move, done: f64) -> Option<Rect> {
        let place = glide(way.from, way.to, done);
        if self.map_moves != way.number || self.map_window == Some(place) {
            return None;
        }
        self.map_window = Some(place);
        self.map_window
    }

    /// Whether the map is where the next match shows the name of its map.
    fn hides_title(&self) -> bool {
        let areas = self.map_area.zip(self.title_area);
        areas.is_some_and(|(map, title)| map.overlaps(title))
    }
}

/// Where the settings go on a screen with these bounds and this scale.
pub fn drawer(screen: Rect, scale: f64) -> Rect {
    place_drawer(screen, DRAWER_WIDTH * scale)
}

/// Draws an announcement, and ends it once its time is over.
fn redraw_until<W>(announcement: Option<Announcement>) -> Vec<Action<W>> {
    let wait = announcement.map(|a| Action::Wait(a.lasts, Timer::Announced(a)));
    [Action::Redraw].into_iter().chain(wait).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        keys::{Chord, Mods},
        layout::Position,
        visible::AutoOpen,
    };

    const SCREEN: (Rect, f64) = (
        Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        1.0,
    );
    const GAME: Active<&str> = Active {
        window: "game",
        is_game: true,
        center: Some((960, 540)),
    };
    const BROWSER: Active<&str> = Active {
        window: "browser",
        is_game: false,
        center: Some((-500, 300)),
    };

    /// Carries out the actions as the app does, but only notes what happens to
    /// the windows. Time passes when `wait` is called.
    struct App {
        overlay: Overlay<&'static str>,
        now: Instant,
        timers: Vec<(Instant, Timer)>,
        /// Where the map window is, if it is on screen.
        map: Option<Rect>,
        settings: bool,
        focus: &'static str,
    }

    impl App {
        fn new(change: impl FnOnce(&mut Settings)) -> Self {
            let mut settings = Settings::default();
            change(&mut settings);
            Self {
                overlay: Overlay::new(settings, false),
                now: Instant::now(),
                timers: vec![],
                map: None,
                settings: false,
                focus: GAME.window,
            }
        }

        /// An app whose map was just read from the title.
        fn in_match(change: impl FnOnce(&mut Settings)) -> Self {
            let mut app = Self::new(change);
            app.read_title("coal-tower");
            app
        }

        fn act(&mut self, actions: Vec<Action<&'static str>>) {
            for action in actions {
                match action {
                    Action::Redraw => {
                        let action = self.overlay.lay_out(Some(SCREEN));
                        self.act(action.into_iter().collect());
                    }
                    Action::MoveMap(way) => {
                        if let Some(place) = self.overlay.step(way, 1.0) {
                            self.map = Some(place);
                        }
                    }
                    Action::HideMap => self.map = None,
                    Action::ShowSettings => {
                        self.settings = true;
                        self.focus = "settings";
                    }
                    Action::HideSettings => self.settings = false,
                    Action::Activate(window) => self.focus = window,
                    Action::Wait(time, timer) => self.timers.push((self.now + time, timer)),
                    Action::ResumeKeys | Action::TranslateMenu(_) => {}
                }
            }
        }

        fn wait(&mut self, millis: u64) {
            let end = self.now + Duration::from_millis(millis);
            loop {
                self.timers.sort_by_key(|(time, _)| *time);
                if self.timers.first().is_none_or(|(time, _)| *time > end) {
                    break;
                }
                let (time, timer) = self.timers.remove(0);
                self.now = time;
                let actions = self.overlay.time_is_up(timer);
                self.act(actions);
            }
            self.now = end;
        }

        fn press_map_key(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.press_map_key(Some(active));
            self.act(actions);
        }

        fn press_settings_key(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.press_settings_key(Some(active));
            self.act(actions);
        }

        fn see(&mut self, spot: Spot, map: &'static str) -> Sighting {
            let (sighting, actions) = self.overlay.see_map(spot, map, Some(GAME), self.now);
            self.act(actions);
            sighting
        }

        /// The title is on screen long enough for two looks at it.
        fn read_title(&mut self, map: &'static str) {
            assert_eq!(self.see(Spot::Title, map), Sighting::Unsure);
            self.wait(300);
            assert_eq!(self.see(Spot::Title, map), Sighting::New);
        }

        fn choose(&mut self, map: &str) {
            let actions = self.overlay.choose_map(Some(map.to_owned()));
            self.act(actions);
        }

        fn miss_map(&mut self) {
            let actions = self.overlay.miss_map();
            self.act(actions);
        }

        fn end_match(&mut self) {
            let actions = self.overlay.end_match();
            self.act(actions);
        }

        fn show(&self) -> Show {
            self.overlay.view().show
        }

        /// The map and whether it is marked as maybe the wrong one.
        fn chosen(&self) -> (Option<String>, bool) {
            let view = self.overlay.view();
            (view.map, view.map_is_old)
        }
    }

    fn some(map: &str) -> Option<String> {
        Some(map.to_owned())
    }

    #[test]
    fn the_map_key_opens_and_closes_the_map() {
        let mut app = App::in_match(|s| s.auto_open = AutoOpen::Never);
        app.wait(5_000);
        assert_eq!((app.show(), app.map), (Show::Nothing, None));
        app.press_map_key(GAME);
        assert_eq!(app.show(), Show::Map);
        assert!(app.map.is_some());
        app.press_map_key(GAME);
        assert_eq!(app.show(), Show::Nothing);
        assert!(app.map.is_some(), "until its animation is over");
        app.wait(200);
        assert_eq!(app.map, None);
        assert_eq!(app.focus, GAME.window, "the map never takes the focus");
    }

    #[test]
    fn the_map_key_belongs_to_other_programs_outside_the_game() {
        let mut app = App::in_match(|_| ());
        app.wait(11_000);
        app.press_map_key(BROWSER);
        assert_eq!(app.show(), Show::Nothing);
        // An open map can be closed anywhere.
        app.press_map_key(GAME);
        app.press_map_key(BROWSER);
        assert_eq!(app.show(), Show::Nothing);

        let mut app = App::new(|s| s.only_in_game = false);
        app.choose("coal-tower");
        app.press_map_key(BROWSER);
        assert_eq!(app.show(), Show::Map);
        assert_eq!(app.overlay.screen_point(), BROWSER.center);
    }

    #[test]
    fn without_a_map_the_key_shows_a_hint() {
        let mut app = App::new(|_| ());
        app.press_map_key(BROWSER);
        assert_eq!(app.show(), Show::Nothing);
        app.press_map_key(GAME);
        assert_eq!(app.show(), Show::Notice);
        // Pressed again, it stays for its full time once more.
        app.wait(4_000);
        app.press_map_key(GAME);
        app.wait(4_000);
        assert_eq!(app.show(), Show::Notice);
        app.wait(1_000);
        assert_eq!(app.show(), Show::Nothing);
        app.wait(200);
        assert_eq!(app.map, None);
    }

    #[test]
    fn a_map_opens_by_itself_when_it_is_read() {
        let mut app = App::in_match(|_| ());
        assert_eq!(app.show(), Show::Map);
        assert_eq!(app.chosen(), (some("coal-tower"), false));
        assert_eq!(app.overlay.screen_point(), GAME.center);
        // The title is still there, but that is no news.
        assert_eq!(app.see(Spot::Title, "coal-tower"), Sighting::Known);
        app.wait(10_000);
        assert_eq!(app.show(), Show::Nothing);
    }

    #[test]
    fn one_look_at_a_title_is_not_enough() {
        let mut app = App::new(|_| ());
        app.see(Spot::Title, "coal-tower");
        assert_eq!(app.chosen(), (None, false));
        assert_eq!(app.show(), Show::Nothing);
    }

    #[test]
    fn a_map_that_would_hide_the_next_title_does_not_stay() {
        for (position, later) in [
            (Position::BottomLeft, Show::Nothing),
            (Position::TopRight, Show::Map),
        ] {
            let mut app = App::new(|s| {
                s.auto_open = AutoOpen::Stay;
                s.position = position;
            });
            let title = Spot::Title.area(SCREEN.0);
            assert!(app.overlay.wants_reading(Spot::Title, title));
            app.read_title("coal-tower");
            app.wait(11_000);
            assert_eq!(app.show(), later, "{position:?}");
        }
    }

    #[test]
    fn nothing_is_read_below_the_map() {
        let title = Spot::Title.area(SCREEN.0);
        let mut app = App::new(|s| s.position = Position::BottomLeft);
        app.choose("coal-tower");
        assert!(app.overlay.wants_reading(Spot::Title, title));
        app.press_map_key(GAME);
        assert!(!app.overlay.wants_reading(Spot::Title, title));
        app.press_map_key(GAME);
        assert!(
            !app.overlay.wants_reading(Spot::Title, title),
            "still there"
        );
        app.wait(200);
        assert!(app.overlay.wants_reading(Spot::Title, title));

        let mut off = App::new(|s| s.read_screen = false);
        assert!(!off.overlay.wants_reading(Spot::Title, title));
    }

    #[test]
    fn the_settings_take_the_focus_and_give_it_back() {
        let mut app = App::new(|_| ());
        app.press_settings_key(BROWSER);
        assert!(app.settings);
        assert_eq!((app.show(), app.focus), (Show::Map, "settings"));
        assert_eq!(app.overlay.screen_point(), BROWSER.center);
        // Opened again from the menu beside the clock, they still return to
        // where the player came from.
        let menu = Active {
            window: "menu",
            ..GAME
        };
        let actions = app.overlay.open_settings(Some(menu));
        assert_eq!(actions, [Action::Redraw, Action::ShowSettings]);
        app.press_settings_key(menu);
        assert_eq!((app.show(), app.focus), (Show::Nothing, "browser"));
        assert!(app.settings, "until their animation is over");
        app.wait(300);
        assert!(!app.settings);
        assert_eq!(app.overlay.close_settings(), [], "closed already");
    }

    #[test]
    fn closing_the_settings_returns_to_the_game_first() {
        let mut app = App::new(|_| ());
        app.press_settings_key(GAME);
        assert_eq!(
            app.overlay.close_settings(),
            [
                Action::ResumeKeys,
                Action::Activate("game"),
                Action::Redraw,
                Action::Wait(DRAWER_CLOSING, Timer::SettingsClosed),
            ]
        );
    }

    #[test]
    fn windows_that_open_again_are_not_hidden() {
        let mut app = App::in_match(|_| ());
        app.wait(11_000);
        app.press_map_key(GAME);
        app.press_map_key(GAME);
        app.wait(100);
        app.press_map_key(GAME);
        app.wait(1_000);
        assert!(app.map.is_some());

        app.press_settings_key(GAME);
        app.press_settings_key(GAME);
        app.wait(100);
        app.press_settings_key(GAME);
        app.wait(1_000);
        assert!(app.settings);
    }

    #[test]
    fn the_map_key_can_be_typed_in_the_settings() {
        let mut app = App::in_match(|_| ());
        app.press_settings_key(GAME);
        assert_eq!(app.overlay.press_map_key(Some(GAME)), []);
        assert_eq!(app.show(), Show::Map);
    }

    #[test]
    fn a_map_that_opened_briefly_tells_when_it_closes() {
        let mut app = App::in_match(|_| {});
        let closing = app.overlay.view().closing.unwrap();
        assert_eq!(closing.millis, 10_000);
        app.wait(5_000);
        assert_eq!(app.overlay.view().closing, Some(closing));
        app.wait(5_000);
        assert_eq!(app.overlay.view().closing, None);

        let app = App::in_match(|settings| settings.auto_open = AutoOpen::Stay);
        assert_eq!(app.overlay.view().closing, None);
    }

    #[test]
    fn an_old_map_gets_space_for_the_question_below_it() {
        let mut app = App::in_match(|settings| settings.auto_open = AutoOpen::Stay);
        assert_eq!(app.overlay.view().caption, 0.0);
        app.miss_map();
        assert!(app.overlay.view().caption > 0.0);
        app.choose("coal-tower");
        assert_eq!(app.overlay.view().caption, 0.0);
    }

    #[test]
    fn a_missed_title_marks_the_last_map() {
        let mut app = App::in_match(|_| ());
        app.miss_map();
        assert_eq!(app.chosen(), (some("coal-tower"), true));
        // The match details tell at once that it is the right one after all.
        assert_eq!(app.see(Spot::Details, "coal-tower"), Sighting::Known);
        assert_eq!(app.chosen(), (some("coal-tower"), false));
        // The player may know better.
        app.miss_map();
        app.choose("dead-sands");
        assert_eq!(app.chosen(), (some("dead-sands"), false));
        app.miss_map();
        app.wait(60_000);
        app.read_title("the-game");
        assert_eq!(app.chosen(), (some("the-game"), false));
    }

    #[test]
    fn the_details_correct_a_wrong_map() {
        let mut app = App::in_match(|_| ());
        app.wait(20_000);
        assert_eq!(app.see(Spot::Details, "dead-sands"), Sighting::Unsure);
        assert_eq!(app.chosen().0, some("coal-tower"));
        app.wait(300);
        assert_eq!(app.see(Spot::Details, "dead-sands"), Sighting::New);
        assert_eq!(app.chosen(), (some("dead-sands"), false));
        assert_eq!(app.show(), Show::Map);
    }

    #[test]
    fn the_end_of_a_match_takes_its_map_away() {
        let mut app = App::in_match(|s| s.auto_open = AutoOpen::Stay);
        app.wait(20_000);
        assert_eq!(app.show(), Show::Map);
        app.end_match();
        assert_eq!(app.chosen(), (None, false));
        app.wait(200);
        assert_eq!(app.map, None);
        // The next match may well be on the same map.
        app.read_title("coal-tower");
        assert_eq!(app.show(), Show::Map);
    }

    #[test]
    fn a_map_chosen_between_matches_is_for_the_next_one() {
        let mut app = App::in_match(|_| ());
        app.end_match();
        app.choose("dead-sands");
        app.miss_map();
        assert_eq!(app.chosen(), (some("dead-sands"), false));
    }

    #[test]
    fn a_map_that_was_only_seen_in_the_details_gets_old_too() {
        let mut app = App::new(|_| ());
        app.choose("dead-sands");
        app.miss_map();
        assert_eq!(app.see(Spot::Details, "dead-sands"), Sighting::Known);
        // The player leaves, and the end of the match goes unnoticed.
        app.miss_map();
        assert_eq!(app.chosen(), (some("dead-sands"), true));
    }

    #[test]
    fn only_real_maps_can_be_chosen() {
        let mut app = App::new(|_| ());
        app.choose("nope");
        assert_eq!(app.chosen(), (None, false));
        app.choose("coal-tower");
        let actions = app.overlay.choose_map(None);
        assert_eq!(actions, [Action::Redraw]);
        assert_eq!(app.chosen(), (None, false));
    }

    #[test]
    fn new_settings_only_change_what_is_new() {
        let old = Settings::default();
        let mut overlay: Overlay<()> = Overlay::new(old.clone(), true);
        let larger = Settings {
            size: 60,
            ..old.clone()
        };
        assert!(!overlay.has_new_keys(&larger));
        assert_eq!(overlay.take_settings(larger.clone()), [Action::Redraw]);
        assert_eq!(overlay.view().settings, larger);
        assert!(overlay.view().settings_key_taken);

        let german = Settings {
            language: Language::De,
            ..old.clone()
        };
        let translate = Action::TranslateMenu(Language::De);
        assert_eq!(overlay.take_settings(german), [translate, Action::Redraw]);

        let f8 = Chord::new("F8", "F8", Mods::default());
        for other in [
            Settings {
                map_key: f8.clone(),
                ..old.clone()
            },
            Settings {
                settings_key: f8.clone(),
                ..old.clone()
            },
        ] {
            let mut overlay: Overlay<()> = Overlay::new(old.clone(), true);
            assert!(overlay.has_new_keys(&other));
            overlay.take_settings(other);
            assert!(!overlay.view().settings_key_taken);
        }
    }

    #[test]
    fn tells_when_windows_cannot_read_the_language() {
        let cannot_read = |language, latin, cyrillic| {
            let settings = Settings {
                language,
                ..Settings::default()
            };
            let mut overlay: Overlay<()> = Overlay::new(settings, false);
            overlay.set_readable(Readable { latin, cyrillic });
            overlay.view().cannot_read
        };
        assert!(cannot_read(Language::Ru, true, false));
        assert!(!cannot_read(Language::Ru, false, true));
        for language in [Language::En, Language::De] {
            assert!(cannot_read(language, false, true));
            assert!(!cannot_read(language, true, false));
        }
    }

    #[test]
    fn the_map_glides_unless_its_size_changes() {
        let place = |overlay: &mut Overlay<()>, position, size| {
            overlay.take_settings(Settings {
                position,
                size,
                ..Settings::default()
            });
            match overlay.lay_out(Some(SCREEN)) {
                Some(Action::MoveMap(way)) => way,
                other => panic!("{other:?}"),
            }
        };
        let mut overlay = Overlay::new(Settings::default(), false);
        overlay.open_settings(None);
        let first = place(&mut overlay, Position::TopRight, 40);
        assert!(!first.glides(), "it wasn't on screen before");
        let right = overlay.step(first, 1.0).unwrap();
        assert_eq!(overlay.step(first, 1.0), None, "there already");
        assert_eq!(overlay.lay_out(Some(SCREEN)), None, "nothing new");

        let second = place(&mut overlay, Position::Right, 40);
        assert!(second.glides());
        let middle = overlay.step(second, 0.5).unwrap();
        assert!(middle.y > right.y);
        // A new place on the way there: it goes on from where it is.
        let third = place(&mut overlay, Position::BottomRight, 40);
        assert_eq!(overlay.step(second, 1.0), None);
        assert_eq!(overlay.step(third, 0.0), None);
        assert!(overlay.step(third, 1.0).unwrap().y > middle.y);

        assert!(!place(&mut overlay, Position::BottomRight, 50).glides());
    }

    #[test]
    fn without_a_screen_the_map_is_hidden() {
        let mut overlay: Overlay<()> = Overlay::new(Settings::default(), false);
        overlay.open_settings(None);
        assert_eq!(overlay.lay_out(None), None);
        assert!(overlay.lay_out(Some(SCREEN)).is_some());
        let closing = overlay.lay_out(None);
        assert!(matches!(closing, Some(Action::Wait(MAP_CLOSING, _))));
    }
}
