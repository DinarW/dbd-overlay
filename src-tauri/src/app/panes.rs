//! Moves the windows over the game to their new places.

use super::{on_main_thread, Parts, CROSSHAIR, MAP, PAGES, TIMERS, WIDGETS};
use crate::platform;
use overlay_core::{
    overlay::{Move, Pane},
    pages::WantedPage,
};
use std::{
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

/// How long a pane takes to move to another corner.
const GLIDE: Duration = Duration::from_millis(280);

pub(super) fn label(pane: Pane) -> &'static str {
    match pane {
        Pane::Map => MAP,
        Pane::Timers => TIMERS,
        Pane::Crosshair => CROSSHAIR,
        Pane::Widgets => WIDGETS,
        Pane::Page(page) => PAGES[page],
    }
}

/// Runs on the main thread.
pub(super) fn move_pane(app: &AppHandle, way: Move) {
    if !way.glides() {
        put(app, way, 1.0);
        return;
    }
    let (app, start) = (app.clone(), Instant::now());
    thread::spawn(move || {
        while start.elapsed() < GLIDE + Duration::from_millis(20) {
            on_main_thread(&app, move |app| {
                let done = start.elapsed().as_secs_f64() / GLIDE.as_secs_f64();
                put(app, way, done);
            });
            thread::sleep(Duration::from_millis(8));
        }
    });
}

fn put(app: &AppHandle, way: Move, done: f64) {
    let place = app.state::<Parts>().overlay().step(way, done);
    if let (Some(place), Some(window)) = (place, app.get_webview_window(label(way.pane))) {
        let _ = platform::show(&window, place, false);
        if let Pane::Page(page) = way.pane {
            // The page filled the window again if that got another size.
            fit_page(app, page);
        }
    }
}

/// Puts the whole page where its window shows what the player left of it. Runs on
/// the main thread.
pub(super) fn fit_page(app: &AppHandle, page: usize) {
    let wanted = app.state::<Parts>().overlay().wanted_page(page).cloned();
    if let (Some(WantedPage { whole, .. }), Some(window)) =
        (wanted, app.get_webview_window(PAGES[page]))
    {
        let _ = window.as_ref().set_bounds(tauri::Rect {
            position: PhysicalPosition::new(whole.x, whole.y).into(),
            size: PhysicalSize::new(whole.width as u32, whole.height as u32).into(),
        });
    }
}
