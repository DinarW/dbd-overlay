//! What the two screens can ask the app to do.

use super::{tell, Parts};
use overlay_core::{
    keys::{check_pair, KeyError},
    overlay::View,
    settings::{SaveError, Settings},
};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn get_state(parts: tauri::State<Parts>) -> View {
    parts.overlay().view()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), SaveError> {
    check_pair(&settings.map_key, &settings.settings_key).map_err(SaveError::Key)?;
    let settings = settings.repaired();
    let parts = app.state::<Parts>();
    let new_keys = parts.overlay().has_new_keys(&settings);
    if new_keys && !parts.keys.bind(&settings.map_key, &settings.settings_key) {
        return Err(SaveError::Key(KeyError::KeyTaken));
    }
    let saved = settings.save(&parts.settings_file);
    tell(&app, |overlay| overlay.take_settings(settings));
    saved.map_err(|_| SaveError::CouldNotSave)
}

#[tauri::command]
pub fn choose_map(app: AppHandle, map: Option<String>) {
    tell(&app, |overlay| overlay.choose_map(map));
}

#[tauri::command]
pub fn choosing_key(parts: tauri::State<Parts>, active: bool) {
    parts.keys.pause(active);
}

#[tauri::command]
pub fn close_settings(app: AppHandle) {
    super::close_settings(&app);
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
