//! Moves the windows over the game to their new places.

use super::{on_main_thread, Parts, CROSSHAIR, MAP, TIMERS, WIDGETS};
use crate::platform;
use overlay_core::overlay::{Move, Pane};
use std::{
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// How long a pane takes to move to another corner.
const GLIDE: Duration = Duration::from_millis(280);

pub(super) fn label(pane: Pane) -> &'static str {
    match pane {
        Pane::Map => MAP,
        Pane::Timers => TIMERS,
        Pane::Crosshair => CROSSHAIR,
        Pane::Widgets => WIDGETS,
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
    }
}
