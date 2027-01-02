//! Keeps the world records up to date. Once a day, it opens the page with them in a
//! window that is never shown, reads the numbers, and closes it again.
//!
//! Like the windows in pages.rs, this one gets no access to the app. Its name must
//! not be in capabilities/default.json. All that comes back is the text that
//! `READ` returns.

use super::{tell, window_for, Parts};
use overlay_core::records::{may_open, Plan, Records, PAGE};
use std::{
    sync::mpsc::{channel, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime},
};
use tauri::{
    webview::{NewWindowResponse, PermissionResponse},
    AppHandle, Manager, WebviewUrl, WebviewWindow,
};

const WINDOW: &str = "records";
const READ: &str = include_str!("records.js");
/// These would stop the page, and nobody could see them.
const QUIET: &str =
    "for (const name of ['alert', 'confirm', 'prompt', 'print']) window[name] = () => null;";

/// How long the page can take.
const PATIENCE: Duration = Duration::from_secs(60);

pub fn start(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let mut plan = Plan::default();
        loop {
            thread::sleep(Duration::from_secs(1));
            let now = SystemTime::now();
            let known = app.state::<Parts>().overlay().wants_records().cloned();
            if !known.is_some_and(|known| plan.is_due(&known, now)) {
                continue;
            }
            let records = load(&app);
            if records.is_none() && !is_wanted(&app) {
                continue;
            }
            plan.finished(records.is_some(), SystemTime::now());
            if let Some(records) = &records {
                // If this doesn't work, they are only loaded again after the next
                // start.
                let _ = records.save(&app.state::<Parts>().records_file);
            }
            tell(&app, |overlay| overlay.take_records(records));
        }
    });
}

fn is_wanted(app: &AppHandle) -> bool {
    let parts = app.state::<Parts>();
    let overlay = parts.overlay();
    overlay.wants_records().is_some()
}

/// Returns `None` if the page doesn't come or the player doesn't want it any more.
fn load(app: &AppHandle) -> Option<Records> {
    let window = open(app)?;
    let records = read(app, &window);
    let _ = window.destroy();
    records
}

fn open(app: &AppHandle) -> Option<WebviewWindow> {
    let page = WebviewUrl::External(PAGE.parse().ok()?);
    window_for(app, WINDOW, page)
        .initialization_script(QUIET)
        .on_navigation(may_open)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .on_permission_request(|_, _| PermissionResponse::Deny)
        .build()
        .ok()
}

/// Looks again and again, because the numbers come some time after the page.
fn read(app: &AppHandle, window: &WebviewWindow) -> Option<Records> {
    let (sender, answers): (Sender<String>, Receiver<String>) = channel();
    let start = Instant::now();
    while start.elapsed() < PATIENCE && is_wanted(app) {
        let sender = sender.clone();
        let _ = window.eval_with_callback(READ, move |found| {
            let _ = sender.send(found);
        });
        thread::sleep(Duration::from_secs(1));
        let now = SystemTime::now();
        if let Some(records) = answers
            .try_iter()
            .find_map(|found| Records::read(&found, now))
        {
            return Some(records);
        }
    }
    None
}
