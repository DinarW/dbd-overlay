//! Connects the parts of the overlay: what the keys, the screen reader and the
//! screens ask for changes the state here, and the windows follow it.

mod commands;
mod map_window;
mod tray;

use self::{map_window::move_map, tray::TrayMenu};
use crate::platform::{self, ActiveWindow, KeyPress, Keys, Readable};
use overlay_core::{
    layout::{place_drawer, place_map, Rect, DRAWER_CLOSING},
    reader::{Sighting, Sightings, Spot},
    settings::{Language, Settings},
    visible::{Announcement, Show, Visible},
};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

const NAME: &str = "DBD Overlay";
const MAP: &str = "map";
const SETTINGS: &str = "settings";
/// Width of the settings drawer before screen scaling.
const DRAWER_WIDTH: f64 = 500.0;

struct Overlay {
    settings_file: PathBuf,
    keys: Keys,
    menu: TrayMenu,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    settings: Settings,
    /// The chosen map. Not saved, because it is wrong once the match is over.
    map: Option<String>,
    /// Another match may have started since the map was read.
    map_is_old: bool,
    /// A map was read since the last match ended. A map that the player chooses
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
    previous: Option<ActiveWindow>,
}

/// What the two windows draw.
#[derive(Clone, Serialize)]
struct View {
    show: Show,
    unit: f64,
    caption: f64,
    settings_open: bool,
    settings: Settings,
    map: Option<String>,
    map_is_old: bool,
    settings_key_taken: bool,
    /// Windows lacks text recognition for the chosen language.
    cannot_read: bool,
}

impl State {
    /// Whether the map is where the next match shows the name of its map.
    fn hides_title(&self) -> bool {
        let areas = self.map_area.zip(self.title_area);
        areas.is_some_and(|(map, title)| map.overlaps(title))
    }
}

impl Overlay {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn view(&self) -> View {
        let state = self.lock();
        View {
            show: state.visible.show(),
            unit: state.map_unit,
            caption: state.map_caption,
            settings_open: state.visible.settings(),
            settings: state.settings.clone(),
            map: state.map.clone(),
            map_is_old: state.map_is_old,
            cannot_read: match state.settings.language {
                Language::Ru => !state.readable.cyrillic,
                Language::En | Language::De => !state.readable.latin,
            },
            settings_key_taken: state.settings_key_taken,
        }
    }
}

/// Redraws both windows and shows, moves or hides the map.
fn refresh(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let overlay = app.state::<Overlay>();
        let point = overlay.lock().screen_point;
        let screen = screen(&app, point);
        let (from, target, moves) = {
            let mut state = overlay.lock();
            let place = screen
                .filter(|_| state.visible.show() != Show::Nothing)
                .map(|(screen, scale)| {
                    let taken = if state.visible.settings() {
                        place_drawer(screen, DRAWER_WIDTH * scale).width
                    } else {
                        0
                    };
                    let settings = &state.settings;
                    let (size, position) = (settings.size, settings.position);
                    place_map(screen, size, position, settings.show_name, taken)
                });
            if let Some(place) = place {
                state.map_area = Some(place.drawn);
                state.map_unit = place.unit;
                state.map_caption = place.caption;
            }
            let target = place.map(|place| place.window);
            let changed = target != state.map_target;
            state.map_target = target;
            state.map_moves += u32::from(changed);
            let moves = changed.then_some(state.map_moves);
            (state.map_window, target, moves)
        };
        let _ = app.emit("state", overlay.view());
        if let Some(moves) = moves {
            move_map(&app, from, target, moves);
        }
    });
}

/// Runs something on the main thread later, without holding anything up.
fn after(app: &AppHandle, time: Duration, run: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(time);
        let _ = app.clone().run_on_main_thread(move || run(&app));
    });
}

/// Bounds and scale of the screen at a point, or of the main screen.
fn screen(app: &AppHandle, point: Option<(i32, i32)>) -> Option<(Rect, f64)> {
    let at_point = point.and_then(|(x, y)| {
        app.monitor_from_point(f64::from(x), f64::from(y))
            .ok()
            .flatten()
    });
    let monitor = at_point.or_else(|| app.primary_monitor().ok().flatten())?;
    let (position, size) = (monitor.position(), monitor.size());
    let bounds = Rect {
        x: position.x,
        y: position.y,
        width: size.width as i32,
        height: size.height as i32,
    };
    Some((bounds, monitor.scale_factor()))
}

fn toggle_map(app: &AppHandle) {
    let active = platform::active_window();
    let hint = {
        let overlay = app.state::<Overlay>();
        let mut state = overlay.lock();
        let in_game = active.is_some_and(ActiveWindow::is_game);
        let may_open = in_game || !state.settings.only_in_game;
        let hint = if state.map.is_some() || state.visible.show() == Show::Map {
            None
        } else if may_open {
            state.visible.hint()
        } else {
            return;
        };
        if hint.is_none() && !state.visible.toggle(may_open) {
            return;
        }
        state.screen_point = active.and_then(ActiveWindow::center);
        hint
    };
    refresh(app);
    end_later(app, hint);
}

/// Takes an announcement off the screen once its time is over.
fn end_later(app: &AppHandle, announcement: Option<Announcement>) {
    let Some(announcement) = announcement else {
        return;
    };
    after(app, announcement.lasts, move |app| {
        {
            let overlay = app.state::<Overlay>();
            let mut state = overlay.lock();
            let hides_title = state.hides_title();
            state.visible.end(announcement, hides_title);
        }
        refresh(app);
    });
}

fn open_settings(app: &AppHandle) {
    let point = {
        let overlay = app.state::<Overlay>();
        let mut state = overlay.lock();
        if state.visible.set_settings(true) {
            state.previous = platform::active_window();
            state.screen_point = state.previous.and_then(ActiveWindow::center);
        }
        state.screen_point
    };
    refresh(app);
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let Some(window) = app.get_webview_window(SETTINGS) else {
            return;
        };
        if let Some((screen, scale)) = screen(&app, point) {
            let rect = place_drawer(screen, DRAWER_WIDTH * scale);
            let _ = platform::show(&window, rect, true);
        }
    });
}

fn hide_settings(app: &AppHandle) {
    let overlay = app.state::<Overlay>();
    let previous = {
        let mut state = overlay.lock();
        if !state.visible.set_settings(false) {
            return;
        }
        state.previous.take()
    };
    overlay.keys.pause(false);
    // Hand focus back before the drawer slides away, so the game never waits
    // for it. Only the active window may do that.
    let _ = app.run_on_main_thread(move || {
        if let Some(previous) = previous {
            previous.activate();
        }
    });
    refresh(app);
    after(app, DRAWER_CLOSING, |app| {
        let reopened = app.state::<Overlay>().lock().visible.settings();
        if let (false, Some(window)) = (reopened, app.get_webview_window(SETTINGS)) {
            let _ = platform::hide(&window);
        }
    });
}

/// Whether to look for a map name in this part of the screen now.
fn wants_reading(app: &AppHandle, spot: Spot, area: Rect) -> bool {
    let overlay = app.state::<Overlay>();
    let mut state = overlay.lock();
    if spot == Spot::Title {
        state.title_area = Some(area);
    }
    // The map would cover the name, or be read itself.
    let covered = state.map_area.is_some_and(|map| map.overlaps(area));
    state.settings.read_screen && !covered
}

/// Handles a map that was found on the screen. Returns how it was seen.
fn on_map(app: &AppHandle, spot: Spot, map: &'static str) -> Sighting {
    let game = platform::active_window().filter(|window| window.is_game());
    let announcement = {
        let overlay = app.state::<Overlay>();
        let mut state = overlay.lock();
        // The details can be opened at any time. They only matter if the title
        // was missed.
        if spot == Spot::Details && state.map.as_deref() == Some(map) {
            let was_old = std::mem::take(&mut state.map_is_old);
            drop(state);
            if was_old {
                refresh(app);
            }
            return Sighting::Known;
        }
        let sighting = state.sightings.see(map, Instant::now());
        if sighting != Sighting::New {
            return sighting;
        }
        state.map = Some(map.to_owned());
        state.map_is_old = false;
        state.in_match = true;
        let open = state.settings.auto_open;
        let announcement = state.visible.announce(open);
        if announcement.is_some() {
            // Nobody pressed a key, so this may be the first time that the
            // screen with the game matters.
            state.screen_point = game.and_then(ActiveWindow::center).or(state.screen_point);
        }
        announcement
    };
    refresh(app);
    end_later(app, announcement);
    Sighting::New
}

/// A match may have started without its map being found, so the last map may be
/// the wrong one.
fn on_missed(app: &AppHandle) {
    let overlay = app.state::<Overlay>();
    {
        let mut state = overlay.lock();
        state.map_is_old = state.in_match;
    }
    refresh(app);
}

/// The match is over. Its map would be wrong in the next one.
fn on_over(app: &AppHandle) {
    {
        let overlay = app.state::<Overlay>();
        let mut state = overlay.lock();
        state.map = None;
        state.map_is_old = false;
        state.in_match = false;
        state.sightings = Sightings::default();
        state.visible.match_over();
    }
    refresh(app);
}

fn on_press(app: &AppHandle, press: KeyPress) {
    match press {
        KeyPress::Map => toggle_map(app),
        KeyPress::Settings if app.state::<Overlay>().lock().visible.settings() => {
            hide_settings(app)
        }
        KeyPress::Settings => open_settings(app),
    }
}

fn create_window(app: &AppHandle, label: &str) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("{label}.html").into()))
        .title(NAME)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        // Linux doesn't let the app change the size of a fixed window either.
        .resizable(cfg!(target_os = "linux"))
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .focusable(label == SETTINGS)
        .build()
}

fn setup(app: &AppHandle) -> tauri::Result<()> {
    let settings_file = app.path().app_config_dir()?.join("settings.json");
    let settings = Settings::load(&settings_file);

    let handle = app.clone();
    let keys = Keys::start(move |press| on_press(&handle, press));
    let settings_key_taken = !keys.bind(&settings.map_key, &settings.settings_key);
    let menu = TrayMenu::create(app, settings.language)?;
    let state = State {
        settings,
        settings_key_taken,
        ..State::default()
    };
    app.manage(Overlay {
        settings_file,
        keys,
        menu,
        state: Mutex::new(state),
    });

    let map = create_window(app, MAP)?;
    // Clicks on the map go through to the game. Linux can't do this before the
    // window is shown, and only development uses it there.
    if cfg!(not(target_os = "linux")) {
        map.set_ignore_cursor_events(true)?;
    }

    let handle = app.clone();
    create_window(app, SETTINGS)?.on_window_event(move |event| {
        // Alt+F4 closes the settings, not the app.
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            hide_settings(&handle);
        }
    });
    let (asked, found) = (app.clone(), app.clone());
    let (missed, over) = (app.clone(), app.clone());
    let readable = platform::start_reader(
        move |spot, area| wants_reading(&asked, spot, area),
        move |spot, map| on_map(&found, spot, map),
        move || on_missed(&missed),
        move || on_over(&over),
    );
    app.state::<Overlay>().lock().readable = readable;

    // Shows a first-time player that the app is running and which keys it uses.
    open_settings(app);
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            open_settings(app)
        }))
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_settings,
            commands::choose_map,
            commands::choosing_key,
            commands::close_settings,
            commands::quit
        ])
        .setup(|app| Ok(setup(app.handle())?))
        .run(tauri::generate_context!())
        .expect("the overlay could not start");
}
