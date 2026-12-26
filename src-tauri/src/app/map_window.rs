//! Shows, moves and hides the map window.

use super::{after, Overlay, MAP};
use crate::platform;
use overlay_core::layout::{glide, Rect, MAP_CLOSING};
use std::{
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// How long the map takes to move to another corner.
const GLIDE: Duration = Duration::from_millis(280);

/// Brings the map window to its new place. Runs on the main thread.
pub(super) fn move_map(app: &AppHandle, from: Option<Rect>, target: Option<Rect>, moves: u32) {
    let Some(target) = target else {
        after(app, MAP_CLOSING, move |app| {
            if app.state::<Overlay>().lock().map_moves != moves {
                return;
            }
            if let Some(window) = app.get_webview_window(MAP) {
                let _ = platform::hide(&window);
            }
            let overlay = app.state::<Overlay>();
            let mut state = overlay.lock();
            state.map_window = None;
            state.map_area = None;
        });
        return;
    };
    match from {
        // Only the place changes, so the window can glide there.
        Some(from) if (from.width, from.height) == (target.width, target.height) => {
            let (app, start) = (app.clone(), Instant::now());
            thread::spawn(move || {
                while start.elapsed() < GLIDE + Duration::from_millis(20) {
                    let _ = app.clone().run_on_main_thread({
                        let app = app.clone();
                        move || {
                            let done = start.elapsed().as_secs_f64() / GLIDE.as_secs_f64();
                            put_map(&app, glide(from, target, done), moves);
                        }
                    });
                    thread::sleep(Duration::from_millis(8));
                }
            });
        }
        _ => put_map(app, target, moves),
    }
}

/// Shows the map window at a place, unless it should be somewhere else by now.
fn put_map(app: &AppHandle, rect: Rect, moves: u32) {
    {
        let overlay = app.state::<Overlay>();
        let mut state = overlay.lock();
        if state.map_moves != moves || state.map_window == Some(rect) {
            return;
        }
        state.map_window = Some(rect);
    }
    if let Some(window) = app.get_webview_window(MAP) {
        let _ = platform::show(&window, rect, false);
    }
}
