//! Keeps ReShade's preset in step with the map. The reader tells this about
//! once a second, on its own thread, so the files never hold up a window.

use super::{tell, Parts};
use crate::platform::{game_folders, WindowsDisk};
use overlay_core::reshade::ReShade;
use std::time::Instant;
use tauri::{AppHandle, Manager};

#[derive(Default)]
pub struct PresetSwitch {
    /// `None` without ReShade.
    reshade: Option<ReShade<WindowsDisk>>,
    /// The settings were open the last time. They also open with the app.
    had_settings: bool,
}

pub fn update(app: &AppHandle) {
    let parts = app.state::<Parts>();
    let (choices, map, has_settings) = {
        let overlay = parts.overlay();
        let map = overlay.map().map(str::to_owned);
        (overlay.presets().clone(), map, overlay.has_open_settings())
    };
    let known = {
        let mut switch = parts.presets.lock().unwrap();
        let just_opened = !std::mem::replace(&mut switch.had_settings, has_settings);
        if has_settings && just_opened {
            match &mut switch.reshade {
                Some(reshade) => reshade.look_again(),
                None => switch.reshade = ReShade::find(&game_folders(), WindowsDisk),
            }
        }
        switch.reshade.as_mut().map(|reshade| {
            reshade.update(&choices, map.as_deref(), Instant::now());
            reshade.known()
        })
    };
    tell(app, |overlay| overlay.see_reshade(known));
}

pub fn close(app: &AppHandle) {
    let parts = app.state::<Parts>();
    let mut switch = parts.presets.lock().unwrap();
    if let Some(reshade) = &mut switch.reshade {
        reshade.close();
    }
}
