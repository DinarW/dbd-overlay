//! The icon beside the clock and its menu.

use super::{open_settings, NAME};
use overlay_core::settings::Language;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Wry,
};

pub struct TrayMenu {
    settings: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

impl TrayMenu {
    fn labels(language: Language) -> (&'static str, &'static str) {
        match language {
            Language::En => ("Settings", "Quit"),
            Language::De => ("Einstellungen", "Beenden"),
            Language::Ru => ("Настройки", "Выход"),
        }
    }

    pub fn translate(&self, language: Language) {
        let (settings, quit) = Self::labels(language);
        let _ = self.settings.set_text(settings);
        let _ = self.quit.set_text(quit);
    }

    pub fn create(app: &AppHandle, language: Language) -> tauri::Result<Self> {
        let (settings, quit) = Self::labels(language);
        let menu = Self {
            settings: MenuItem::with_id(app, "settings", settings, true, None::<&str>)?,
            quit: MenuItem::with_id(app, "quit", quit, true, None::<&str>)?,
        };
        let mut tray = TrayIconBuilder::new()
            .tooltip(NAME)
            .menu(&Menu::with_items(app, &[&menu.settings, &menu.quit])?)
            .on_menu_event(|app, event| match event.id().as_ref() {
                "settings" => open_settings(app),
                "quit" => app.exit(0),
                _ => {}
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        tray.build(app)?;
        Ok(menu)
    }
}
