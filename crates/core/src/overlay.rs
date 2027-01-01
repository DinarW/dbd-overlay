//! Decides what the overlay does. Everything that happens comes in here: keys,
//! what was read from the screen, what the player does in the settings, and time
//! that has passed. What to do about it goes out as actions, which the app
//! carries out in their order.

use crate::{
    countdowns::{Countdowns, OVER},
    crosshair::Crosshair,
    layout::{glide, place_drawer, place_map, MapPlace, Rect, DRAWER_CLOSING, MAP_CLOSING},
    maps,
    reader::{Readable, Sighting, Sightings, Spot},
    settings::{Language, Settings},
    streaks::{Change, Outcome, Streaks, Tally},
    timers::{
        free_place, place_timers, FreePlace, PerkTimer, Surroundings, TimerPlace, TimersPlace,
    },
    visible::{Announcement, Closing, Show, Visible},
    widgets::{place_widgets, Widget, WidgetKind, WidgetsPlace},
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

/// Width of the settings drawer before screen scaling.
const DRAWER_WIDTH: f64 = 500.0;
/// Windows can tell the new scale of a screen a moment after its new size.
const SCREEN_SETTLING: Duration = Duration::from_millis(500);

/// The window that the player is using. The app decides what `W` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active<W> {
    pub window: W,
    pub is_game: bool,
    /// A point on the screen that the window is on.
    pub center: Option<(i32, i32)>,
    /// Where its picture is on the screen, without borders.
    pub picture: Option<Rect>,
}

/// A window over the game that never takes the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Map,
    Timers,
    Crosshair,
    Widgets,
}

impl Pane {
    pub const ALL: [Self; 4] = [Self::Map, Self::Timers, Self::Crosshair, Self::Widgets];
}

/// Something for the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action<W> {
    /// Call `Overlay::lay_out`, and let all windows draw what `view` returns.
    Redraw,
    Move(Move),
    Hide(Pane),
    /// Show the settings, so that the player can type there.
    ShowSettings,
    /// Fit the settings to the screen again, without giving them the focus.
    MoveSettings,
    HideSettings,
    /// Listen for the keys again, in case the player was choosing a new one.
    ResumeKeys,
    /// Give this window the focus.
    Activate(W),
    TranslateMenu(Language),
    /// Keep what `streaks` returns for the next start.
    SaveStreaks,
    /// Call `Overlay::time_is_up` after this time.
    Wait(Duration, Timer),
}

/// What the overlay is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timer {
    /// An announcement was on screen for long enough.
    Announced(Announcement),
    /// The closing animation of a pane is over. Has the value of `Place::moves`.
    PaneClosed(Pane, u32),
    /// The settings' closing animation is over.
    SettingsClosed,
    /// The windows can be placed on a screen with a new size.
    ScreenChanged,
    /// The time of a perk timer is over. Has the round of its countdown.
    CountdownOver(u32),
    /// It has shown that for long enough.
    CountdownGone(u32),
}

/// The way of a pane to a new place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub pane: Pane,
    from: Rect,
    to: Rect,
    /// The value of `Place::moves`.
    number: u32,
}

impl Move {
    /// Whether the window glides. Otherwise it is at its new place at once.
    pub fn glides(self) -> bool {
        self.from != self.to
    }
}

/// Where a pane is and where it should be.
#[derive(Default)]
struct Place {
    /// The window's page has loaded. A window that opens before stays empty
    /// until it gets another size.
    loaded: bool,
    /// Where the window should be, or `None` when it should be hidden.
    target: Option<Rect>,
    /// Where the window is, or `None` once it is hidden.
    window: Option<Rect>,
    /// Where the window draws something, as long as it is visible.
    drawn: Vec<Rect>,
    /// Counts the changes of `target`, so a new one ends older animations.
    moves: u32,
}

impl Place {
    /// Sets a new target. Returns what to do if it is another one than before.
    fn aim<W>(&mut self, pane: Pane, place: Option<(Rect, Vec<Rect>)>) -> Option<Action<W>> {
        let place = place.filter(|_| self.loaded);
        let target = place.map(|(window, drawn)| {
            self.drawn = drawn;
            window
        });
        if target == self.target {
            return None;
        }
        self.target = target;
        self.moves += 1;
        let number = self.moves;
        let Some(to) = target else {
            return Some(Action::Wait(MAP_CLOSING, Timer::PaneClosed(pane, number)));
        };
        // The window can only glide if nothing but its place changes. The
        // crosshair has to be where the player puts it at once.
        let glides = |from: &Rect| {
            pane != Pane::Crosshair && (from.width, from.height) == (to.width, to.height)
        };
        let from = self.window.filter(glides).unwrap_or(to);
        Some(Action::Move(Move {
            pane,
            from,
            to,
            number,
        }))
    }
}

/// A timer on the screen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShownTimer {
    /// Its place in the settings.
    pub timer: usize,
    #[serde(flatten)]
    pub settings: PerkTimer,
    /// Its left upper corner, as shares of the window's width and height.
    pub x: f64,
    pub y: f64,
    /// One percent of its size on the screen, as a share of the window height.
    pub unit: f64,
    /// Another number means that the time starts again. `None` while the timer
    /// only shows the player what it will look like.
    pub round: Option<u32>,
    /// The time that was left when the round started.
    pub millis: u64,
    pub over: bool,
}

/// The crosshair on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ShownCrosshair {
    #[serde(flatten)]
    pub look: Crosshair,
    pub unit: f64,
}

/// A widget on the screen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShownWidget {
    pub kind: WidgetKind,
    #[serde(flatten)]
    pub settings: Widget,
    /// Its left upper corner, as shares of the window's width and height.
    pub x: f64,
    pub y: f64,
    /// One percent of its size on the screen, as a share of the window height.
    pub unit: f64,
}

/// What the windows draw.
#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub show: Show,
    pub unit: f64,
    pub caption: f64,
    pub settings_open: bool,
    pub settings: Settings,
    pub map: Option<String>,
    pub map_is_old: bool,
    /// The maps that have a picture of the player. Another number means that it
    /// is another picture.
    pub pictures: BTreeMap<String, u32>,
    /// Set while the map closes by itself.
    pub closing: Option<Closing>,
    pub settings_key_taken: bool,
    /// Windows lacks text recognition for the chosen language.
    pub cannot_read: bool,
    pub timers: Vec<ShownTimer>,
    /// Where all timers of the settings are when the settings are closed. Only
    /// filled in while they are open.
    pub timer_places: Vec<FreePlace>,
    pub crosshair: Option<ShownCrosshair>,
    pub widgets: Vec<ShownWidget>,
    /// Like `timer_places`, for the widgets that are switched on.
    pub widget_places: BTreeMap<WidgetKind, FreePlace>,
    pub streaks: Streaks,
    /// The last match that was counted can be taken back.
    pub can_undo: bool,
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
    /// See `View`.
    pictures: BTreeMap<String, u32>,
    /// Counts the pictures that came since the start.
    new_pictures: u32,
    sightings: Sightings,
    readable: Readable,
    visible: Visible,
    /// Where the next match shows the name of its map.
    title_area: Option<Rect>,
    map_place: Place,
    /// One percent of the screen height, as a share of the map window's height.
    map_unit: f64,
    /// Height of the space for the map's name, as a share of the same height.
    map_caption: f64,
    countdowns: Countdowns,
    timers_place: Place,
    /// Where the timers are, unless there are none.
    timers_layout: Option<TimersPlace>,
    /// See `View`.
    timer_places: Vec<FreePlace>,
    /// The player wants to see the crosshair in this match.
    aiming: bool,
    crosshair_place: Place,
    crosshair: Option<ShownCrosshair>,
    /// Where the game's picture is, if the player used the overlay in the game
    /// since the screen changed.
    game: Option<Rect>,
    tally: Tally,
    widgets_place: Place,
    /// Where the widgets are, unless there are none.
    widgets_layout: Option<WidgetsPlace>,
    /// See `View`.
    widget_places: BTreeMap<WidgetKind, FreePlace>,
    /// The game is the active window. Doesn't change while the settings are
    /// open, because they give the focus back when they close.
    game_is_active: bool,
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
            pictures: BTreeMap::new(),
            new_pictures: 0,
            sightings: Sightings::default(),
            readable: Readable::default(),
            visible: Visible::default(),
            title_area: None,
            map_place: Place::default(),
            map_unit: 0.0,
            map_caption: 0.0,
            countdowns: Countdowns::default(),
            timers_place: Place::default(),
            timers_layout: None,
            timer_places: vec![],
            aiming: false,
            crosshair_place: Place::default(),
            crosshair: None,
            game: None,
            tally: Tally::default(),
            widgets_place: Place::default(),
            widgets_layout: None,
            widget_places: BTreeMap::new(),
            game_is_active: false,
            settings_key_taken,
            screen_point: None,
            previous: None,
        }
    }

    pub fn set_readable(&mut self, readable: Readable) {
        self.readable = readable;
    }

    /// The maps that have a picture of the player at the start.
    pub fn set_pictures(&mut self, maps: Vec<String>) {
        self.pictures = maps.into_iter().map(|map| (map, 0)).collect();
    }

    /// The streaks from the last time.
    pub fn set_streaks(&mut self, streaks: Streaks) {
        self.tally = Tally::new(streaks);
    }

    pub fn streaks(&self) -> &Streaks {
        self.tally.streaks()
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
            pictures: self.pictures.clone(),
            closing: self.visible.closing(),
            settings_key_taken: self.settings_key_taken,
            cannot_read: match self.settings.language {
                Language::Ru => !self.readable.cyrillic,
                Language::En | Language::De | Language::Pt | Language::Es | Language::Pl => {
                    !self.readable.latin
                }
            },
            timers: self.shown_timers(),
            timer_places: self.timer_places.clone(),
            crosshair: self.crosshair,
            widgets: self.shown_widgets(),
            widget_places: self.widget_places.clone(),
            streaks: self.streaks().clone(),
            can_undo: self.tally.can_undo(),
        }
    }

    /// The places in the settings of the timers on the screen. That are the
    /// running ones, and beside the settings all of them, so the player sees
    /// what they look like.
    fn shown(&self) -> Vec<usize> {
        if self.visible.settings() {
            return (0..self.settings.timers.len()).collect();
        }
        self.countdowns.running().iter().map(|c| c.timer).collect()
    }

    fn shown_timers(&self) -> Vec<ShownTimer> {
        let Some(TimersPlace { window, timers }) = &self.timers_layout else {
            return vec![];
        };
        let share = |part: i32, whole: i32| f64::from(part) / f64::from(whole);
        let show = |place: &TimerPlace| {
            let settings = self.settings.timers.get(place.timer)?.clone();
            let mut running = self.countdowns.running().iter();
            let countdown = running.find(|c| c.timer == place.timer);
            let left = countdown.map_or(settings.time(), |c| c.left);
            Some(ShownTimer {
                timer: place.timer,
                settings,
                x: share(place.drawn.x - window.x, window.width),
                y: share(place.drawn.y - window.y, window.height),
                unit: place.unit / f64::from(window.height),
                round: countdown.map(|c| c.round),
                millis: left.as_millis() as u64,
                over: countdown.is_some_and(|c| c.over),
            })
        };
        timers.iter().filter_map(show).collect()
    }

    fn shown_widgets(&self) -> Vec<ShownWidget> {
        let Some(WidgetsPlace { window, widgets }) = &self.widgets_layout else {
            return vec![];
        };
        let share = |part: i32, whole: i32| f64::from(part) / f64::from(whole);
        let show = widgets.iter().map(|place| ShownWidget {
            kind: place.kind,
            settings: self.settings.widgets.get(place.kind).clone(),
            x: share(place.drawn.x - window.x, window.width),
            y: share(place.drawn.y - window.y, window.height),
            unit: place.unit / f64::from(window.height),
        });
        show.collect()
    }

    /// Tells which window the player is using. The widgets are only there while
    /// that is the game, so they don't cover other programs.
    pub fn see_active(&mut self, active: Option<Active<W>>) -> Vec<Action<W>> {
        if self.visible.settings() {
            return vec![];
        }
        let game = active.filter(|active| active.is_game);
        let was_active = std::mem::replace(&mut self.game_is_active, game.is_some());
        if !self.settings.widgets.any() {
            return vec![];
        }
        let center = game.and_then(|game| game.center);
        let moved = center.is_some() && center != self.screen_point;
        if moved {
            self.screen_point = center;
        }
        let changed = moved || was_active != self.game_is_active;
        changed.then_some(Action::Redraw).into_iter().collect()
    }

    /// The player says how a match went.
    pub fn press_match_key(
        &mut self,
        outcome: Outcome,
        active: Option<Active<W>>,
        now: Instant,
    ) -> Vec<Action<W>> {
        let widgets = &self.settings.widgets;
        // Without a widget, the player wouldn't notice that something changed.
        if !widgets.any() || self.visible.settings() || !self.is_for_us(active.as_ref()) {
            return vec![];
        }
        if !self.tally.press(outcome, widgets.run.shown, now) {
            return vec![];
        }
        vec![Action::Redraw, Action::SaveStreaks]
    }

    pub fn change_streaks(&mut self, change: Change) -> Vec<Action<W>> {
        self.tally.change(change, self.settings.widgets.run.shown);
        vec![Action::Redraw]
    }

    /// Whether the keys of the map, timers, crosshair and streaks do
    /// something in this window.
    fn is_for_us(&self, active: Option<&Active<W>>) -> bool {
        !self.settings.only_in_game || active.is_some_and(|active| active.is_game)
    }

    /// Starts a timer of the settings, starts it again, makes it shorter, or
    /// stops it.
    pub fn press_timer_key(
        &mut self,
        timer: usize,
        active: Option<Active<W>>,
        now: Instant,
    ) -> Vec<Action<W>> {
        let Some(settings) = self.settings.timers.get(timer) else {
            return vec![];
        };
        let (time, shortened_by) = (settings.time(), settings.effect.shortened_by());
        // The key may be typed in the settings, as part of a name.
        if self.visible.settings() || !self.is_for_us(active.as_ref()) {
            return vec![];
        }
        self.screen_point = active.and_then(|active| active.center);
        let started = self.countdowns.press(timer, time, shortened_by, now);
        let started = started.map(|c| Action::Wait(c.left, Timer::CountdownOver(c.round)));
        [Action::Redraw].into_iter().chain(started).collect()
    }

    /// Shows or hides the crosshair of the chosen killer.
    pub fn press_crosshair_key(&mut self, active: Option<Active<W>>) -> Vec<Action<W>> {
        // The settings show it anyway, and the key may be typed there.
        if self.visible.settings() || self.settings.killer.is_none() {
            return vec![];
        }
        // Hiding always works, so it can't get stuck on the desktop.
        if !self.aiming && !self.is_for_us(active.as_ref()) {
            return vec![];
        }
        self.aiming = !self.aiming;
        self.find_game(active.as_ref());
        self.screen_point = active.and_then(|active| active.center);
        vec![Action::Redraw]
    }

    /// The game's picture doesn't fill the screen if the game is in a window.
    fn find_game(&mut self, active: Option<&Active<W>>) {
        let game = active.filter(|active| active.is_game);
        self.game = game.and_then(|game| game.picture);
    }

    pub fn press_map_key(&mut self, active: Option<Active<W>>) -> Vec<Action<W>> {
        let may_open = self.is_for_us(active.as_ref());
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
            self.find_game(active.as_ref());
            self.game_is_active = active.as_ref().is_some_and(|active| active.is_game);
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

    /// A screen has another size now. That also happens when a fullscreen game
    /// with a lower resolution loses the focus or gets it back.
    pub fn screen_changed(&mut self) -> Vec<Action<W>> {
        // Windows can tell this in the middle of placing a window for the old
        // size, which would then win. So nothing is placed before that is done.
        vec![
            Action::Wait(Duration::ZERO, Timer::ScreenChanged),
            Action::Wait(SCREEN_SETTLING, Timer::ScreenChanged),
        ]
    }

    fn fit_screen(&mut self) -> Vec<Action<W>> {
        // It was measured on the screen as it was before.
        self.game = None;
        let places = [
            &mut self.map_place,
            &mut self.timers_place,
            &mut self.crosshair_place,
            &mut self.widgets_place,
        ];
        for place in places {
            // Windows may have changed the window, so it is placed again even if
            // it belongs where it was.
            if place.target.take().is_some() {
                place.window = None;
            }
        }
        let settings = self.visible.settings().then_some(Action::MoveSettings);
        [Action::Redraw].into_iter().chain(settings).collect()
    }

    /// Whether these settings have other keys than now. The app has to listen
    /// for those before `take_settings`.
    pub fn has_new_keys(&self, settings: &Settings) -> bool {
        self.settings.bindings() != settings.bindings()
    }

    pub fn take_settings(&mut self, settings: Settings) -> Vec<Action<W>> {
        // The app could listen for the new keys, so they aren't taken.
        self.settings_key_taken &= !self.has_new_keys(&settings);
        let language = settings.language;
        let translate = language != self.settings.language;
        let (old, new) = (&self.settings.timers, &settings.timers);
        let same = |(old, new): (&PerkTimer, &PerkTimer)| old.counts_like(new);
        if old.len() != new.len() || !old.iter().zip(new).all(same) {
            // A running timer could be another one by now.
            self.countdowns.clear();
        }
        self.aiming &= settings.killer.is_some();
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

    /// The player gave a map a new picture.
    pub fn take_picture(&mut self, map: String) -> Vec<Action<W>> {
        self.new_pictures += 1;
        self.pictures.insert(map, self.new_pictures);
        vec![Action::Redraw]
    }

    /// The player wants the drawing of a map back.
    pub fn drop_picture(&mut self, map: &str) -> Vec<Action<W>> {
        self.pictures.remove(map);
        vec![Action::Redraw]
    }

    /// Whether to look for something in this part of the screen now.
    pub fn wants_reading(&mut self, spot: Spot, area: Rect) -> bool {
        if spot == Spot::Title {
            self.title_area = Some(area);
        }
        // These would cover the name, or be read themselves.
        let panes = [
            &self.map_place,
            &self.timers_place,
            &self.crosshair_place,
            &self.widgets_place,
        ];
        let mut drawn = panes.into_iter().flat_map(|pane| &pane.drawn);
        self.settings.read_screen && !drawn.any(|drawn| drawn.overlaps(area))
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

    /// The match is over. Its map and timers would be wrong in the next
    /// one, and there is nothing to aim at.
    pub fn end_match(&mut self) -> Vec<Action<W>> {
        self.map = None;
        self.map_is_old = false;
        self.in_match = false;
        self.sightings = Sightings::default();
        self.visible.match_over();
        self.countdowns.clear();
        self.aiming = false;
        vec![Action::Redraw]
    }

    pub fn time_is_up(&mut self, timer: Timer) -> Vec<Action<W>> {
        match timer {
            Timer::Announced(announcement) => {
                let hides_title = self.hides_title();
                self.visible.end(announcement, hides_title);
                vec![Action::Redraw]
            }
            Timer::PaneClosed(pane, number) => {
                let place = self.place(pane);
                // It may have opened again meanwhile.
                if number != place.moves {
                    return vec![];
                }
                place.window = None;
                place.drawn.clear();
                vec![Action::Hide(pane)]
            }
            Timer::SettingsClosed if self.visible.settings() => vec![],
            Timer::SettingsClosed => vec![Action::HideSettings],
            Timer::ScreenChanged => self.fit_screen(),
            Timer::CountdownOver(round) => {
                if !self.countdowns.end(round) {
                    return vec![];
                }
                vec![
                    Action::Redraw,
                    Action::Wait(OVER, Timer::CountdownGone(round)),
                ]
            }
            Timer::CountdownGone(round) => {
                self.countdowns.remove(round);
                vec![Action::Redraw]
            }
        }
    }

    /// The window of a pane can open from now on.
    pub fn pane_loaded(&mut self, pane: Pane) -> Vec<Action<W>> {
        self.place(pane).loaded = true;
        vec![Action::Redraw]
    }

    fn place(&mut self, pane: Pane) -> &mut Place {
        match pane {
            Pane::Map => &mut self.map_place,
            Pane::Timers => &mut self.timers_place,
            Pane::Crosshair => &mut self.crosshair_place,
            Pane::Widgets => &mut self.widgets_place,
        }
    }

    /// Finds the places of all panes on a screen, which has these bounds and this
    /// scale. Returns what to do about those that are new.
    pub fn lay_out(&mut self, screen: Option<(Rect, f64)>) -> Vec<Action<W>> {
        let (settings, shown) = (self.visible.settings(), self.shown());
        self.timer_places = match screen {
            Some((screen, _)) if settings => {
                let (_, timers) = self.places(screen, 0, &shown);
                let timers = timers.into_iter().flat_map(|timers| timers.timers);
                timers.map(|t| free_place(screen, t.drawn)).collect()
            }
            _ => vec![],
        };
        let places = screen.map(|(screen, scale)| {
            let taken = if settings {
                drawer(screen, scale).width
            } else {
                0
            };
            self.places(screen, taken, &shown)
        });
        let (map, timers) = match places {
            Some((map, timers)) => (Some(map), timers),
            None => (None, None),
        };
        let map = map.filter(|_| self.visible.show() != Show::Nothing);
        if let Some(map) = map {
            self.map_unit = map.unit;
            self.map_caption = map.caption;
        }
        self.timers_layout = timers.filter(|timers| !timers.timers.is_empty());
        let timers = self.timers_layout.as_ref().map(|layout| {
            let drawn = layout.timers.iter().map(|timer| timer.drawn);
            (layout.window, drawn.collect())
        });
        let map = map.map(|map| (map.window, vec![map.drawn]));
        let map = self.map_place.aim(Pane::Map, map);
        let timers = self.timers_place.aim(Pane::Timers, timers);
        let crosshair = self.place_crosshair(screen.map(|(screen, _)| screen));
        let crosshair = self.crosshair_place.aim(Pane::Crosshair, crosshair);
        let widgets = self.lay_out_widgets(screen);
        let panes = map.into_iter().chain(timers);
        panes.chain(crosshair).chain(widgets).collect()
    }

    /// Beside the settings the crosshair is visible too, so the player sees what
    /// it looks like and can move it to where something hit.
    fn place_crosshair(&mut self, screen: Option<Rect>) -> Option<(Rect, Vec<Rect>)> {
        let wanted = self.aiming || self.visible.settings();
        let look = self.settings.crosshair().filter(|_| wanted);
        let place = look.zip(screen).map(|(look, screen)| {
            let game = self.game.filter(|game| game.overlaps(screen));
            (look, look.place(game.unwrap_or(screen)))
        });
        self.crosshair = place.map(|(look, place)| ShownCrosshair {
            look,
            unit: place.unit / f64::from(place.window.height),
        });
        place.map(|(_, place)| (place.window, vec![place.drawn]))
    }

    fn lay_out_widgets(&mut self, screen: Option<(Rect, f64)>) -> Option<Action<W>> {
        let settings = self.visible.settings();
        let screen = screen.filter(|_| settings || self.game_is_active);
        let taken = screen
            .filter(|_| settings)
            .map(|(screen, scale)| drawer(screen, scale).width);
        let place = |taken: i32| {
            let (screen, _) = screen?;
            let read = Spot::ALL.map(|spot| spot.area(screen));
            let read = &read[..if self.settings.read_screen {
                read.len()
            } else {
                0
            }];
            place_widgets(screen, read, taken, &self.settings.widgets)
        };
        let layout = place(taken.unwrap_or(0));
        let later = taken.and_then(|_| place(0));
        self.widget_places = match (screen, later) {
            (Some((screen, _)), Some(later)) => {
                let widgets = later.widgets.iter();
                let places = widgets.map(|place| (place.kind, free_place(screen, place.drawn)));
                places.collect()
            }
            _ => BTreeMap::new(),
        };
        let target = layout.as_ref().map(|layout| {
            let drawn = layout.widgets.iter().map(|widget| widget.drawn);
            (layout.window, drawn.collect())
        });
        self.widgets_layout = layout;
        self.widgets_place.aim(Pane::Widgets, target)
    }

    /// Where the map goes, whether it is visible or not, and where the timers go.
    /// `taken` is the width that the settings cover, and `shown` are the timers
    /// that are visible.
    fn places(&self, screen: Rect, taken: i32, shown: &[usize]) -> (MapPlace, Option<TimersPlace>) {
        let settings = &self.settings;
        let (size, position) = (settings.size, settings.position);
        // The question whether the map is old stands beside its name.
        let named = settings.show_name || (self.map.is_some() && self.map_is_old);
        let map = place_map(screen, size, position, named, taken);
        let read = Spot::ALL.map(|spot| spot.area(screen));
        let around = Surroundings {
            screen,
            map: map.drawn,
            position,
            read: &read,
            taken,
            seconds: settings.timer_seconds,
        };
        (map, place_timers(around, &settings.timers, shown))
    }

    /// The next place of a pane. `done` runs from 0 to 1. Returns `None` if its
    /// window is there already, or should be somewhere else by now.
    pub fn step(&mut self, way: Move, done: f64) -> Option<Rect> {
        let next = glide(way.from, way.to, done);
        let place = self.place(way.pane);
        if place.moves != way.number || place.window == Some(next) {
            return None;
        }
        place.window = Some(next);
        place.window
    }

    /// Whether the map is where the next match shows the name of its map.
    fn hides_title(&self) -> bool {
        let mut drawn = self.map_place.drawn.iter();
        self.title_area
            .is_some_and(|title| drawn.any(|map| map.overlaps(title)))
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
        crosshair::Killer,
        keys::{Chord, Mods},
        layout::Position,
        timers::Effect,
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
        picture: Some(SCREEN.0),
    };
    const BROWSER: Active<&str> = Active {
        window: "browser",
        is_game: false,
        center: Some((-500, 300)),
        picture: None,
    };

    /// Carries out the actions as the app does, but only notes what happens to
    /// the windows. Time passes when `wait` is called.
    struct App {
        overlay: Overlay<&'static str>,
        now: Instant,
        timers: Vec<(Instant, Timer)>,
        /// Where these windows are, if they are on screen.
        map: Option<Rect>,
        timer_window: Option<Rect>,
        crosshair: Option<Rect>,
        widget_window: Option<Rect>,
        settings: Option<Rect>,
        focus: &'static str,
        screen: (Rect, f64),
        /// The streaks in the file.
        saved: Streaks,
    }

    impl App {
        fn new(change: impl FnOnce(&mut Settings)) -> Self {
            let mut app = Self::loading(change);
            for pane in Pane::ALL {
                app.load(pane);
            }
            app
        }

        /// An app that has just started, so its pages are still loading.
        fn loading(change: impl FnOnce(&mut Settings)) -> Self {
            let mut settings = Settings::default();
            change(&mut settings);
            Self {
                overlay: Overlay::new(settings, false),
                now: Instant::now(),
                timers: vec![],
                map: None,
                timer_window: None,
                crosshair: None,
                widget_window: None,
                settings: None,
                focus: GAME.window,
                screen: SCREEN,
                saved: Streaks::default(),
            }
        }

        /// An app whose map was just read from the title.
        fn in_match(change: impl FnOnce(&mut Settings)) -> Self {
            let mut app = Self::new(change);
            app.read_title("coal-tower");
            app
        }

        fn load(&mut self, pane: Pane) {
            let actions = self.overlay.pane_loaded(pane);
            self.act(actions);
        }

        fn act(&mut self, actions: Vec<Action<&'static str>>) {
            for action in actions {
                match action {
                    Action::Redraw => {
                        let actions = self.overlay.lay_out(Some(self.screen));
                        self.act(actions);
                    }
                    Action::Move(way) => {
                        if let Some(place) = self.overlay.step(way, 1.0) {
                            *self.window(way.pane) = Some(place);
                        }
                    }
                    Action::Hide(pane) => *self.window(pane) = None,
                    Action::ShowSettings => {
                        self.settings = Some(drawer(self.screen.0, self.screen.1));
                        self.focus = "settings";
                    }
                    Action::MoveSettings => {
                        self.settings = Some(drawer(self.screen.0, self.screen.1));
                    }
                    Action::HideSettings => self.settings = None,
                    Action::Activate(window) => self.focus = window,
                    Action::Wait(time, timer) => self.timers.push((self.now + time, timer)),
                    Action::SaveStreaks => self.saved = self.overlay.streaks().clone(),
                    Action::ResumeKeys | Action::TranslateMenu(_) => {}
                }
            }
        }

        fn window(&mut self, pane: Pane) -> &mut Option<Rect> {
            match pane {
                Pane::Map => &mut self.map,
                Pane::Timers => &mut self.timer_window,
                Pane::Crosshair => &mut self.crosshair,
                Pane::Widgets => &mut self.widget_window,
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

        /// Windows tells the size of a changed screen first, then its scale.
        fn change_screen(&mut self, width: i32, height: i32, scale: f64) {
            let bounds = Rect {
                width,
                height,
                ..SCREEN.0
            };
            self.screen.0 = bounds;
            let actions = self.overlay.screen_changed();
            self.act(actions);
            self.screen.1 = scale;
        }

        fn press_map_key(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.press_map_key(Some(active));
            self.act(actions);
        }

        fn press_crosshair_key(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.press_crosshair_key(Some(active));
            self.act(actions);
        }

        /// The middle of the crosshair on the screen.
        fn aim(&self) -> Option<(i32, i32)> {
            let window = self.crosshair?;
            Some((window.x + window.width / 2, window.y + window.height / 2))
        }

        fn press_timer_key(&mut self, timer: usize, active: Active<&'static str>) {
            let actions = self.overlay.press_timer_key(timer, Some(active), self.now);
            self.act(actions);
        }

        fn press_match_key(&mut self, outcome: Outcome, active: Active<&'static str>) {
            let actions = self
                .overlay
                .press_match_key(outcome, Some(active), self.now);
            self.act(actions);
        }

        /// The app tells this about once a second.
        fn see_active(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.see_active(Some(active));
            self.act(actions);
        }

        /// The effects of the timers on the screen, and whether they are over.
        fn timers(&self) -> Vec<(Effect, bool)> {
            let timers = self.overlay.view().timers;
            timers.iter().map(|t| (t.settings.effect, t.over)).collect()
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
    fn the_crosshair_key_shows_and_hides_the_crosshair() {
        let mut app = App::new(|s| s.killer = Some(Killer::Huntress));
        assert_eq!(app.aim(), None);
        app.press_crosshair_key(GAME);
        assert_eq!(app.aim(), Some((960, 540)));
        assert_eq!((app.show(), app.map), (Show::Nothing, None));
        app.press_crosshair_key(GAME);
        assert!(app.overlay.view().crosshair.is_none());
        assert!(app.crosshair.is_some(), "until its animation is over");
        app.wait(200);
        assert_eq!(app.crosshair, None);
        assert_eq!(app.focus, GAME.window, "it never takes the focus");
    }

    #[test]
    fn the_crosshair_key_belongs_to_other_programs_outside_the_game() {
        let mut app = App::new(|s| s.killer = Some(Killer::Artist));
        app.press_crosshair_key(BROWSER);
        assert_eq!(app.aim(), None);
        // It can be hidden anywhere.
        app.press_crosshair_key(GAME);
        app.press_crosshair_key(BROWSER);
        app.wait(200);
        assert_eq!(app.aim(), None);
    }

    #[test]
    fn there_is_no_crosshair_without_a_killer() {
        let mut app = App::new(|_| ());
        app.press_crosshair_key(GAME);
        app.press_settings_key(GAME);
        assert_eq!(app.aim(), None);
        app.press_settings_key(GAME);

        let mut app = App::new(|s| s.killer = Some(Killer::Artist));
        app.press_crosshair_key(GAME);
        let actions = app.overlay.take_settings(Settings::default());
        app.act(actions);
        app.wait(200);
        assert_eq!(app.aim(), None);
        // It doesn't come back by itself with the next killer.
        let settings = Settings {
            killer: Some(Killer::Clown),
            ..Settings::default()
        };
        let actions = app.overlay.take_settings(settings);
        app.act(actions);
        assert_eq!(app.aim(), None);
    }

    #[test]
    fn the_crosshair_goes_away_with_the_match() {
        let mut app = App::in_match(|s| s.killer = Some(Killer::Nemesis));
        app.press_crosshair_key(GAME);
        app.end_match();
        app.wait(200);
        assert_eq!(app.aim(), None);
    }

    #[test]
    fn the_settings_show_the_crosshair_where_it_will_be() {
        let mut app = App::new(|s| s.killer = Some(Killer::Huntress));
        app.press_settings_key(GAME);
        assert_eq!(app.aim(), Some((960, 540)));
        let look = Crosshair {
            y: 100,
            ..Crosshair::of(Killer::Huntress)
        };
        let settings = Settings {
            killer: Some(Killer::Huntress),
            crosshairs: [(Killer::Huntress, look)].into(),
            ..Settings::default()
        };
        let actions = app.overlay.take_settings(settings);
        app.act(actions);
        assert_eq!(app.aim(), Some((960, 648)));
        // Its key may be typed there.
        app.press_crosshair_key(GAME);
        app.press_settings_key(GAME);
        app.wait(300);
        assert_eq!(app.aim(), None);
        app.press_crosshair_key(GAME);
        assert_eq!(app.aim(), Some((960, 648)));
    }

    #[test]
    fn the_crosshair_is_in_the_middle_of_a_game_in_a_window() {
        let picture = Rect {
            x: 100,
            y: 131,
            width: 1280,
            height: 720,
        };
        let game = Active {
            picture: Some(picture),
            ..GAME
        };
        let mut app = App::new(|s| s.killer = Some(Killer::Trickster));
        app.press_crosshair_key(game);
        assert_eq!(app.aim(), Some((740, 491)));
        // Opened from another program, nobody knows where the game is.
        app.press_settings_key(BROWSER);
        assert_eq!(app.aim(), Some((960, 540)));
    }

    #[test]
    fn the_crosshair_stays_in_the_middle_when_the_resolution_changes() {
        let mut app = App::new(|s| s.killer = Some(Killer::Trickster));
        app.change_screen(1280, 720, 1.0);
        app.wait(1_000);
        let picture = Some(app.screen.0);
        app.press_crosshair_key(Active { picture, ..GAME });
        assert_eq!(app.aim(), Some((640, 360)));
        // The settings take the focus, and the desktop gets its own size back.
        app.press_settings_key(Active { picture, ..GAME });
        app.change_screen(1920, 1080, 1.0);
        app.wait(1_000);
        assert_eq!(app.aim(), Some((960, 540)));
        app.press_settings_key(BROWSER);
        app.change_screen(1280, 720, 1.0);
        app.wait(1_000);
        assert_eq!(app.aim(), Some((640, 360)));
    }

    const RECORD: Effect = Effect::OffTheRecord;
    const STRIKE: Effect = Effect::DecisiveStrike;

    #[test]
    fn a_timer_runs_until_its_time_is_over() {
        let mut app = App::new(|_| ());
        app.press_timer_key(0, GAME);
        app.press_timer_key(1, GAME);
        assert_eq!(app.timers(), [(RECORD, false), (STRIKE, false)]);
        assert!(app.timer_window.is_some());
        assert_eq!((app.show(), app.map), (Show::Nothing, None));
        app.wait(40_000);
        assert_eq!(app.timers(), [(RECORD, true), (STRIKE, false)]);
        app.wait(3_000);
        assert_eq!(app.timers(), [(STRIKE, false)]);
        app.wait(20_000);
        assert_eq!(app.timers(), []);
        app.wait(200);
        assert_eq!(app.timer_window, None);
        assert_eq!(app.focus, GAME.window, "timers never take the focus");
    }

    #[test]
    fn a_timer_starts_again_with_its_full_time() {
        let mut app = App::new(|_| ());
        app.press_timer_key(0, GAME);
        app.wait(39_000);
        app.press_timer_key(0, GAME);
        app.wait(39_000);
        assert_eq!(app.timers(), [(RECORD, false)]);
        app.wait(1_000);
        assert_eq!(app.timers(), [(RECORD, true)]);
        // Also while it still shows that it is over.
        app.press_timer_key(0, GAME);
        app.wait(3_000);
        assert_eq!(app.timers(), [(RECORD, false)]);
        // Pressed twice, it stops.
        app.press_timer_key(0, GAME);
        app.wait(200);
        app.press_timer_key(0, GAME);
        assert_eq!(app.timers(), []);
        app.wait(200);
        assert_eq!(app.timer_window, None);
    }

    #[test]
    fn timer_keys_belong_to_other_programs_outside_the_game() {
        let mut app = App::new(|_| ());
        app.press_timer_key(0, BROWSER);
        assert_eq!(app.timers(), []);
        app.press_timer_key(9, GAME);
        assert_eq!(app.timers(), [], "there is no such timer");
        let mut app = App::new(|s| s.only_in_game = false);
        app.press_timer_key(0, BROWSER);
        assert_eq!(app.timers(), [(RECORD, false)]);
        assert_eq!(app.overlay.screen_point(), BROWSER.center);
    }

    #[test]
    fn the_end_of_a_match_stops_its_timers() {
        let mut app = App::in_match(|_| ());
        app.press_timer_key(0, GAME);
        app.end_match();
        assert_eq!(app.timers(), []);
        // The old one doesn't end a new one early.
        app.wait(20_000);
        app.press_timer_key(0, GAME);
        app.wait(39_000);
        assert_eq!(app.timers(), [(RECORD, false)]);
    }

    #[test]
    fn the_settings_show_what_timers_look_like() {
        let mut app = App::new(|_| ());
        app.press_settings_key(GAME);
        assert_eq!(app.timers(), [(RECORD, false), (STRIKE, false)]);
        let rounds = app.overlay.view().timers;
        assert!(rounds.iter().all(|timer| timer.round.is_none()));
        assert!(app.timer_window.is_some());
        // The key may be meant for the name of a timer.
        app.press_timer_key(0, GAME);
        assert!(app.overlay.view().timers[0].round.is_none());
        app.press_settings_key(GAME);
        app.wait(200);
        assert_eq!(app.timer_window, None);

        app.press_timer_key(1, GAME);
        app.press_settings_key(GAME);
        let is_running = |app: &App| {
            let timers = app.overlay.view().timers;
            timers.iter().map(|t| t.round.is_some()).collect::<Vec<_>>()
        };
        assert_eq!(is_running(&app), [false, true], "a running one goes on");
        let mut settings = app.overlay.view().settings;
        settings.timers[1].size = 150;
        let actions = app.overlay.take_settings(settings.clone());
        app.act(actions);
        assert_eq!(is_running(&app), [false, true], "also with a new size");
        settings.timers.remove(0);
        let actions = app.overlay.take_settings(settings);
        app.act(actions);
        let timers = app.overlay.view().timers;
        assert_eq!((timers.len(), timers[0].round), (1, None));
    }

    /// The matches won and lost, on the screen and in the file.
    fn score(app: &App) -> [(u16, u16); 2] {
        let streaks = [app.overlay.streaks(), &app.saved];
        streaks.map(|streaks| (streaks.score.won, streaks.score.lost))
    }

    #[test]
    fn widgets_are_only_over_the_game() {
        let mut app = App::new(|s| s.widgets.streak.shown = true);
        app.see_active(BROWSER);
        assert_eq!(app.widget_window, None);
        app.see_active(GAME);
        let there = app.widget_window;
        assert!(there.is_some());
        assert_eq!((app.map, app.timer_window), (None, None));
        assert_eq!(app.overlay.view().widgets.len(), 1);
        let nothing_new = app.overlay.see_active(Some(GAME));
        assert_eq!(nothing_new, [], "no work every second");
        app.see_active(BROWSER);
        app.wait(200);
        assert_eq!(app.widget_window, None);
        app.see_active(GAME);
        assert_eq!(app.widget_window, there);
        assert_eq!(app.focus, GAME.window);

        let mut without = App::new(|_| ());
        without.see_active(GAME);
        assert_eq!(without.widget_window, None);
        assert_eq!(without.overlay.screen_point(), None);
    }

    #[test]
    fn windows_open_once_their_pages_have_loaded() {
        let mut app = App::loading(|s| {
            s.killer = Some(Killer::Huntress);
            s.widgets.streak.shown = true;
        });
        // The settings open by themselves at the start.
        app.press_settings_key(GAME);
        assert!(app.settings.is_some());
        assert_eq!((app.crosshair, app.widget_window), (None, None));
        app.load(Pane::Widgets);
        assert!(app.widget_window.is_some());
        assert_eq!(app.crosshair, None);
        app.load(Pane::Crosshair);
        assert!(app.crosshair.is_some());
        assert_eq!(app.map, None, "no map was chosen");
    }

    #[test]
    fn widgets_stay_when_the_settings_close() {
        let mut app = App::new(|s| s.widgets.score.shown = true);
        app.see_active(GAME);
        let there = app.widget_window;
        app.press_settings_key(GAME);
        let settings = Active {
            window: "settings",
            is_game: false,
            center: None,
            picture: None,
        };
        app.see_active(settings);
        assert!(app.widget_window.unwrap().x >= 500, "beside the settings");
        let first = Settings::default().widgets.score.place;
        let places = app.overlay.view().widget_places;
        assert_eq!(places[&WidgetKind::Score], first);
        app.press_settings_key(settings);
        app.wait(200);
        assert_eq!(app.widget_window, there);
        assert!(app.overlay.view().widget_places.is_empty());

        // They also show what they look like when there is no game.
        let mut app = App::new(|s| s.widgets.score.shown = true);
        app.press_settings_key(BROWSER);
        assert!(app.widget_window.is_some());
        app.press_settings_key(settings);
        app.wait(200);
        assert_eq!(app.widget_window, None);
    }

    #[test]
    fn a_widget_at_the_bottom_does_not_stop_the_reading() {
        let mut app = App::new(|s| {
            s.widgets.streak.shown = true;
            s.widgets.streak.place = FreePlace { x: 0, y: 1000 };
        });
        app.see_active(GAME);
        for spot in Spot::ALL {
            assert!(app.overlay.wants_reading(spot, spot.area(SCREEN.0)));
        }
        let drawn = app.overlay.widgets_place.drawn[0];
        let mut settings = app.overlay.view().settings;
        settings.read_screen = false;
        let actions = app.overlay.take_settings(settings);
        app.act(actions);
        let now = app.overlay.widgets_place.drawn[0];
        assert!(now.y > drawn.y, "nothing is read there now");
        assert_eq!(now.y + now.height, 1080);
    }

    #[test]
    fn the_match_keys_count_in_the_game() {
        let mut app = App::new(|s| s.widgets.score.shown = true);
        app.press_match_key(Outcome::Won, BROWSER);
        assert_eq!(score(&app), [(0, 0); 2]);
        app.press_match_key(Outcome::Won, GAME);
        assert_eq!(score(&app), [(1, 0); 2]);
        app.press_match_key(Outcome::Won, GAME);
        assert_eq!(score(&app), [(1, 0); 2], "pressed twice");
        app.wait(5_000);
        app.press_match_key(Outcome::Lost, GAME);
        assert_eq!(score(&app), [(0, 1); 2], "it was the wrong key");
        app.press_settings_key(GAME);
        app.wait(60_000);
        app.press_match_key(Outcome::Lost, GAME);
        assert_eq!(score(&app), [(0, 1); 2], "it may be typed there");
        let actions = app.overlay.change_streaks(Change::Undo);
        assert_eq!(actions, [Action::Redraw]);
        assert_eq!(score(&app)[0], (0, 0));

        let mut app = App::new(|_| ());
        app.press_match_key(Outcome::Won, GAME);
        assert_eq!(score(&app), [(0, 0); 2], "nothing would show it");
    }

    #[test]
    fn only_a_shown_run_counts() {
        for shown in [false, true] {
            let mut app = App::new(|s| {
                s.widgets.streak.shown = true;
                s.widgets.run.shown = shown;
            });
            app.overlay.change_streaks(Change::Play("nurse".into()));
            app.press_match_key(Outcome::Won, GAME);
            assert_eq!(app.saved.run.done.len(), usize::from(shown));
            assert_eq!(app.saved.streaks["nurse"].now, 1);
        }
    }

    #[test]
    fn timers_leave_the_map_and_the_title_alone() {
        let title = Spot::Title.area(SCREEN.0);
        let mut app = App::in_match(|s| s.auto_open = AutoOpen::Stay);
        let map = app.map.unwrap();
        app.press_timer_key(0, GAME);
        assert_eq!(app.map, Some(map));
        let drawn = |place: &Place| place.drawn[0];
        let overlay = &app.overlay;
        assert!(!drawn(&overlay.timers_place).overlaps(drawn(&overlay.map_place)));
        assert!(app.overlay.wants_reading(Spot::Title, title));
        // They don't jump when the map closes.
        let timers = app.timer_window;
        app.press_map_key(GAME);
        app.wait(200);
        assert_eq!((app.map, app.timer_window), (None, timers));
    }

    #[test]
    fn a_timer_over_the_title_is_not_read() {
        let title = Spot::Title.area(SCREEN.0);
        let button = Spot::Button.area(SCREEN.0);
        let mut app = App::new(|s| {
            s.timers[0].place = Some(FreePlace { x: 100, y: 900 });
            s.timers[1].place = Some(FreePlace { x: 500, y: 0 });
        });
        app.press_timer_key(1, GAME);
        assert!(app.overlay.wants_reading(Spot::Title, title));
        app.press_timer_key(0, GAME);
        assert!(!app.overlay.wants_reading(Spot::Title, title));
        assert!(app.overlay.wants_reading(Spot::Button, button));
    }

    #[test]
    fn the_settings_know_where_the_timers_will_be() {
        let corner = FreePlace { x: 0, y: 0 };
        let mut app = App::new(|s| s.timers[1].place = Some(corner));
        assert!(app.overlay.view().timer_places.is_empty());
        app.press_settings_key(GAME);
        let view = app.overlay.view();
        assert_eq!(view.timer_places[1], corner);
        assert!(view.timer_places[0].x > 800, "below the map");
        // Beside the settings meanwhile.
        let drawn = &app.overlay.timers_place.drawn;
        assert!(drawn.iter().all(|timer| timer.x >= 500), "{drawn:?}");
    }

    #[test]
    fn blood_fury_gets_shorter_with_every_survivor() {
        let mut app = App::new(|s| s.timers = vec![PerkTimer::new(Effect::BloodFury, None)]);
        app.press_timer_key(0, GAME);
        app.wait(10_000);
        app.press_timer_key(0, GAME);
        assert_eq!(app.overlay.view().timers[0].millis, 28_000);
        app.wait(27_900);
        assert_eq!(app.timers(), [(Effect::BloodFury, false)]);
        app.wait(200);
        assert_eq!(app.timers(), [(Effect::BloodFury, true)]);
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
        assert!(app.settings.is_some());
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
        assert!(app.settings.is_some(), "until their animation is over");
        app.wait(300);
        assert!(app.settings.is_none());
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
    fn everything_fits_a_screen_that_changes_with_the_focus() {
        let mut app = App::in_match(|s| s.auto_open = AutoOpen::Never);
        app.press_map_key(GAME);
        app.change_screen(2560, 1440, 1.0);
        app.wait(1_000);
        let small = app.map;
        assert!(small.is_some());

        // The game gives up its resolution when the settings take the focus.
        app.press_settings_key(GAME);
        app.change_screen(3840, 2160, 1.5);
        app.wait(1_000);
        let settings = app.settings.unwrap();
        assert_eq!((settings.width, settings.height), (750, 2160));
        assert!(app.map.unwrap().x > 2560);
        assert_eq!(app.focus, "settings");

        // It takes it back while the settings slide away.
        app.press_settings_key(GAME);
        app.change_screen(2560, 1440, 1.0);
        assert_eq!(app.focus, GAME.window);
        app.wait(1_000);
        assert_eq!((app.settings, app.map), (None, small));
    }

    #[test]
    fn a_screen_can_change_while_the_settings_open() {
        let mut app = App::new(|_| ());
        app.change_screen(2560, 1440, 1.0);
        app.wait(1_000);
        app.press_settings_key(GAME);
        let old = app.settings;
        app.change_screen(3840, 2160, 1.5);
        // Windows finishes what it was doing before.
        app.settings = old;
        app.wait(100);
        let settings = app.settings.unwrap();
        assert_eq!((settings.width, settings.height), (750, 2160));
    }

    #[test]
    fn a_changed_screen_opens_nothing() {
        let mut app = App::in_match(|_| ());
        app.press_map_key(GAME);
        app.change_screen(2560, 1440, 1.0);
        app.wait(1_000);
        assert_eq!(
            (app.map, app.timer_window, app.settings),
            (None, None, None)
        );
        assert_eq!(app.focus, GAME.window);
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
        assert!(app.settings.is_some());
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
        for language in [Language::En, Language::De, Language::Es] {
            assert!(cannot_read(language, false, true));
            assert!(!cannot_read(language, true, false));
        }
    }

    fn loaded() -> Overlay<()> {
        let mut overlay = Overlay::new(Settings::default(), false);
        for pane in Pane::ALL {
            overlay.pane_loaded(pane);
        }
        overlay
    }

    #[test]
    fn the_map_glides_unless_its_size_changes() {
        let place = |overlay: &mut Overlay<()>, position, size| {
            overlay.take_settings(Settings {
                position,
                size,
                ..Settings::default()
            });
            match overlay.lay_out(Some(SCREEN))[..] {
                [Action::Move(way), ..] if way.pane == Pane::Map => way,
                ref other => panic!("{other:?}"),
            }
        };
        let mut overlay = loaded();
        overlay.open_settings(None);
        let first = place(&mut overlay, Position::TopRight, 40);
        assert!(!first.glides(), "it wasn't on screen before");
        let right = overlay.step(first, 1.0).unwrap();
        assert_eq!(overlay.step(first, 1.0), None, "there already");
        assert_eq!(overlay.lay_out(Some(SCREEN)), [], "nothing new");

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
        let mut overlay = loaded();
        overlay.open_settings(None);
        assert_eq!(overlay.lay_out(None), []);
        assert_eq!(overlay.lay_out(Some(SCREEN)).len(), 2);
        let closing = [Pane::Map, Pane::Timers]
            .map(|pane| Action::Wait(MAP_CLOSING, Timer::PaneClosed(pane, 2)));
        assert_eq!(overlay.lay_out(None), closing);
    }

    #[test]
    fn another_picture_of_a_map_is_drawn_again() {
        let mut overlay: Overlay<()> = Overlay::new(Settings::default(), false);
        overlay.set_pictures(vec!["coal-tower".into()]);
        let mut seen = vec![overlay.view().pictures["coal-tower"]];
        for _ in 0..2 {
            assert_eq!(overlay.drop_picture("coal-tower"), [Action::Redraw]);
            assert!(overlay.view().pictures.is_empty());
            let actions = overlay.take_picture("coal-tower".into());
            assert_eq!(actions, [Action::Redraw]);
            let picture = overlay.view().pictures["coal-tower"];
            assert!(!seen.contains(&picture));
            seen.push(picture);
        }
    }
}
