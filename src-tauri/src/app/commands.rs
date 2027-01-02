//! What the screens can ask the app to do.

use super::{pages::PageThread, stream, tell, Parts};
use crate::platform;
use overlay_core::{
    duel::DuelChange,
    keys::KeyError,
    overlay::{Overlay, View},
    pages::Preview,
    pictures::PictureError,
    settings::{SaveError, Settings},
    streaks::Change,
};
use std::time::Instant;
use tauri::{
    ipc::{InvokeBody, Request},
    AppHandle, Manager,
};

/// The same address is in ui/updates.js.
const RELEASE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");

#[tauri::command]
pub fn get_state(parts: tauri::State<Parts>) -> View {
    parts.overlay().view()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), SaveError> {
    settings.bindings().check().map_err(SaveError::Key)?;
    let mut settings = settings.repaired();
    let parts = app.state::<Parts>();
    parts.overlay().keep_browsing(&mut settings);
    let new_keys = parts.overlay().has_new_keys(&settings);
    if new_keys && !parts.keys.bind(settings.bindings()) {
        return Err(SaveError::Key(KeyError::KeyTaken));
    }
    let saved = settings.save(&parts.settings_file);
    let wanted = settings.clone();
    tell(&app, |overlay| overlay.take_settings(settings));
    stream::follow(&app, &wanted);
    saved.map_err(|_| SaveError::CouldNotSave)
}

#[tauri::command]
pub fn choose_map(app: AppHandle, map: Option<String>) {
    tell(&app, |overlay| overlay.choose_map(map));
}

/// The player says how a match went, or corrects the numbers.
#[tauri::command]
pub fn change_streaks(app: AppHandle, change: Change) -> Result<(), SaveError> {
    tell(&app, |overlay| overlay.change_streaks(change));
    let saved = app.state::<Parts>().save_streaks();
    saved.map_err(|_| SaveError::CouldNotSave)
}

/// The player corrects the 1v1.
#[tauri::command]
pub fn change_duel(app: AppHandle, change: DuelChange) {
    tell(&app, |overlay| overlay.change_duel(change, Instant::now()));
}

/// The picture is the body of the request, because it would be many times larger
/// as an argument.
#[tauri::command(async)]
pub fn save_picture(app: AppHandle, request: Request<'_>) -> Result<(), PictureError> {
    let map = request
        .headers()
        .get("map")
        .and_then(|map| map.to_str().ok());
    let (Some(map), InvokeBody::Raw(picture)) = (map, request.body()) else {
        return Err(PictureError::PictureUnusable);
    };
    app.state::<Parts>().pictures.save(map, picture)?;
    tell(&app, |overlay| overlay.take_picture(map.to_owned()));
    Ok(())
}

#[tauri::command(async)]
pub fn remove_picture(app: AppHandle, map: String) -> Result<(), PictureError> {
    app.state::<Parts>().pictures.remove(&map)?;
    tell(&app, |overlay| overlay.drop_picture(&map));
    Ok(())
}

/// The player holds something in the settings, or lets it go.
#[tauri::command]
pub fn look_through(app: AppHandle, holds: bool) {
    tell(&app, |overlay| overlay.look_through_settings(holds));
}

/// Where the settings have room for the web pages now.
#[tauri::command]
pub fn show_previews(app: AppHandle, previews: Vec<Option<Preview>>) {
    tell(&app, |overlay| overlay.show_previews(&previews));
}

/// The map's window drew a map with this width divided by its height.
#[tauri::command]
pub fn map_drawn(app: AppHandle, shape: f64) {
    tell(&app, |overlay| overlay.see_map_shape(shape));
}

/// The player wants to load a web page again.
#[tauri::command]
pub fn reload_page(pages: tauri::State<PageThread>, page: usize) {
    pages.reload(page);
}

/// The player wants to sign in to the website of a page.
#[tauri::command]
pub fn sign_in(pages: tauri::State<PageThread>, page: usize) {
    pages.sign_in(page);
}

/// The player wants to be signed out of all websites.
#[tauri::command]
pub fn sign_out(pages: tauri::State<PageThread>) {
    pages.sign_out();
}

#[tauri::command]
pub fn choosing_key(parts: tauri::State<Parts>, active: bool) {
    parts.keys.pause(active);
}

#[tauri::command]
pub fn close_settings(app: AppHandle) {
    super::close_settings(&app);
}

/// Opens the page with the newest version in the browser. Runs on the main thread,
/// where Windows is ready to start other programs.
#[tauri::command]
pub fn open_release(app: AppHandle) -> bool {
    let opened = platform::open_in_browser(RELEASE);
    if opened {
        tell(&app, Overlay::leave_settings);
    }
    opened
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
