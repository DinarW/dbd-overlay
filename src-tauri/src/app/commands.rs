//! What the two screens can ask the app to do.

use super::{hide_settings, refresh, Overlay, View};
use overlay_core::{
    keys::{check_pair, KeyError},
    maps,
    settings::{SaveError, Settings},
};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn get_state(overlay: tauri::State<Overlay>) -> View {
    overlay.view()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), SaveError> {
    check_pair(&settings.map_key, &settings.settings_key).map_err(SaveError::Key)?;
    let settings = settings.repaired();
    let overlay = app.state::<Overlay>();
    let (keys_changed, language_changed) = {
        let state = overlay.lock();
        let old = &state.settings;
        let keys_changed =
            old.map_key != settings.map_key || old.settings_key != settings.settings_key;
        (keys_changed, old.language != settings.language)
    };
    if keys_changed && !overlay.keys.bind(&settings.map_key, &settings.settings_key) {
        return Err(SaveError::Key(KeyError::KeyTaken));
    }
    if language_changed {
        overlay.menu.translate(settings.language);
    }
    let saved = settings.save(&overlay.settings_file);
    {
        let mut state = overlay.lock();
        state.settings = settings;
        state.settings_key_taken &= !keys_changed;
    }
    refresh(&app);
    saved.map_err(|_| SaveError::CouldNotSave)
}

#[tauri::command]
pub fn choose_map(app: AppHandle, map: Option<String>) {
    {
        let overlay = app.state::<Overlay>();
        let mut state = overlay.lock();
        state.map = map.filter(|id| maps::exists(id));
        state.map_is_old = false;
    }
    refresh(&app);
}

#[tauri::command]
pub fn choosing_key(overlay: tauri::State<Overlay>, active: bool) {
    overlay.keys.pause(active);
}

#[tauri::command]
pub fn close_settings(app: AppHandle) {
    hide_settings(&app);
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
