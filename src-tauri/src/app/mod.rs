//! Connects the parts of the overlay: tells `overlay_core::overlay` what
//! happens, and carries out what it decides.

mod commands;
mod map_window;
mod tray;

use self::{map_window::move_map, tray::TrayMenu};
use crate::platform::{self, ActiveWindow, KeyPress, Keys};
use overlay_core::{
    layout::Rect,
    overlay::{drawer, Action, Active, Overlay},
    settings::Settings,
};
use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    thread,
    time::Instant,
};
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

const NAME: &str = "DBD Overlay";
const MAP: &str = "map";
const SETTINGS: &str = "settings";

struct Parts {
    settings_file: PathBuf,
    keys: Keys,
    menu: TrayMenu,
    overlay: Mutex<Overlay<ActiveWindow>>,
}

impl Parts {
    /// Nothing may wait for another thread while it holds this.
    fn overlay(&self) -> MutexGuard<'_, Overlay<ActiveWindow>> {
        self.overlay.lock().unwrap()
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
        Action::MoveMap(way) => move_map(app, way),
        Action::HideMap => hide(app, MAP),
        Action::ShowSettings => on_main_thread(app, show_settings),
        Action::HideSettings => hide(app, SETTINGS),
        Action::ResumeKeys => app.state::<Parts>().keys.pause(false),
        Action::Activate(window) => on_main_thread(app, move |_| window.activate()),
        Action::TranslateMenu(language) => app.state::<Parts>().menu.translate(language),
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

/// Redraws both windows and shows, moves or hides the map.
fn redraw(app: &AppHandle) {
    let parts = app.state::<Parts>();
    let screen = screen(app);
    let action = parts.overlay().lay_out(screen);
    let view = parts.overlay().view();
    let _ = app.emit("state", view);
    if let Some(action) = action {
        act(app, action);
    }
}

fn show_settings(app: &AppHandle) {
    if let (Some(window), Some((bounds, scale))) = (app.get_webview_window(SETTINGS), screen(app)) {
        let _ = platform::show(&window, drawer(bounds, scale), true);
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
    let active = active();
    tell(app, |overlay| match press {
        KeyPress::Map => overlay.press_map_key(active),
        KeyPress::Settings => overlay.press_settings_key(active),
    });
}

/// Starts looking for the map on the screen.
fn start_reader(app: &AppHandle) {
    let (asked, found) = (app.clone(), app.clone());
    let (missed, over) = (app.clone(), app.clone());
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
    );
    app.state::<Parts>().overlay().set_readable(readable);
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
    app.manage(Parts {
        settings_file,
        keys,
        menu,
        overlay: Mutex::new(Overlay::new(settings, settings_key_taken)),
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
            close_settings(&handle);
        }
    });
    start_reader(app);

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
