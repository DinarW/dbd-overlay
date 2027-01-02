//! Stand-ins so the screens can be opened on a Mac or Linux computer during
//! development. Global keys only work on Windows.

use overlay_core::{
    keys::{Bindings, KeyPress, ThrowButton},
    layout::Rect,
    look::Observer,
    reader::Readable,
    reshade::Disk,
};
use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
};
use tauri::{PhysicalPosition, PhysicalSize, Url, WebviewWindow};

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

pub fn open(window: &WebviewWindow, rect: Rect) -> tauri::Result<()> {
    show(window, rect, true)
}

pub fn hide(window: &WebviewWindow) -> tauri::Result<()> {
    window.hide()
}

pub fn send_back(window: &WebviewWindow) -> tauri::Result<()> {
    hide(window)
}

pub fn open_in_browser(address: &str) -> bool {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program).arg(address).spawn().is_ok()
}

#[cfg(target_os = "linux")]
pub fn visit_from(window: &WebviewWindow, address: &Url, from: &str) -> tauri::Result<()> {
    use webkit2gtk::{URIRequest, URIRequestExt, WebViewExt};
    let (address, from) = (address.to_string(), from.to_string());
    window.with_webview(move |webview| {
        let request = URIRequest::new(&address);
        if let Some(headers) = request.http_headers() {
            headers.append("Referer", &from);
        }
        webview.inner().load_request(&request);
    })
}

#[cfg(not(target_os = "linux"))]
pub fn visit_from(window: &WebviewWindow, address: &Url, _from: &str) -> tauri::Result<()> {
    window.navigate(address.clone())
}

pub fn take_clicks(window: &WebviewWindow, clicks: bool) -> tauri::Result<()> {
    window.set_focusable(clicks)?;
    // Linux can't do this before the window is shown.
    if cfg!(not(target_os = "linux")) {
        window.set_ignore_cursor_events(!clicks)?;
    }
    Ok(())
}

pub fn on_screen_change(
    _window: &WebviewWindow,
    _changed: impl Fn() + 'static,
) -> tauri::Result<()> {
    Ok(())
}

pub fn start_reader(_observer: impl Observer + Send + 'static) -> Readable {
    Readable {
        latin: true,
        cyrillic: true,
    }
}

pub fn listen_to_pages(
    _window: &WebviewWindow,
    _take: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub struct Keys;

impl Keys {
    pub fn start(
        _on_press: impl Fn(KeyPress) + Send + 'static,
        _on_button: impl Fn(ThrowButton, bool) + Send + 'static,
    ) -> Self {
        Self
    }

    pub fn bind(&self, _keys: Bindings) -> bool {
        true
    }

    pub fn pause(&self, _paused: bool) {}

    pub fn watch_mouse(&self, _watched: bool) {}
}

pub fn game_folders() -> Vec<PathBuf> {
    vec![]
}

pub struct WindowsDisk;

impl Disk for WindowsDisk {
    fn is_busy(&self, _file: &Path) -> bool {
        false
    }

    fn point(&self, _folder: &Path, _target: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn unpoint(&self, _folder: &Path) -> io::Result<()> {
        Ok(())
    }
}
