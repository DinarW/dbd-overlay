//! Stand-ins so the screens can be opened on a Mac or Linux computer during
//! development. Global keys only work on Windows.

use overlay_core::{
    keys::{Bindings, KeyPress},
    layout::Rect,
    reader::{Readable, Sighting, Spot},
};
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Clone, Copy)]
pub struct ActiveWindow;

pub fn active_window() -> Option<ActiveWindow> {
    None
}

impl ActiveWindow {
    pub fn center(self) -> Option<(i32, i32)> {
        None
    }

    pub fn picture(self) -> Option<Rect> {
        None
    }

    pub fn is_game(self) -> bool {
        false
    }

    pub fn activate(self) {}
}

pub fn show(window: &WebviewWindow, rect: Rect, activate: bool) -> tauri::Result<()> {
    window.set_position(PhysicalPosition::new(rect.x, rect.y))?;
    window.set_size(PhysicalSize::new(rect.width as u32, rect.height as u32))?;
    window.show()?;
    if activate {
        window.set_focus()?;
    }
    Ok(())
}

pub fn hide(window: &WebviewWindow) -> tauri::Result<()> {
    window.hide()
}

pub fn on_screen_change(
    _window: &WebviewWindow,
    _changed: impl Fn() + 'static,
) -> tauri::Result<()> {
    Ok(())
}

pub fn start_reader(
    _wanted: impl Fn(Spot, Rect) -> bool + Send + 'static,
    _on_map: impl Fn(Spot, &'static str) -> Sighting + Send + 'static,
    _on_missed: impl Fn() + Send + 'static,
    _on_over: impl Fn() + Send + 'static,
    _on_look: impl Fn() + Send + 'static,
) -> Readable {
    Readable {
        latin: true,
        cyrillic: true,
    }
}

pub struct Keys;

impl Keys {
    pub fn start(_on_press: impl Fn(KeyPress) + Send + 'static) -> Self {
        Self
    }

    pub fn bind(&self, _keys: Bindings) -> bool {
        true
    }

    pub fn pause(&self, _paused: bool) {}
}
