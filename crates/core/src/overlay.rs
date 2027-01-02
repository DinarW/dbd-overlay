//! Decides what the overlay does. Everything that happens comes in here: keys,
//! what was read from the screen, what the player does in the settings, and time
//! that has passed. What to do about it goes out as actions, which the app
//! carries out in their order.

use crate::{
    countdowns::{Countdowns, OVER},
    crosshair::{Crosshair, Killer},
    duel::{Duel, DuelChange, ShownDuel},
    keys::{DuelKey, ThrowButton},
    layout::{glide, place_map, MapPlace, Rect, MAP_CLOSING, SETTINGS_CLOSING},
    maps,
    pages::{place_page, place_preview, PageState, Preview, WantedPage, MOST_PAGES},
    presets::Presets,
    reader::{Readable, Sighting, Sightings, Spot},
    records::Records,
    reshade::Known,
    settings::{Language, Settings},
    streaks::{Change, Followed, Outcome, Streaks, Tally, WRONG_KEY},
    stream::{self, Area, Panes, Scene},
    timers::{
        free_place, place_timers, FreePlace, PerkTimer, Surroundings, TimerPlace, TimersPlace,
    },
    visible::{Announcement, Closing, Show, Visible},
    widgets::{place_widgets, Attached, Extras, Others, Third, Widget, WidgetKind, WidgetsPlace},
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

/// Windows can tell the new scale of a screen a moment after its new size.
const SCREEN_SETTLING: Duration = Duration::from_millis(500);
/// How long the keys for a match are shown after it. Also in the texts of ui/i18n.js.
pub const REMINDER: Duration = Duration::from_secs(10);
/// The streaks of the other killers go away after this time, in case nothing was seen of
/// the next match.
const LONGEST_REST: Duration = Duration::from_secs(900);
/// A match that is over so soon after the map's name was canceled while it loaded.
/// Nobody wins or loses that fast.
const SHORTEST_MATCH: Duration = Duration::from_secs(120);
/// Players also press the key before the match is over, for example once they escaped.
const JUST_COUNTED: Duration = Duration::from_secs(180);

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
    /// A web page, by its place in the settings.
    Page(usize),
}

impl Pane {
    /// Those that are always there.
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
    /// Call `Overlay::move_throw_button` whenever the player presses or lets go
    /// of one, until this comes with false.
    WatchMouse(bool),
    /// Listen for the keys again, in case the player was choosing a new one.
    ResumeKeys,
    /// Give this window the focus.
    Activate(W),
    TranslateMenu(Language),
    /// Keep what `streaks` returns for the next start.
    SaveStreaks,
    /// The same for `settings`.
    SaveSettings,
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
    /// The player was reminded for long enough. Has the value of
    /// `Overlay::reminders`.
    Reminded(u32),
    /// Nothing was seen for very long. Has the value of `Overlay::rests`.
    Rested(u32),
    /// The last match can't be corrected anymore, so the streak of the next killer
    /// goes on. Has the value of `Overlay::streak_changes`.
    NextStreak(u32),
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

/// A window for a web page.
#[derive(Default)]
struct PagePane {
    place: Place,
    wanted: Option<WantedPage>,
    failed: bool,
    /// See `ShownPage`.
    later: Option<FreePlace>,
    /// Where the settings show it, while they have room for it.
    preview: Option<Preview>,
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
    /// Nothing is drawn while it waits for a throw.
    pub waits: bool,
    /// Set during a throw. Another number means another throw.
    pub throw: Option<u32>,
}

/// A throw that the player holds.
#[derive(Clone, Copy)]
struct Throw {
    number: u32,
    start: Instant,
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

/// A part that is shown between matches. Its place is as in `ShownWidget`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ShownExtra {
    /// The widget that it is next to and looks like.
    pub beside: WidgetKind,
    /// See `Attached`.
    pub right: bool,
    pub x: f64,
    pub y: f64,
    pub unit: f64,
}

/// The list with the streaks of other killers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShownOthers {
    #[serde(flatten)]
    pub place: ShownExtra,
    /// How many of them it shows at once.
    pub rows: usize,
    pub killers: Vec<String>,
}

/// How a web page is doing, for the settings.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ShownPage {
    pub state: PageState,
    /// See `WantedPage`.
    pub is_player: bool,
    /// Like `timer_places`.
    pub place: Option<FreePlace>,
}

/// What the windows draw.
#[derive(Clone, Debug, Serialize)]
pub struct View {
    /// The app's own, to compare it with the newest one.
    pub version: &'static str,
    pub show: Show,
    pub unit: f64,
    pub caption: f64,
    pub settings_open: bool,
    /// The settings are only closed while the player signs in to a website.
    pub signing_in: bool,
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
    /// The keys that count a match, and the streaks of the other killers. Only one of
    /// them is there.
    pub reminder: Option<ShownExtra>,
    pub others: Option<ShownOthers>,
    /// Like `timer_places`, for the widgets that are switched on.
    pub widget_places: BTreeMap<WidgetKind, FreePlace>,
    pub streaks: Streaks,
    /// The last match that was counted can be taken back.
    pub can_undo: bool,
    /// The web pages in the settings.
    pub pages: Vec<ShownPage>,
    /// The world record for the streak that is played. 0 if it isn't known or the
    /// player doesn't want to load it.
    pub world_record: u16,
    /// The player wants to load the world records, and that didn't work.
    pub records_failed: bool,
    /// The 1v1, also while its timer is off.
    pub duel: ShownDuel,
    /// `None` without ReShade.
    pub reshade: Option<Known>,
    /// The address of the page for streams.
    pub stream_address: &'static str,
    /// Another program already uses that address.
    pub stream_failed: bool,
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
    /// When the map of this match was read from the screen, unless it was missed.
    started: Option<Instant>,
    /// The player is asked now how the last match went.
    reminding: bool,
    /// Counts how often that happened.
    reminders: u32,
    /// The player is surely between two matches.
    resting: bool,
    /// Counts how often that started.
    rests: u32,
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
    /// The width of the map's picture divided by its height, once it is drawn.
    map_shape: Option<f64>,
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
    throw: Option<Throw>,
    /// Counts them since the start.
    throws: u32,
    watches_mouse: bool,
    /// Where the game's picture is, if the player used the overlay in the game
    /// since the screen changed.
    game: Option<Rect>,
    tally: Tally,
    /// Counts what `Timer::NextStreak` waits for, so only the newest one matters.
    streak_changes: u32,
    killer_sightings: Sightings,
    /// The killer that was found in the lobby since the last match. What the player
    /// chooses after that stays.
    lobby_killer: Option<&'static str>,
    records: Records,
    /// The last time that they were loaded.
    records_failed: bool,
    duel: Duel,
    pages: [PagePane; MOST_PAGES],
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
    /// `previous` and `game_is_active` while the player signs in to a website.
    left: Option<(Option<W>, bool)>,
    /// See `View`.
    reshade: Option<Known>,
    /// See `View`.
    stream_failed: bool,
}

impl<W> Overlay<W> {
    pub fn new(settings: Settings, settings_key_taken: bool) -> Self {
        Self {
            settings,
            map: None,
            map_is_old: false,
            in_match: false,
            started: None,
            reminding: false,
            reminders: 0,
            resting: false,
            rests: 0,
            pictures: BTreeMap::new(),
            new_pictures: 0,
            sightings: Sightings::default(),
            readable: Readable::default(),
            visible: Visible::default(),
            title_area: None,
            map_place: Place::default(),
            map_unit: 0.0,
            map_caption: 0.0,
            map_shape: None,
            countdowns: Countdowns::default(),
            timers_place: Place::default(),
            timers_layout: None,
            timer_places: vec![],
            aiming: false,
            crosshair_place: Place::default(),
            crosshair: None,
            throw: None,
            throws: 0,
            watches_mouse: false,
            game: None,
            tally: Tally::default(),
            streak_changes: 0,
            killer_sightings: Sightings::default(),
            lobby_killer: None,
            records: Records::default(),
            records_failed: false,
            duel: Duel::default(),
            pages: Default::default(),
            widgets_place: Place::default(),
            widgets_layout: None,
            widget_places: BTreeMap::new(),
            game_is_active: false,
            settings_key_taken,
            screen_point: None,
            previous: None,
            left: None,
            reshade: None,
            stream_failed: false,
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

    /// The world records from the last time.
    pub fn set_records(&mut self, records: Records) {
        self.records = records;
    }

    /// The player wants to see world records from the internet.
    fn shows_records(&self) -> bool {
        let widget = &self.settings.widgets.streak;
        widget.shown && widget.third == Third::Record && widget.load_records
    }

    /// The world records, if the app may open the page with them now. Not while
    /// nobody could see them, and not in the middle of a match.
    pub fn wants_records(&self) -> Option<&Records> {
        let now = self.visible.settings() || (self.game_is_active && !self.in_match);
        (now && self.shows_records()).then_some(&self.records)
    }

    /// The world records were loaded, or `None` if that didn't work.
    pub fn take_records(&mut self, records: Option<Records>) -> Vec<Action<W>> {
        self.records_failed = records.is_none();
        if let Some(records) = records {
            self.records = records;
        }
        vec![Action::Redraw]
    }

    fn world_record(&self) -> u16 {
        let record = self.records.get(&self.streaks().playing);
        record.filter(|_| self.shows_records()).unwrap_or(0)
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
            version: env!("CARGO_PKG_VERSION"),
            show: self.visible.show(),
            unit: self.map_unit,
            caption: self.map_caption,
            settings_open: self.visible.settings(),
            signing_in: self.left.is_some(),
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
            reminder: self.shown_reminder(),
            others: self.shown_others(),
            widget_places: self.widget_places.clone(),
            streaks: self.streaks().clone(),
            can_undo: self.tally.can_undo(),
            pages: self.shown_pages(),
            world_record: self.world_record(),
            records_failed: self.records_failed && self.shows_records(),
            duel: self.duel.shown(self.settings.duel.first_to),
            reshade: self.reshade.clone(),
            stream_address: stream::ADDRESS,
            stream_failed: self.stream_failed && self.settings.stream,
        }
    }

    /// The page for streams can be opened now, or not.
    pub fn see_stream(&mut self, failed: bool) -> Vec<Action<W>> {
        self.stream_failed = failed;
        vec![Action::Redraw]
    }

    /// What streams show after `lay_out` for this screen, or nothing new. They never
    /// show the settings. While the player uses another program, they keep the widgets:
    /// the picture of the game stays there too. `last` is what they showed before.
    pub fn scene(&self, screen: Option<(Rect, f64)>, last: &Option<Scene>) -> Option<Scene> {
        let (screen, scale) = screen.filter(|_| !self.visible.settings())?;
        let spot = |place: &Place| place.target.map(|window| Area::on(screen, window));
        let mut scene = Scene {
            width: screen.width,
            height: screen.height,
            scale,
            panes: Panes {
                map: spot(&self.map_place),
                timers: spot(&self.timers_place),
                crosshair: spot(&self.crosshair_place),
                widgets: spot(&self.widgets_place),
            },
            state: self.view(),
        };
        // Links can be private.
        scene.state.settings.pages.clear();
        scene.state.pages.clear();
        if let Some(last) = last.as_ref().filter(|_| !self.game_is_active) {
            let shown = |widget: &ShownWidget| self.settings.widgets.get(widget.kind).shown;
            let widgets = last.state.widgets.iter().filter(|widget| shown(widget));
            scene.state.widgets = widgets.cloned().collect();
            scene.panes.widgets = last.panes.widgets;
        }
        Some(scene)
    }

    /// The chosen map.
    pub fn map(&self) -> Option<&str> {
        self.map.as_deref()
    }

    pub fn presets(&self) -> &Presets {
        &self.settings.reshade
    }

    pub fn has_open_settings(&self) -> bool {
        self.visible.settings()
    }

    /// What is known about the player's ReShade by now.
    pub fn see_reshade(&mut self, known: Option<Known>) -> Vec<Action<W>> {
        if known == self.reshade {
            return vec![];
        }
        self.reshade = known;
        vec![Action::Redraw]
    }

    /// The places in the settings of the timers on the screen. That are the
    /// running ones, and with the settings all of them, so the player sees what
    /// they look like.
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
        let Some(WidgetsPlace {
            window, widgets, ..
        }) = &self.widgets_layout
        else {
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

    /// Whether the player wants to be reminded, and the keys do something.
    fn reminds(&self) -> bool {
        let settings = &self.settings;
        let has_keys = settings.won_key.is_some() || settings.lost_key.is_some();
        settings.match_reminder && has_keys && settings.widgets.count_matches()
    }

    /// What may show beside the widgets.
    fn extras(&self) -> Extras {
        let streaks = self.tally.streaks();
        Extras {
            reminder: self.reminds(),
            others: if self.settings.other_killers {
                streaks.other_killers().len()
            } else {
                0
            },
        }
    }

    /// Where the reminder and the other killers are shown now, of these places. With
    /// the settings, the player sees one of them at any time.
    fn now_shown(&self, layout: &WidgetsPlace) -> (Option<Attached>, Option<Others>) {
        let settings = self.visible.settings();
        let others = (layout.others).filter(|_| settings || (self.resting && !self.reminding));
        let reminder =
            (layout.reminder).filter(|_| self.reminding || (settings && others.is_none()));
        (reminder, others.filter(|_| reminder.is_none()))
    }

    fn shown_extra(&self, place: Attached) -> Option<ShownExtra> {
        let window = self.widgets_layout.as_ref()?.window;
        let share = |part: i32, whole: i32| f64::from(part) / f64::from(whole);
        Some(ShownExtra {
            beside: place.beside,
            right: place.right,
            x: share(place.drawn.x - window.x, window.width),
            y: share(place.drawn.y - window.y, window.height),
            unit: place.unit / f64::from(window.height),
        })
    }

    fn shown_reminder(&self) -> Option<ShownExtra> {
        let (reminder, _) = self.now_shown(self.widgets_layout.as_ref()?);
        self.shown_extra(reminder?)
    }

    fn shown_others(&self) -> Option<ShownOthers> {
        let (_, others) = self.now_shown(self.widgets_layout.as_ref()?);
        let Others { place, rows } = others?;
        let killers = self.tally.streaks().other_killers();
        Some(ShownOthers {
            place: self.shown_extra(place)?,
            rows,
            killers: killers.into_iter().map(str::to_owned).collect(),
        })
    }

    /// The player is in the lobby or looks at the score.
    fn rest(&mut self) -> Action<W> {
        self.resting = true;
        self.rests += 1;
        Action::Wait(LONGEST_REST, Timer::Rested(self.rests))
    }

    /// Tells which window the player is using. The widgets are only there while
    /// that is the game, so they don't cover other programs.
    pub fn see_active(&mut self, active: Option<Active<W>>) -> Vec<Action<W>> {
        if self.visible.settings() {
            return vec![];
        }
        let game = active.filter(|active| active.is_game);
        let was_active = std::mem::replace(&mut self.game_is_active, game.is_some());
        if !self.settings.widgets.any() && self.pages.iter().all(|page| page.wanted.is_none()) {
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
        if !widgets.count_matches() || self.visible.settings() || !self.is_for_us(active.as_ref()) {
            return vec![];
        }
        if !self.tally.press(outcome, now) {
            return vec![];
        }
        self.reminding = false;
        let next = self.tally.waits_for_next();
        let next = next.then(|| self.wait_for_next_streak(WRONG_KEY));
        let counted = [Action::Redraw, Action::SaveStreaks].into_iter();
        counted.chain(next).collect()
    }

    fn wait_for_next_streak(&mut self, time: Duration) -> Action<W> {
        self.streak_changes += 1;
        Action::Wait(time, Timer::NextStreak(self.streak_changes))
    }

    /// Whether the killer in the lobby changes the streak, and the crosshair. Both
    /// only if the player uses them.
    fn follows_killer(&self) -> (bool, bool) {
        let settings = &self.settings;
        (
            settings.streak_by_killer && settings.widgets.count_matches(),
            settings.crosshair_by_killer && settings.killer.is_some(),
        )
    }

    /// The name of a killer was found in the lobby, so that is the one the player has.
    /// Also returns how it was seen.
    pub fn see_killer(&mut self, killer: &'static str, now: Instant) -> (Sighting, Vec<Action<W>>) {
        let sighting = self.killer_sightings.see(killer, now);
        if sighting != Sighting::New || self.lobby_killer.replace(killer) == Some(killer) {
            return (sighting, vec![]);
        }
        let (streak, crosshair) = self.follows_killer();
        // The app may have been started in the lobby.
        let mut actions: Vec<_> = (!self.resting).then(|| self.rest()).into_iter().collect();
        if streak {
            match self.tally.follow(killer, now) {
                Followed::Nothing => {}
                Followed::Now => actions.push(Action::SaveStreaks),
                Followed::Later(time) => actions.push(self.wait_for_next_streak(time)),
            }
        }
        let aimed = Some(Killer::of(killer));
        if crosshair && self.settings.killer != aimed {
            self.settings.killer = aimed;
            actions.push(Action::SaveSettings);
        }
        if !actions.is_empty() {
            actions.insert(0, Action::Redraw);
        }
        (sighting, actions)
    }

    pub fn change_streaks(&mut self, change: Change) -> Vec<Action<W>> {
        if matches!(change, Change::Won | Change::Lost) {
            self.reminding = false;
        }
        self.tally.change(change);
        vec![Action::Redraw]
    }

    /// A key of the 1v1 timer was pressed.
    pub fn press_duel_key(
        &mut self,
        key: DuelKey,
        active: Option<Active<W>>,
        now: Instant,
    ) -> Vec<Action<W>> {
        // The key may be typed in the settings, as part of a name.
        if !self.settings.widgets.duel.shown
            || self.visible.settings()
            || !self.is_for_us(active.as_ref())
        {
            return vec![];
        }
        let changed = self.duel.press(key, self.settings.duel.first_to, now);
        changed.then_some(Action::Redraw).into_iter().collect()
    }

    pub fn change_duel(&mut self, change: DuelChange, now: Instant) -> Vec<Action<W>> {
        self.duel.change(change, now);
        vec![Action::Redraw]
    }

    /// Whether the keys do something in this window, except the one for the
    /// settings.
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

    /// The crosshair on the screen, if it changes with the throws.
    fn follows(&self) -> Option<(Killer, Crosshair)> {
        let killer = self.settings.killer?;
        let look = self.settings.crosshair()?;
        (self.aiming && !self.visible.settings() && look.moves()).then_some((killer, look))
    }

    /// The player pressed a button or let it go. The game gets it too, and the
    /// overlay can't know what the game makes of it.
    pub fn move_throw_button(
        &mut self,
        button: ThrowButton,
        down: bool,
        active: Option<Active<W>>,
        now: Instant,
    ) -> Vec<Action<W>> {
        let Some((killer, look)) = self.follows() else {
            return vec![];
        };
        match (button, down, self.throw) {
            (ThrowButton::Power, true, None) if self.is_for_us(active.as_ref()) => {
                self.throws += 1;
                self.throw = Some(Throw {
                    number: self.throws,
                    start: now,
                });
            }
            (ThrowButton::Power, false, Some(_)) => self.throw = None,
            (ThrowButton::Attack, true, Some(throw)) => {
                let charged = now.duration_since(throw.start) >= look.charge_time();
                if !killer.attack_ends_throw(charged) {
                    return vec![];
                }
                self.throw = None;
            }
            _ => return vec![],
        }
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

    /// The player holds something in the settings, or lets it go. Meanwhile they see
    /// the game with everything that the overlay shows.
    pub fn look_through_settings(&mut self, see_through: bool) -> Vec<Action<W>> {
        self.visible.look_through(see_through);
        vec![Action::Redraw]
    }

    /// Where the settings have room for the web pages now, by their place in the
    /// settings.
    pub fn show_previews(&mut self, previews: &[Option<Preview>]) -> Vec<Action<W>> {
        for (index, pane) in self.pages.iter_mut().enumerate() {
            pane.preview = previews.get(index).copied().flatten();
        }
        vec![Action::Redraw]
    }

    /// Where the windows of the pages are that the settings show now.
    pub fn pages_in_settings(&self) -> [Option<Rect>; MOST_PAGES] {
        let covered = self.visible.covered();
        std::array::from_fn(|page| self.pages[page].place.window.filter(|_| covered))
    }

    /// The map was drawn with this width divided by its height. The timers stand
    /// right beside it.
    pub fn see_map_shape(&mut self, shape: f64) -> Vec<Action<W>> {
        let shape = Some(shape).filter(|shape| shape.is_finite() && *shape > 0.0);
        if shape == self.map_shape {
            return vec![];
        }
        self.map_shape = shape;
        vec![Action::Redraw]
    }

    pub fn close_settings(&mut self) -> Vec<Action<W>> {
        if !self.visible.set_settings(false) {
            return vec![];
        }
        for pane in &mut self.pages {
            pane.preview = None;
        }
        let mut actions = vec![Action::ResumeKeys];
        // Hand focus back before the settings fade away, so the game never waits
        // for it. Only the active window may do that.
        actions.extend(self.previous.take().map(Action::Activate));
        actions.push(Action::Redraw);
        actions.push(Action::Wait(SETTINGS_CLOSING, Timer::SettingsClosed));
        actions
    }

    /// The player signs in to a website, in a window of its own. Everything makes
    /// room for that, and the game doesn't get the focus yet.
    pub fn leave_for_sign_in(&mut self) -> Vec<Action<W>> {
        self.settings.signed_in = true;
        if !self.visible.settings() {
            return vec![];
        }
        let was_active = std::mem::replace(&mut self.game_is_active, false);
        self.left = Some((self.previous.take(), was_active));
        self.close_settings()
    }

    /// That window is closed. The settings come back as they were before.
    pub fn return_from_sign_in(&mut self) -> Vec<Action<W>> {
        let Some((previous, was_active)) = self.left.take() else {
            return vec![];
        };
        self.visible.set_settings(true);
        self.previous = previous;
        self.game_is_active = was_active;
        vec![Action::Redraw, Action::ShowSettings]
    }

    /// Closes the settings for another program that opens now and gets the focus.
    pub fn leave_settings(&mut self) -> Vec<Action<W>> {
        self.previous = None;
        self.game_is_active = false;
        self.close_settings()
    }

    /// The websites have forgotten the player.
    pub fn signed_out(&mut self) -> Vec<Action<W>> {
        self.settings.signed_in = false;
        vec![Action::Redraw]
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
        let pages = self.pages.iter_mut().map(|page| &mut page.place);
        for place in places.into_iter().chain(pages) {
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
        if spot == Spot::Killer && self.follows_killer() == (false, false) {
            return false;
        }
        // These would cover the name, or be read themselves.
        self.settings.read_screen && !self.drawn().any(|drawn| drawn.overlaps(area))
    }

    /// Everything that the overlay has on the screen.
    fn drawn(&self) -> impl Iterator<Item = Rect> + '_ {
        let panes = [
            &self.map_place,
            &self.timers_place,
            &self.crosshair_place,
            &self.widgets_place,
        ];
        let panes = (panes.into_iter()).chain(self.pages.iter().map(|page| &page.place));
        panes.flat_map(|pane| &pane.drawn).copied()
    }

    /// The left side of an area, up to the first thing that the overlay has there.
    pub fn uncovered(&self, area: Rect) -> Rect {
        let covers = self.drawn().filter(|drawn| drawn.overlaps(area));
        let end = covers
            .map(|drawn| drawn.x)
            .fold(area.x + area.width, i32::min);
        Rect {
            width: (end - area.x).max(0),
            ..area
        }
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
            let was_resting = std::mem::take(&mut self.resting);
            let redraw = (was_old || was_resting).then_some(Action::Redraw);
            return (Sighting::Known, redraw.into_iter().collect());
        }
        let sighting = self.sightings.see(map, now);
        if sighting != Sighting::New {
            return (sighting, vec![]);
        }
        self.map = Some(map.to_owned());
        self.map_is_old = false;
        self.in_match = true;
        self.started = Some(now);
        self.reminding = false;
        self.resting = false;
        self.tally.match_starts();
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
        self.resting = false;
        vec![Action::Redraw]
    }

    /// The match is over. Its map and timers would be wrong in the next
    /// one, and there is nothing to aim at. A player with streaks is reminded to
    /// count it.
    pub fn end_match(&mut self, now: Instant) -> Vec<Action<W>> {
        let started = self.started.take();
        let was_canceled = started.is_some_and(|at| now.duration_since(at) < SHORTEST_MATCH);
        let is_counted = self.tally.was_pressed(JUST_COUNTED, now);
        self.reminding = self.reminds() && !was_canceled && !is_counted;
        let remind = self.reminding.then(|| {
            self.reminders += 1;
            Action::Wait(REMINDER, Timer::Reminded(self.reminders))
        });
        self.map = None;
        self.map_is_old = false;
        self.in_match = false;
        self.sightings = Sightings::default();
        self.killer_sightings = Sightings::default();
        self.lobby_killer = None;
        self.tally.match_ends();
        self.visible.match_over();
        self.countdowns.clear();
        self.aiming = false;
        let rest = self.rest();
        [Action::Redraw, rest].into_iter().chain(remind).collect()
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
            Timer::Rested(number) => {
                if number != self.rests || !std::mem::take(&mut self.resting) {
                    return vec![];
                }
                vec![Action::Redraw]
            }
            Timer::Reminded(number) => {
                // Another match may have ended meanwhile.
                if number != self.reminders || !std::mem::take(&mut self.reminding) {
                    return vec![];
                }
                vec![Action::Redraw]
            }
            Timer::NextStreak(number) => {
                if number != self.streak_changes || !self.tally.go_on() {
                    return vec![];
                }
                vec![Action::Redraw, Action::SaveStreaks]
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
            Pane::Page(page) => &mut self.pages[page].place,
        }
    }

    /// Finds the places of all panes on a screen, which has these bounds and this
    /// scale. Returns what to do about those that are new.
    pub fn lay_out(&mut self, screen: Option<(Rect, f64)>) -> Vec<Action<W>> {
        let shown = self.shown();
        let places = screen.map(|(screen, _)| self.places(screen, &shown));
        let (map, timers) = match places {
            Some((map, timers)) => (Some(map), timers),
            None => (None, None),
        };
        self.timer_places = match (screen, &timers) {
            (Some((screen, _)), Some(timers)) if self.visible.settings() => {
                let timers = timers.timers.iter();
                timers.map(|t| free_place(screen, t.drawn)).collect()
            }
            _ => vec![],
        };
        let timers = timers.filter(|_| !self.visible.covered());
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
        let pages = self.lay_out_pages(screen);
        let follows = self.follows().is_some();
        let watch = (follows != self.watches_mouse).then_some(Action::WatchMouse(follows));
        self.watches_mouse = follows;
        let panes = map.into_iter().chain(timers);
        let panes = panes.chain(crosshair).chain(widgets).chain(pages);
        panes.chain(watch).collect()
    }

    /// When the player looks through the settings, the crosshair is visible too, so
    /// they can move it to where something hit.
    fn place_crosshair(&mut self, screen: Option<Rect>) -> Option<(Rect, Vec<Rect>)> {
        let wanted = (self.aiming || self.visible.settings()) && !self.visible.covered();
        let follows = self.follows().is_some();
        self.throw = self.throw.filter(|_| follows);
        let look = self.settings.crosshair().filter(|_| wanted);
        let place = look.zip(screen).map(|(look, screen)| {
            let game = self.game.filter(|game| game.overlaps(screen));
            (look, look.place(game.unwrap_or(screen)))
        });
        self.crosshair = place.map(|(look, place)| ShownCrosshair {
            look,
            unit: place.unit / f64::from(place.window.height),
            waits: follows && look.follows && self.throw.is_none(),
            throw: self.throw.map(|throw| throw.number),
        });
        place.map(|(_, place)| (place.window, vec![place.drawn]))
    }

    fn lay_out_widgets(&mut self, screen: Option<(Rect, f64)>) -> Option<Action<W>> {
        let settings = self.visible.settings();
        let screen = screen.filter(|_| settings || self.game_is_active);
        let layout = screen.and_then(|(screen, _)| {
            let mut read = vec![];
            if self.settings.read_screen {
                read.extend(Spot::ALL);
                // They are also there in the lobby.
                let follows = self.follows_killer() != (false, false);
                read.extend(follows.then_some(Spot::Killer));
            }
            let read: Vec<_> = read.iter().map(|spot| spot.area(screen)).collect();
            place_widgets(
                screen,
                &read,
                settings,
                &self.settings.widgets,
                self.extras(),
            )
        });
        self.widget_places = match (screen, &layout) {
            (Some((screen, _)), Some(layout)) if settings => {
                let widgets = layout.widgets.iter();
                let places = widgets.map(|place| (place.kind, free_place(screen, place.drawn)));
                places.collect()
            }
            _ => BTreeMap::new(),
        };
        let layout = layout.filter(|_| !self.visible.covered());
        let target = layout.as_ref().map(|layout| {
            let (reminder, others) = self.now_shown(layout);
            let extra = reminder.or(others.map(|others| others.place));
            let drawn = layout.widgets.iter().map(|widget| widget.drawn);
            let drawn = drawn.chain(extra.map(|extra| extra.drawn));
            (layout.window, drawn.collect())
        });
        self.widgets_layout = layout;
        self.widgets_place.aim(Pane::Widgets, target)
    }

    /// The pages stay loaded while they are hidden, so they are there at once.
    fn lay_out_pages(&mut self, screen: Option<(Rect, f64)>) -> Vec<Action<W>> {
        let (settings, covered) = (self.visible.settings(), self.visible.covered());
        let mut actions = vec![];
        for (index, pane) in self.pages.iter_mut().enumerate() {
            let page = self.settings.pages.get(index).filter(|page| page.shown);
            let placed = page.zip(screen).and_then(|(page, (screen, scale))| {
                let read = Spot::NEEDED.map(|spot| spot.area(screen));
                let read = if self.settings.read_screen {
                    &read[..]
                } else {
                    &[]
                };
                let later = place_page(screen, read, page);
                let place = free_place(screen, later.drawn);
                // The player can use it where the settings show it.
                let preview = pane.preview.filter(|_| covered);
                let now = preview.map_or(later, |room| place_preview(screen, page, room));
                let visible = if covered {
                    preview.is_some()
                } else {
                    settings || self.game_is_active
                };
                let wanted = WantedPage::new(page, &now, scale, preview.is_some(), visible)?;
                Some((now.drawn, wanted, place))
            });
            let (drawn, wanted, later) = match placed {
                Some((drawn, wanted, later)) => (Some(drawn), Some(wanted), Some(later)),
                None => (None, None, None),
            };
            let visible = wanted.as_ref().is_some_and(|wanted| wanted.seen);
            let address = |wanted: &Option<WantedPage>| wanted.as_ref().map(|w| w.address.clone());
            if address(&pane.wanted) != address(&wanted) {
                // Until the new page is there.
                pane.place.loaded = false;
                pane.failed = false;
            }
            pane.wanted = wanted;
            pane.later = later;
            let target = drawn.filter(|_| visible).map(|drawn| (drawn, vec![drawn]));
            actions.extend(pane.place.aim(Pane::Page(index), target));
        }
        actions
    }

    /// What each window for web pages has to show since `lay_out`. There is none
    /// where nothing is wanted.
    pub fn wanted_pages(&self) -> [Option<WantedPage>; MOST_PAGES] {
        std::array::from_fn(|page| self.pages[page].wanted.clone())
    }

    /// The same for one of them.
    pub fn wanted_page(&self, page: usize) -> Option<&WantedPage> {
        self.pages[page].wanted.as_ref()
    }

    /// The page that is wanted there was loaded, or that didn't work.
    pub fn page_loaded(&mut self, page: usize, worked: bool) -> Vec<Action<W>> {
        let pane = &mut self.pages[page];
        if pane.wanted.is_none() || (pane.place.loaded, pane.failed) == (worked, !worked) {
            return vec![];
        }
        pane.failed = !worked;
        pane.place.loaded = worked;
        vec![Action::Redraw]
    }

    /// The player scrolled in a page. Returns whether that is new, so that the app
    /// has to save the settings.
    pub fn scroll_page(&mut self, page: usize, scroll: (u32, u32)) -> bool {
        let Some(saved) = self.settings.pages.get_mut(page) else {
            return false;
        };
        // It goes back there when it is loaded again.
        if let Some(wanted) = &mut self.pages[page].wanted {
            wanted.scroll = scroll;
        }
        std::mem::replace(&mut saved.scroll, scroll) != scroll
    }

    /// The settings on the screen don't know how far the player scrolled, and
    /// whether they signed in.
    pub fn keep_browsing(&self, settings: &mut Settings) {
        settings.signed_in = self.settings.signed_in;
        let old = &self.settings.pages;
        for (index, page) in settings.pages.iter_mut().enumerate() {
            // The same link can be there twice, and the places move up when a page
            // is removed.
            let same = old.get(index).into_iter().chain(old);
            let known = same.into_iter().find(|old| old.link == page.link);
            page.scroll = known.map_or((0, 0), |old| old.scroll);
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    fn shown_pages(&self) -> Vec<ShownPage> {
        let pages = self.settings.pages.iter().zip(&self.pages);
        let show = pages.map(|(page, pane)| ShownPage {
            state: if page.address().is_none() {
                PageState::WrongLink
            } else if !page.shown {
                PageState::Off
            } else if pane.failed {
                PageState::NotFound
            } else if pane.place.loaded {
                PageState::Shown
            } else {
                PageState::Loading
            },
            is_player: page.is_player(),
            place: pane.later.filter(|_| self.visible.settings()),
        });
        show.collect()
    }

    /// Where the map goes, whether it is visible or not, and where the timers go.
    /// `shown` are the timers that are visible.
    fn places(&self, screen: Rect, shown: &[usize]) -> (MapPlace, Option<TimersPlace>) {
        let settings = &self.settings;
        let (size, position) = (settings.size, settings.position);
        // The question whether the map is old stands beside its name.
        let named = settings.show_name || (self.map.is_some() && self.map_is_old);
        let map = place_map(screen, size, position, named, self.map_shape);
        let read = Spot::ALL.map(|spot| spot.area(screen));
        let around = Surroundings {
            screen,
            map: map.filled,
            position,
            read: &read,
            moving: self.visible.settings(),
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

/// Draws an announcement, and ends it once its time is over.
fn redraw_until<W>(announcement: Option<Announcement>) -> Vec<Action<W>> {
    let wait = announcement.map(|a| Action::Wait(a.lasts, Timer::Announced(a)));
    [Action::Redraw].into_iter().chain(wait).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        keys::{Chord, Mods},
        layout::Position,
        pages::tests::page,
        timers::Effect,
        visible::AutoOpen,
    };

    pub(crate) const SCREEN: (Rect, f64) = (
        Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        1.0,
    );
    pub(crate) const GAME: Active<&str> = Active {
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
    pub(crate) struct App {
        pub(crate) overlay: Overlay<&'static str>,
        pub(crate) now: Instant,
        timers: Vec<(Instant, Timer)>,
        /// Where these windows are, if they are on screen.
        map: Option<Rect>,
        timer_window: Option<Rect>,
        crosshair: Option<Rect>,
        widget_window: Option<Rect>,
        pub(crate) pages: [Option<Rect>; MOST_PAGES],
        settings: Option<Rect>,
        focus: &'static str,
        screen: (Rect, f64),
        /// The streaks in the file.
        saved: Streaks,
        /// The settings in the file, if the overlay changed them by itself.
        kept: Option<Settings>,
        watches_mouse: bool,
    }

    impl App {
        pub(crate) fn new(change: impl FnOnce(&mut Settings)) -> Self {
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
                pages: [None; MOST_PAGES],
                settings: None,
                focus: GAME.window,
                screen: SCREEN,
                saved: Streaks::default(),
                kept: None,
                watches_mouse: false,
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

        pub(crate) fn act(&mut self, actions: Vec<Action<&'static str>>) {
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
                        self.settings = Some(self.screen.0);
                        self.focus = "settings";
                    }
                    Action::MoveSettings => {
                        self.settings = Some(self.screen.0);
                    }
                    Action::HideSettings => self.settings = None,
                    Action::Activate(window) => self.focus = window,
                    Action::Wait(time, timer) => self.timers.push((self.now + time, timer)),
                    Action::SaveStreaks => self.saved = self.overlay.streaks().clone(),
                    Action::WatchMouse(watch) => self.watches_mouse = watch,
                    Action::SaveSettings => self.kept = Some(self.overlay.settings().clone()),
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
                Pane::Page(page) => &mut self.pages[page],
            }
        }

        pub(crate) fn wait(&mut self, millis: u64) {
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
        pub(crate) fn change_screen(&mut self, width: i32, height: i32, scale: f64) {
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

        pub(crate) fn press_crosshair_key(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.press_crosshair_key(Some(active));
            self.act(actions);
        }

        fn move_button(&mut self, button: ThrowButton, down: bool) {
            assert!(self.watches_mouse);
            let actions = self
                .overlay
                .move_throw_button(button, down, Some(GAME), self.now);
            self.act(actions);
        }

        /// Whether the crosshair waits for a throw, and the number of the throw.
        fn throw(&self) -> (bool, Option<u32>) {
            let crosshair = self.overlay.view().crosshair.unwrap();
            (crosshair.waits, crosshair.throw)
        }

        /// The middle of the crosshair on the screen.
        fn aim(&self) -> Option<(i32, i32)> {
            let window = self.crosshair?;
            Some((window.x + window.width / 2, window.y + window.height / 2))
        }

        pub(crate) fn press_timer_key(&mut self, timer: usize, active: Active<&'static str>) {
            let actions = self.overlay.press_timer_key(timer, Some(active), self.now);
            self.act(actions);
        }

        fn press_match_key(&mut self, outcome: Outcome, active: Active<&'static str>) {
            let actions = self
                .overlay
                .press_match_key(outcome, Some(active), self.now);
            self.act(actions);
        }

        fn press_duel_key(&mut self, key: DuelKey, active: Active<&'static str>) {
            let actions = self.overlay.press_duel_key(key, Some(active), self.now);
            self.act(actions);
        }

        /// The app tells this about once a second.
        pub(crate) fn see_active(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.see_active(Some(active));
            self.act(actions);
        }

        /// The effects of the timers on the screen, and whether they are over.
        fn timers(&self) -> Vec<(Effect, bool)> {
            let timers = self.overlay.view().timers;
            timers.iter().map(|t| (t.settings.effect, t.over)).collect()
        }

        /// The player takes hold of something in the settings, or lets it go.
        fn look_through(&mut self, holds: bool) {
            let actions = self.overlay.look_through_settings(holds);
            self.act(actions);
        }

        fn press_settings_key(&mut self, active: Active<&'static str>) {
            let actions = self.overlay.press_settings_key(Some(active));
            self.act(actions);
        }

        pub(crate) fn see(&mut self, spot: Spot, map: &'static str) -> Sighting {
            let (sighting, actions) = self.overlay.see_map(spot, map, Some(GAME), self.now);
            self.act(actions);
            sighting
        }

        pub(crate) fn see_killer(&mut self, killer: &'static str) -> Sighting {
            let (sighting, actions) = self.overlay.see_killer(killer, self.now);
            self.act(actions);
            sighting
        }

        /// The player waits in the lobby with this killer.
        fn wait_in_lobby(&mut self, killer: &'static str) {
            for _ in 0..5 {
                self.see_killer(killer);
                self.wait(1_000);
            }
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

        pub(crate) fn miss_map(&mut self) {
            let actions = self.overlay.miss_map();
            self.act(actions);
        }

        pub(crate) fn end_match(&mut self) {
            let actions = self.overlay.end_match(self.now);
            self.act(actions);
        }

        pub(crate) fn show(&self) -> Show {
            self.overlay.view().show
        }

        /// The map and whether it is marked as maybe the wrong one.
        pub(crate) fn chosen(&self) -> (Option<String>, bool) {
            let view = self.overlay.view();
            (view.map, view.map_is_old)
        }
    }

    #[test]
    fn the_killer_in_the_lobby_has_the_next_streak_and_crosshair() {
        let mut app = App::new(|settings| {
            settings.widgets.streak.shown = true;
            settings.killer = Some(Killer::Huntress);
        });
        let chosen = |app: &App| {
            let view = app.overlay.view();
            (view.streaks.playing, view.settings.killer)
        };
        assert_eq!(app.see_killer("slasher"), Sighting::Unsure);
        assert_eq!(chosen(&app), ("solo".into(), Some(Killer::Huntress)));
        app.wait_in_lobby("slasher");
        assert_eq!(chosen(&app), ("slasher".into(), Some(Killer::Jason)));
        assert_eq!(app.saved.playing, "slasher");
        assert_eq!(app.kept.take().unwrap().killer, Some(Killer::Jason));
        // What the player chooses there stays.
        app.press_settings_key(GAME);
        let actions = app.overlay.change_streaks(Change::Play("solo".into()));
        app.act(actions);
        app.wait(60_000);
        app.press_settings_key(GAME);
        app.wait_in_lobby("slasher");
        assert_eq!(chosen(&app).0, "solo");
        // After another match, the killer counts again.
        app.read_title("coal-tower");
        app.end_match();
        app.wait_in_lobby("slasher");
        assert_eq!(chosen(&app).0, "slasher");
    }

    #[test]
    fn a_win_counts_for_the_last_killer_while_the_next_one_waits() {
        let mut app = App::new(|settings| settings.widgets.streak.shown = true);
        app.wait_in_lobby("lich");
        app.read_title("coal-tower");
        app.end_match();
        app.wait_in_lobby("pig");
        app.press_match_key(Outcome::Won, GAME);
        let streaks = app.overlay.streaks();
        assert_eq!(
            (streaks.playing.as_str(), streaks.streaks["lich"].now),
            ("lich", 1)
        );
        app.wait(5_000);
        app.press_match_key(Outcome::Lost, GAME);
        app.wait(9_000);
        assert_eq!(app.overlay.streaks().playing, "lich");
        app.wait(2_000);
        assert_eq!(app.saved.playing, "pig");
        assert!(!app.saved.streaks.contains_key("pig"));
        assert_eq!(app.saved.streaks["lich"].now, 0);
    }

    #[test]
    fn only_looks_for_the_killer_if_that_changes_something() {
        let area = Spot::Killer.area(SCREEN.0);
        let wants = |change: fn(&mut Settings)| {
            let mut app = App::new(change);
            let wants = app.overlay.wants_reading(Spot::Killer, area);
            app.wait_in_lobby("huntress");
            let changed = app.saved.playing == "huntress" || app.kept.is_some();
            assert_eq!(wants, changed);
            wants
        };
        assert!(!wants(|_| ()));
        assert!(wants(|s| s.widgets.score.shown = true));
        assert!(wants(|s| s.killer = Some(Killer::Other)));
        assert!(!wants(|s| {
            s.widgets.streak.shown = true;
            s.killer = Some(Killer::Other);
            s.streak_by_killer = false;
            s.crosshair_by_killer = false;
        }));
    }

    #[test]
    fn the_streaks_leave_the_name_of_the_killer_alone() {
        let mut app = App::new(|settings| {
            settings.widgets.streak.shown = true;
            settings.widgets.streak.place = FreePlace { x: 850, y: 970 };
        });
        app.see_active(GAME);
        let area = Spot::Killer.area(SCREEN.0);
        assert!(app.overlay.wants_reading(Spot::Killer, area));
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
        assert_eq!(app.aim(), None);
        app.look_through(true);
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

    /// An app whose crosshair was just switched on and follows the throws.
    fn following(killer: Killer) -> App {
        let look = Crosshair {
            follows: true,
            ..Crosshair::of(killer)
        };
        let mut app = App::in_match(|s| {
            s.killer = Some(killer);
            s.crosshairs = [(killer, look)].into();
        });
        assert!(!app.watches_mouse);
        app.press_crosshair_key(GAME);
        assert!(app.watches_mouse);
        app
    }

    #[test]
    fn a_crosshair_that_follows_shows_only_during_a_throw() {
        use ThrowButton::*;
        let mut app = following(Killer::Huntress);
        assert_eq!(app.throw(), (true, None));
        app.move_button(Power, true);
        assert_eq!(app.throw(), (false, Some(1)));
        app.wait(2_500);
        assert_eq!(app.throw(), (false, Some(1)), "a charged throw can be held");
        app.move_button(Power, false);
        assert_eq!(app.throw(), (true, None));
        // The attack button puts the hatchet away, also before it is charged.
        app.move_button(Power, true);
        app.move_button(Attack, true);
        assert_eq!(app.throw(), (true, None));
        app.move_button(Attack, false);
        app.move_button(Power, false);
        assert_eq!(app.throw(), (true, None));
        assert_eq!(app.aim(), Some((960, 540)), "its window stays ready");
        assert_eq!(app.focus, GAME.window);
    }

    #[test]
    fn springtrap_throws_with_the_attack_button_once_the_axe_is_ready() {
        use ThrowButton::*;
        let mut app = following(Killer::Springtrap);
        app.move_button(Power, true);
        app.wait(900);
        app.move_button(Attack, true);
        app.move_button(Attack, false);
        assert_eq!(app.throw(), (false, Some(1)));
        app.wait(100);
        app.move_button(Attack, true);
        assert_eq!(app.throw(), (true, None));
    }

    #[test]
    fn the_mouse_is_only_watched_while_the_crosshair_follows() {
        let mut app = following(Killer::Huntress);
        app.move_button(ThrowButton::Power, true);
        // The settings show it as it is during a throw.
        app.press_settings_key(GAME);
        app.look_through(true);
        assert!(!app.watches_mouse);
        assert_eq!(app.throw(), (false, None));
        app.press_settings_key(GAME);
        assert!(app.watches_mouse);
        assert_eq!(app.throw(), (true, None));
        app.end_match();
        assert!(!app.watches_mouse);

        let mut app = App::new(|s| s.killer = Some(Killer::Springtrap));
        app.press_crosshair_key(GAME);
        assert!(!app.watches_mouse, "only if the player wants that");
        assert_eq!(app.throw(), (false, None));
    }

    #[test]
    fn the_landing_places_stay_and_change_with_the_charge() {
        let mut app = App::in_match(|s| s.killer = Some(Killer::Huntress));
        app.press_crosshair_key(GAME);
        assert!(app.watches_mouse);
        assert_eq!(app.throw(), (false, None));
        app.move_button(ThrowButton::Power, true);
        assert_eq!(app.throw(), (false, Some(1)));
        app.move_button(ThrowButton::Power, false);
        assert_eq!(app.throw(), (false, None));
        app.press_crosshair_key(GAME);
        assert!(!app.watches_mouse);
    }

    #[test]
    fn clicks_in_other_programs_are_no_throws() {
        let mut app = following(Killer::Huntress);
        let (button, now) = (ThrowButton::Power, app.now);
        let actions = app
            .overlay
            .move_throw_button(button, true, Some(BROWSER), now);
        assert_eq!(actions, []);
        assert_eq!(app.throw(), (true, None));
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
        app.look_through(true);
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
        app.look_through(true);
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
        assert_eq!((app.timers(), app.timer_window), (vec![], None));
        app.look_through(true);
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
        app.look_through(true);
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
    fn streams_keep_the_widgets_beside_another_program() {
        let mut app = App::new(|s| s.widgets.streak.shown = true);
        let scene = |app: &App, last: &Option<Scene>| app.overlay.scene(Some(SCREEN), last);
        app.see_active(GAME);
        let game = scene(&app, &None);
        let shown = game.clone().unwrap();
        assert!(shown.panes.widgets.is_some());
        assert_eq!(shown.state.widgets.len(), 1);

        app.see_active(BROWSER);
        app.wait(200);
        assert_eq!(app.widget_window, None, "the player doesn't want it there");
        let browser = scene(&app, &game);
        let kept = browser.clone().unwrap();
        assert_eq!(kept.panes.widgets, shown.panes.widgets);
        assert_eq!(kept.state.widgets, shown.state.widgets);
        assert!(scene(&app, &None).unwrap().state.widgets.is_empty());

        let mut settings = app.overlay.settings().clone();
        settings.widgets.streak.shown = false;
        let actions = app.overlay.take_settings(settings);
        app.act(actions);
        assert!(scene(&app, &browser).unwrap().state.widgets.is_empty());
    }

    #[test]
    fn streams_never_show_the_settings_or_links() {
        let mut app = App::new(|s| s.pages = vec![page("https://example.com/secret")]);
        app.see_active(GAME);
        let scene = |app: &App| app.overlay.scene(Some(SCREEN), &None);
        let text = serde_json::to_string(&scene(&app)).unwrap();
        assert!(!text.contains("secret"));
        let actions = app.overlay.open_settings(Some(GAME));
        app.act(actions);
        assert!(scene(&app).is_none());
        let actions = app.overlay.close_settings();
        app.act(actions);
        assert!(scene(&app).is_some());
    }

    #[test]
    fn streams_get_places_on_the_screen() {
        let second = Rect {
            x: 1920,
            ..SCREEN.0
        };
        let mut app = App::new(|_| ());
        app.screen.0 = second;
        app.read_title("coal-tower");
        let map = app.map.unwrap();
        let scene = app.overlay.scene(Some((second, 1.0)), &None).unwrap();
        let spot = scene.panes.map.unwrap();
        assert_eq!((spot.x, spot.y), (map.x - 1920, map.y));
        assert_eq!((spot.width, spot.height), (map.width, map.height));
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
        app.look_through(true);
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
        app.wait(200);
        assert_eq!(app.widget_window, None, "the settings cover it");
        app.look_through(true);
        assert_eq!(app.widget_window, Some(SCREEN.0));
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
        app.look_through(true);
        assert!(app.widget_window.is_some());
        app.press_settings_key(settings);
        app.wait(200);
        assert_eq!(app.widget_window, None);
    }

    fn with_page(link: &str) -> App {
        App::new(|settings| settings.pages = vec![page(link)])
    }

    fn load_page(app: &mut App, worked: bool) {
        let actions = app.overlay.page_loaded(0, worked);
        app.act(actions);
    }

    #[test]
    fn a_web_page_is_only_over_the_game() {
        let mut app = with_page("example.com/song");
        app.see_active(GAME);
        assert_eq!(app.pages, [None; MOST_PAGES]);
        assert_eq!(app.overlay.view().pages[0].state, PageState::Loading);
        load_page(&mut app, true);
        assert_eq!(app.pages[0].unwrap().width, 400);
        assert!(!app.overlay.wanted_pages()[0].as_ref().unwrap().clicks);
        app.see_active(BROWSER);
        app.wait(200);
        assert_eq!(app.pages, [None; MOST_PAGES]);
        // It stays loaded, so it is back at once.
        assert!(app.overlay.wanted_pages()[0].is_some());
        app.see_active(GAME);
        assert!(app.pages[0].is_some());
    }

    #[test]
    fn signing_in_makes_room_and_brings_the_settings_back() {
        let mut app = with_page("example.com/song");
        load_page(&mut app, true);
        let actions = app.overlay.open_settings(Some(GAME));
        app.act(actions);
        assert!(app.pages[0].is_none());
        let actions = app.overlay.leave_for_sign_in();
        let gives_focus = |action: &Action<_>| matches!(action, Action::Activate(_));
        assert!(!actions.iter().any(gives_focus));
        app.act(actions);
        app.wait(1000);
        assert_eq!((app.pages[0], app.settings), (None, None));
        assert!(app.overlay.view().signing_in);
        let mut settings = Settings::default();
        app.overlay.keep_browsing(&mut settings);
        assert!(settings.signed_in);
        assert!(app.overlay.leave_for_sign_in().is_empty());
        let actions = app.overlay.return_from_sign_in();
        app.act(actions);
        assert!(app.settings.is_some());
        // The game gets the focus back in the end.
        let actions = app.overlay.close_settings();
        assert!(actions.iter().any(gives_focus));
        app.act(actions);
        assert!(app.pages[0].is_some());
        assert!(app.overlay.return_from_sign_in().is_empty());
        app.overlay.signed_out();
        assert!(!app.overlay.settings().signed_in);
    }

    #[test]
    fn a_web_page_gets_clicks_where_the_settings_show_it() {
        let mut app = with_page("example.com/song");
        let actions = app.overlay.open_settings(Some(GAME));
        app.act(actions);
        load_page(&mut app, true);
        let wanted = app.overlay.wanted_pages()[0].clone().unwrap();
        assert!(!wanted.clicks && !wanted.seen);
        assert_eq!(app.pages[0], None);
        let room = Preview {
            x: 1100,
            y: 500,
            width: 200,
        };
        let actions = app.overlay.show_previews(&[Some(room)]);
        app.act(actions);
        let wanted = app.overlay.wanted_pages()[0].clone().unwrap();
        assert!(wanted.clicks && wanted.seen);
        let shown = app.pages[0].unwrap();
        assert_eq!((shown.x, shown.y), (1100, 500));
        assert_eq!((shown.width, shown.height), (200, 60));
        // It goes to its place while the player moves it.
        app.look_through(true);
        assert_eq!(app.pages[0].unwrap().x, 0);
        assert!(!app.overlay.wanted_pages()[0].as_ref().unwrap().clicks);
        app.look_through(false);
        assert_eq!(app.pages[0], Some(shown));
        assert_eq!(app.overlay.pages_in_settings()[0], Some(shown));
        // Where it goes once they are closed.
        let place = app.overlay.view().pages[0].place;
        assert_eq!(place, Some(FreePlace { x: 0, y: 0 }));
        let actions = app.overlay.close_settings();
        app.act(actions);
        // The page only tells now.
        assert!(app.overlay.scroll_page(0, (0, 250)));
        let wanted = app.overlay.wanted_pages()[0].clone().unwrap();
        assert_eq!((wanted.clicks, wanted.scroll), (false, (0, 250)));
        assert_eq!(app.pages[0].unwrap().x, 0);
    }

    #[test]
    fn a_web_page_that_does_not_load_is_not_shown() {
        let mut app = with_page("example.com/song");
        app.see_active(GAME);
        load_page(&mut app, false);
        assert_eq!(app.overlay.view().pages[0].state, PageState::NotFound);
        assert_eq!(app.pages[0], None);
        load_page(&mut app, true);
        assert!(app.pages[0].is_some());
        // It was loaded again, and the internet was gone.
        load_page(&mut app, false);
        app.wait(200);
        assert_eq!(app.pages[0], None);
    }

    #[test]
    fn another_link_hides_the_old_page_and_forgets_the_scrolling() {
        let mut app = with_page("example.com/song");
        app.see_active(GAME);
        load_page(&mut app, true);
        assert!(app.overlay.scroll_page(0, (0, 90)));
        assert!(!app.overlay.scroll_page(0, (0, 90)));
        assert!(!app.overlay.scroll_page(3, (0, 90)));
        // The screen with the settings doesn't know about it.
        let mut settings = app.overlay.settings().clone();
        settings.pages[0].scroll = (0, 0);
        settings.pages[0].size = 50;
        app.overlay.keep_browsing(&mut settings);
        assert_eq!(settings.pages[0].scroll, (0, 90));
        let actions = app.overlay.take_settings(settings.clone());
        app.act(actions);
        assert_eq!(app.pages[0].unwrap().width, 200);

        settings.pages[0].link = "example.com/stats".into();
        app.overlay.keep_browsing(&mut settings);
        assert_eq!(settings.pages[0].scroll, (0, 0));
        let actions = app.overlay.take_settings(settings.clone());
        app.act(actions);
        app.wait(200);
        assert_eq!(app.pages[0], None);

        for link in ["not a link", "file:///C:/secret.txt"] {
            settings.pages[0].link = link.into();
            let actions = app.overlay.take_settings(settings.clone());
            app.act(actions);
            assert_eq!(app.overlay.wanted_pages()[0], None);
            assert_eq!(app.overlay.view().pages[0].state, PageState::WrongLink);
        }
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
    fn a_world_record_is_only_loaded_if_the_player_wants_it() {
        let records = crate::records::tests::records(&[("huntress", 212), ("pig", 170)]);
        let record = |app: &App| app.overlay.view().world_record;
        let mut app = App::new(|s| s.widgets.streak.shown = true);
        app.overlay.change_streaks(Change::Play("huntress".into()));
        app.see_active(GAME);
        let mut settings = app.overlay.view().settings;
        settings.widgets.streak.load_records = true;
        app.overlay.take_settings(settings.clone());
        assert_eq!(app.overlay.wants_records(), None, "a goal is shown there");
        settings.widgets.streak.third = Third::Record;
        app.overlay.take_settings(settings.clone());
        assert_eq!(app.overlay.wants_records(), Some(&Records::default()));
        assert_eq!(record(&app), 0);
        app.overlay.take_records(Some(records));
        assert_eq!(record(&app), 212);

        // Without an answer, the last number stays.
        app.overlay.take_records(None);
        assert_eq!(record(&app), 212);
        assert!(app.overlay.view().records_failed);
        app.see_active(BROWSER);
        assert_eq!(app.overlay.wants_records(), None, "nobody can see it");
        app.see_active(GAME);

        app.overlay.change_streaks(Change::Play("solo".into()));
        assert_eq!(record(&app), 0, "the list has no survivors");
        app.overlay.change_streaks(Change::Play("pig".into()));
        assert_eq!(record(&app), 170);
        settings.widgets.streak.load_records = false;
        app.overlay.take_settings(settings);
        assert_eq!(app.overlay.wants_records(), None);
        assert_eq!(record(&app), 0);
        assert!(!app.overlay.view().records_failed);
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

    /// An app at the end of a match that went on for some minutes.
    fn after_a_match(change: impl FnOnce(&mut Settings)) -> App {
        let mut app = App::new(change);
        app.see_active(GAME);
        app.read_title("badham-preschool");
        app.wait(600_000);
        app.end_match();
        app
    }

    fn reminds(app: &App) -> bool {
        app.overlay.view().reminder.is_some()
    }

    #[test]
    fn after_a_match_the_keys_for_it_are_shown() {
        let mut app = after_a_match(|s| s.widgets.streak.shown = true);
        assert!(reminds(&app));
        assert_eq!(app.overlay.widgets_place.drawn.len(), 2);
        let window = app.widget_window;
        app.wait(9_900);
        assert!(reminds(&app));
        app.wait(200);
        assert!(!reminds(&app), "long enough");
        assert_eq!(app.overlay.widgets_place.drawn.len(), 1);
        assert_eq!(app.widget_window, window, "the streak would jump");

        let mut app = after_a_match(|s| s.widgets.score.shown = true);
        app.wait(3_000);
        app.press_match_key(Outcome::Lost, GAME);
        assert!(!reminds(&app), "it is counted");
        assert_eq!(score(&app)[0], (0, 1));
    }

    #[test]
    fn an_old_reminder_does_not_end_the_next_one() {
        let mut app = after_a_match(|s| s.widgets.streak.shown = true);
        app.wait(6_000);
        app.end_match();
        app.wait(6_000);
        assert!(reminds(&app));
        app.read_title("the-game");
        assert!(!reminds(&app), "the next match has started");
    }

    #[test]
    fn nobody_is_reminded_without_a_reason() {
        assert!(!reminds(&after_a_match(|_| ())), "no streak is shown");
        let app = after_a_match(|s| s.widgets.duel.shown = true);
        assert!(!reminds(&app), "the 1v1 timer counts no matches");
        let app = after_a_match(|s| {
            s.widgets.streak.shown = true;
            s.match_reminder = false;
        });
        assert!(!reminds(&app));
        let app = after_a_match(|s| {
            s.widgets.streak.shown = true;
            (s.won_key, s.lost_key) = (None, None);
        });
        assert!(!reminds(&app), "there are no keys");
        let app = after_a_match(|s| {
            s.widgets.streak.shown = true;
            s.won_key = None;
        });
        assert!(reminds(&app), "one key is enough");

        let mut app = App::new(|s| s.widgets.streak.shown = true);
        app.see_active(GAME);
        app.read_title("badham-preschool");
        app.wait(40_000);
        app.end_match();
        assert!(!reminds(&app), "it was canceled while it loaded");
        // The name of the next map was missed.
        app.wait(40_000);
        app.press_match_key(Outcome::Won, GAME);
        app.wait(60_000);
        app.end_match();
        assert!(!reminds(&app), "it is counted already");
        app.wait(600_000);
        app.end_match();
        assert!(reminds(&app));
    }

    /// Counts a match of another killer, so there is one to list.
    fn with_another_killer(mut app: App) -> App {
        for killer in ["nurse", "huntress"] {
            for change in [Change::Play(killer.into()), Change::Won] {
                let actions = app.overlay.change_streaks(change);
                app.act(actions);
            }
        }
        app
    }

    fn others(app: &App) -> Option<Vec<String>> {
        app.overlay.view().others.map(|others| others.killers)
    }

    #[test]
    fn between_matches_the_other_killers_are_listed() {
        let mut app = with_another_killer(App::new(|s| s.widgets.streak.shown = true));
        app.see_active(GAME);
        let window = app.widget_window;
        assert_eq!(others(&app), None, "a match may be on");
        app.read_title("badham-preschool");
        app.wait(600_000);
        assert_eq!(others(&app), None);
        app.end_match();
        assert!(reminds(&app));
        assert_eq!(others(&app), None, "the keys come first");
        app.wait(4_000);
        app.press_match_key(Outcome::Won, GAME);
        assert_eq!(others(&app), Some(vec!["nurse".to_owned()]));
        assert_eq!(app.overlay.widgets_place.drawn.len(), 2);
        assert_eq!(app.widget_window, window, "the streak would jump");
        app.wait(300_000);
        // The player chose another killer meanwhile.
        app.wait_in_lobby("nurse");
        assert_eq!(others(&app), Some(vec!["huntress".to_owned()]));
        app.read_title("the-game");
        assert_eq!(others(&app), None, "the next match has started");

        // The list also goes away if its map wasn't recognised.
        app.wait(600_000);
        app.end_match();
        app.wait(11_000);
        assert!(others(&app).is_some());
        app.miss_map();
        assert_eq!(others(&app), None);
        app.end_match();
        app.wait(LONGEST_REST.as_millis() as u64 - 1_000);
        assert!(others(&app).is_some());
        app.wait(2_000);
        assert_eq!(others(&app), None, "nothing was seen for very long");
    }

    #[test]
    fn the_list_of_killers_needs_a_reason() {
        let mut app = after_a_match(|s| s.widgets.streak.shown = true);
        app.wait(11_000);
        assert_eq!(others(&app), None, "no other killer has won");
        app = with_another_killer(app);
        app.see_active(GAME);
        assert!(others(&app).is_some());
        let mut settings = app.overlay.view().settings;
        settings.other_killers = false;
        let actions = app.overlay.take_settings(settings);
        app.act(actions);
        assert_eq!(others(&app), None, "switched off");

        // The app was started in the lobby.
        let mut app = with_another_killer(App::new(|s| {
            s.widgets.streak.shown = true;
        }));
        app.see_active(GAME);
        app.wait_in_lobby("pig");
        assert!(others(&app).is_some());
    }

    #[test]
    fn the_settings_show_where_the_reminder_will_be() {
        let mut app = App::new(|s| s.widgets.streak.shown = true);
        app.see_active(GAME);
        assert!(!reminds(&app));
        app.press_settings_key(GAME);
        app.look_through(true);
        assert!(reminds(&app));
        app.press_settings_key(GAME);
        app.wait(1_000);
        assert!(!reminds(&app));
        let mut app = with_another_killer(app);
        app.press_settings_key(GAME);
        app.look_through(true);
        assert!(others(&app).is_some() && !reminds(&app));
    }

    #[test]
    fn the_1v1_timer_runs_in_the_game() {
        let mut app = App::new(|settings| settings.widgets.duel.shown = true);
        app.see_active(GAME);
        assert!(app.widget_window.is_some());
        app.press_duel_key(DuelKey::Clock, BROWSER);
        assert_eq!(app.overlay.view().duel.clock, None);
        app.press_duel_key(DuelKey::Clock, GAME);
        assert!(app.overlay.view().duel.clock.is_some());
        // Keys are typed there, and the end of a match ends no chase.
        app.press_settings_key(GAME);
        app.press_duel_key(DuelKey::Clock, GAME);
        app.press_settings_key(GAME);
        app.end_match();
        app.wait(41_000);
        app.press_duel_key(DuelKey::Clock, GAME);
        assert_eq!(app.overlay.view().duel.chases, [Some(410), None]);
        // The keys for the streaks do nothing, because no streak is shown.
        app.press_match_key(Outcome::Won, GAME);
        assert_eq!(app.saved, Streaks::default());
        assert_eq!(app.overlay.streaks(), &Streaks::default());
    }

    #[test]
    fn a_hidden_1v1_timer_has_no_keys() {
        let mut app = App::new(|_| {});
        app.press_duel_key(DuelKey::Clock, GAME);
        assert_eq!(app.overlay.view().duel.clock, None);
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
        // They stand right below a map that is wider than high.
        let actions = app.overlay.see_map_shape(1.8);
        app.act(actions);
        let higher = app.overlay.view();
        assert!(higher.timer_places[0].y < view.timer_places[0].y);
        let actions = app.overlay.see_map_shape(f64::NAN);
        app.act(actions);
        assert_eq!(app.overlay.view().timer_places, view.timer_places);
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
        assert_eq!((app.show(), app.focus), (Show::Nothing, "settings"));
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
                Action::Wait(SETTINGS_CLOSING, Timer::SettingsClosed),
            ]
        );
    }

    #[test]
    fn leaving_the_settings_keeps_the_focus_away_from_the_game() {
        let mut app = App::new(|s| s.widgets.streak.shown = true);
        app.press_settings_key(GAME);
        app.look_through(true);
        assert!(app.widget_window.is_some());
        app.focus = "browser";
        let actions = app.overlay.leave_settings();
        app.act(actions);
        app.wait(300);
        assert_eq!((app.settings, app.focus), (None, "browser"));
        assert!(app.widget_window.is_none(), "it would cover the browser");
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
        assert_eq!((settings.width, settings.height), (3840, 2160));
        assert_eq!(app.map, None);
        assert_eq!(app.focus, "settings");

        // It takes it back while the settings fade away.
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
        assert_eq!((settings.width, settings.height), (3840, 2160));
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
        assert_eq!(app.show(), Show::Nothing);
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
        overlay.look_through_settings(true);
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
        overlay.look_through_settings(true);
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
