//! Moves the map window to its new place.

use super::{on_main_thread, Parts, MAP};
use crate::platform;
use overlay_core::overlay::Move;
use std::{
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// How long the map takes to move to another corner.
const GLIDE: Duration = Duration::from_millis(280);

/// Runs on the main thread.
pub(super) fn move_map(app: &AppHandle, way: Move) {
    if !way.glides() {
        put_map(app, way, 1.0);
        return;
    }
    let (app, start) = (app.clone(), Instant::now());
    thread::spawn(move || {
        while start.elapsed() < GLIDE + Duration::from_millis(20) {
            on_main_thread(&app, move |app| {
                let done = start.elapsed().as_secs_f64() / GLIDE.as_secs_f64();
                put_map(app, way, done);
            });
            thread::sleep(Duration::from_millis(8));
        }
    });
}

fn put_map(app: &AppHandle, way: Move, done: f64) {
    let place = app.state::<Parts>().overlay().step(way, done);
    if let (Some(place), Some(window)) = (place, app.get_webview_window(MAP)) {
        let _ = platform::show(&window, place, false);
    }
}
