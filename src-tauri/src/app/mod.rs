//! Connects the parts of the overlay: tells `overlay_core::overlay` what
//! happens, and carries out what it decides.

mod commands;
mod panes;
mod tray;

use self::{
    panes::{label, move_pane},
    tray::TrayMenu,
};
use crate::platform::{self, ActiveWindow, Keys};
use overlay_core::{
    keys::KeyPress,
    layout::Rect,
    overlay::{drawer, Action, Active, Overlay, Pane},
    pictures::Pictures,
    settings::Settings,
    streaks::Streaks,
};
use std::{
    io,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    thread,
    time::Instant,
};
use tauri::{
    http::{header, Response, StatusCode},
    webview::PageLoadEvent,
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent, Wry,
};

const NAME: &str = "DBD Overlay";
const MAP: &str = "map";
const TIMERS: &str = "timers";
const CROSSHAIR: &str = "crosshair";
const WIDGETS: &str = "widgets";
const SETTINGS: &str = "settings";
/// The scheme of the addresses of the player's own pictures. It is also in the
/// security rules in tauri.conf.json and in ui/maps.js.
const PICTURE: &str = "picture";

struct Parts {
    settings_file: PathBuf,
    /// Locked while it is written. That has to be done before the overlay is.
    streaks_file: Mutex<PathBuf>,
    pictures: Pictures,
    keys: Keys,
    menu: TrayMenu,
    overlay: Mutex<Overlay<ActiveWindow>>,
}

impl Parts {
    /// Nothing may wait for another thread while it holds this.
    fn overlay(&self) -> MutexGuard<'_, Overlay<ActiveWindow>> {
        self.overlay.lock().unwrap()
    }

    /// Two threads can want this at once, and the newer streaks have to stay.
    fn save_streaks(&self) -> io::Result<()> {
        let file = self.streaks_file.lock().unwrap();
        let streaks = self.overlay().streaks().clone();
        streaks.save(&file)
    }
}

/// Tells the overlay what happened, and does what it wants done about it.
fn tell(
    app: &AppHandle,
    happened: impl FnOnce(&mut Overlay<ActiveWindow>) -> Vec<Action<ActiveWindow>>,
) {
    let actions = happened(&mut app.state::<Parts>().overlay());
    for action in actions {
        act(app, action);
    }
}

fn act(app: &AppHandle, action: Action<ActiveWindow>) {
    match action {
        Action::Redraw => on_main_thread(app, redraw),
        Action::Move(way) => move_pane(app, way),
        Action::Hide(pane) => hide(app, label(pane)),
        Action::ShowSettings => on_main_thread(app, |app| place_settings(app, true)),
        Action::MoveSettings => on_main_thread(app, |app| place_settings(app, false)),
        Action::HideSettings => hide(app, SETTINGS),
        Action::ResumeKeys => app.state::<Parts>().keys.pause(false),
        Action::Activate(window) => on_main_thread(app, move |_| window.activate()),
        Action::TranslateMenu(language) => app.state::<Parts>().menu.translate(language),
        Action::SaveStreaks => {
            // Nobody could be told during a match. They still count until the
            // app is closed.
            let _ = app.state::<Parts>().save_streaks();
        }
        Action::Wait(time, timer) => {
            let app = app.clone();
            thread::spawn(move || {
                thread::sleep(time);
                // Windows are only shown there too, so none can open between the
                // decision to hide it and that.
                on_main_thread(&app, move |app| {
                    tell(app, |overlay| overlay.time_is_up(timer));
                });
            });
        }
    }
}

fn on_main_thread(app: &AppHandle, run: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || run(&handle));
}

/// Redraws all windows and shows, moves or hides those over the game.
fn redraw(app: &AppHandle) {
    let parts = app.state::<Parts>();
    let screen = screen(app);
    let actions = parts.overlay().lay_out(screen);
    let view = parts.overlay().view();
    let _ = app.emit("state", view);
    for action in actions {
        act(app, action);
    }
}

fn place_settings(app: &AppHandle, activate: bool) {
    if let (Some(window), Some((bounds, scale))) = (app.get_webview_window(SETTINGS), screen(app)) {
        let _ = platform::show(&window, drawer(bounds, scale), activate);
    }
}

fn hide(app: &AppHandle, window: &'static str) {
    on_main_thread(app, move |app| {
        if let Some(window) = app.get_webview_window(window) {
            let _ = platform::hide(&window);
        }
    });
}

/// Bounds and scale of the screen that the overlay belongs on.
fn screen(app: &AppHandle) -> Option<(Rect, f64)> {
    let point = app.state::<Parts>().overlay().screen_point();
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

fn active() -> Option<Active<ActiveWindow>> {
    platform::active_window().map(|window| Active {
        window,
        is_game: window.is_game(),
        center: window.center(),
        picture: window.picture(),
    })
}

fn open_settings(app: &AppHandle) {
    let active = active();
    tell(app, |overlay| overlay.open_settings(active));
}

fn close_settings(app: &AppHandle) {
    tell(app, Overlay::close_settings);
}

fn on_press(app: &AppHandle, press: KeyPress) {
    let (active, now) = (active(), Instant::now());
    tell(app, |overlay| match press {
        KeyPress::Map => overlay.press_map_key(active),
        KeyPress::Settings => overlay.press_settings_key(active),
        KeyPress::Crosshair => overlay.press_crosshair_key(active),
        KeyPress::Timer(timer) => overlay.press_timer_key(timer, active, now),
        KeyPress::Match(outcome) => overlay.press_match_key(outcome, active, now),
    });
}

/// Starts looking for the map on the screen.
fn start_reader(app: &AppHandle) {
    let (asked, found) = (app.clone(), app.clone());
    let (missed, over) = (app.clone(), app.clone());
    let looking = app.clone();
    let readable = platform::start_reader(
        move |spot, area| asked.state::<Parts>().overlay().wants_reading(spot, area),
        move |spot, map| {
            let active = active();
            let mut seen = None;
            tell(&found, |overlay| {
                let (sighting, actions) = overlay.see_map(spot, map, active, Instant::now());
                seen = Some(sighting);
                actions
            });
            seen.expect("the overlay was told")
        },
        move || tell(&missed, Overlay::miss_map),
        move || tell(&over, Overlay::end_match),
        move || {
            let active = active();
            tell(&looking, |overlay| overlay.see_active(active));
        },
    );
    app.state::<Parts>().overlay().set_readable(readable);
}

fn window<'a>(app: &'a AppHandle, label: &str) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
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
}

fn setup(app: &AppHandle) -> tauri::Result<()> {
    let folder = app.path().app_config_dir()?;
    let settings_file = folder.join("settings.json");
    let settings = Settings::load(&settings_file);
    let streaks_file = folder.join("streaks.json");
    let pictures = Pictures::new(folder.join("pictures"));

    let handle = app.clone();
    let keys = Keys::start(move |press| on_press(&handle, press));
    let settings_key_taken = !keys.bind(settings.bindings());
    let menu = TrayMenu::create(app, settings.language)?;
    let mut overlay = Overlay::new(settings, settings_key_taken);
    overlay.set_pictures(pictures.maps());
    overlay.set_streaks(Streaks::load(&streaks_file));
    app.manage(Parts {
        settings_file,
        streaks_file: Mutex::new(streaks_file),
        pictures,
        keys,
        menu,
        overlay: Mutex::new(overlay),
    });

    for pane in Pane::ALL {
        let handle = app.clone();
        let window = window(app, label(pane)).on_page_load(move |_, page| {
            if page.event() == PageLoadEvent::Finished {
                // Not in the middle of what the page's window is doing.
                let app = handle.clone();
                thread::spawn(move || tell(&app, |overlay| overlay.pane_loaded(pane)));
            }
        });
        let window = window.build()?;
        // Clicks on it go through to the game. Linux can't do this before the
        // window is shown, and only development uses it there.
        if cfg!(not(target_os = "linux")) {
            window.set_ignore_cursor_events(true)?;
        }
    }

    let handle = app.clone();
    let window = window(app, SETTINGS).build()?;
    window.on_window_event(move |event| {
        // Alt+F4 closes the settings, not the app.
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            close_settings(&handle);
        }
    });
    let handle = app.clone();
    platform::on_screen_change(&window, move || tell(&handle, Overlay::screen_changed))?;
    start_reader(app);

    // Shows a first-time player that the app is running and which keys it uses.
    open_settings(app);
    Ok(())
}

/// The answer to a screen that asks for the player's picture of a map.
fn picture_response(picture: Option<Vec<u8>>) -> Response<Vec<u8>> {
    let status = match picture {
        Some(_) => StatusCode::OK,
        None => StatusCode::NOT_FOUND,
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "image/png")
        // The numbers in the addresses start again with the app.
        .header(header::CACHE_CONTROL, "no-store")
        .body(picture.unwrap_or_default())
        .expect("the response is valid")
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            open_settings(app)
        }))
        .register_asynchronous_uri_scheme_protocol(PICTURE, |context, request, answer| {
            let app = context.app_handle().clone();
            thread::spawn(move || {
                let map = request.uri().path().trim_start_matches('/');
                let picture = app.state::<Parts>().pictures.read(map);
                answer.respond(picture_response(picture));
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_settings,
            commands::choose_map,
            commands::change_streaks,
            commands::save_picture,
            commands::remove_picture,
            commands::choosing_key,
            commands::close_settings,
            commands::quit
        ])
        .setup(|app| Ok(setup(app.handle())?))
        .run(tauri::generate_context!())
        .expect("the overlay could not start");
}
