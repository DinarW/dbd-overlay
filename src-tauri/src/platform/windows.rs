//! The app must never touch the game: no hooks, no injected input, no access to
//! its process. Keys and mouse buttons are observed through Raw Input, which only
//! delivers a copy, so the game still receives everything it would get without the
//! overlay. The mouse is only observed while a crosshair follows the throws.

use overlay_core::{
    is_game_title,
    keys::{Bindings, Chord, KeyPress, Mods, PressDetector, ThrowButton},
    layout::Rect,
};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};
use tauri::{Url, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Environment2, ICoreWebView2_2};
use windows::core::{Interface, HSTRING};
use windows_sys::{
    w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        UI::{
            Input::{
                GetRawInputData, KeyboardAndMouse::*, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
                RAWINPUTDEVICE, RAWINPUTHEADER, RAWKEYBOARD, RAWMOUSE, RIDEV_INPUTSINK,
                RIDEV_REMOVE, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
            },
            Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW},
            WindowsAndMessaging::*,
        },
    },
};

/// Handle of a window, stored as a number so it can move between threads.
#[derive(Clone, Copy)]
pub struct ActiveWindow(isize);

pub fn active_window() -> Option<ActiveWindow> {
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.is_null()).then_some(ActiveWindow(hwnd as isize))
}

impl ActiveWindow {
    fn hwnd(self) -> HWND {
        self.0 as HWND
    }

    pub fn center(self) -> Option<(i32, i32)> {
        let mut r: RECT = unsafe { zeroed() };
        let found = unsafe { GetWindowRect(self.hwnd(), &mut r) } != 0;
        found.then(|| ((r.left + r.right) / 2, (r.top + r.bottom) / 2))
    }

    /// Windows answers this from its own copy of the title, without asking the
    /// game. It would ask a window of the overlay, though, and wait for the main
    /// thread, which may be waiting for the caller.
    pub fn is_game(self) -> bool {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(self.hwnd(), &mut process) };
        if process == std::process::id() {
            return false;
        }
        let mut title = [0u16; 64];
        let length = unsafe { GetWindowTextW(self.hwnd(), title.as_mut_ptr(), title.len() as i32) };
        is_game_title(&String::from_utf16_lossy(&title[..length.max(0) as usize]))
    }

    /// Where the window's picture is on the screen, without borders.
    pub fn picture(self) -> Option<Rect> {
        let mut size: RECT = unsafe { zeroed() };
        let mut corner = POINT { x: 0, y: 0 };
        let found = unsafe {
            GetClientRect(self.hwnd(), &mut size) != 0
                && ClientToScreen(self.hwnd(), &mut corner) != 0
        };
        // A minimized window has no size.
        (found && size.right > 0 && size.bottom > 0).then_some(Rect {
            x: corner.x,
            y: corner.y,
            width: size.right,
            height: size.bottom,
        })
    }

    pub fn activate(self) {
        unsafe { SetForegroundWindow(self.hwnd()) };
    }
}

/// Tauri's own `show` takes focus away from the game, and its `set_focus` can
/// send a fake Alt key press, so both are avoided here.
pub fn show(window: &WebviewWindow, rect: Rect, activate: bool) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as HWND;
    let Rect {
        x,
        y,
        width,
        height,
    } = rect;
    unsafe {
        // Moving first lets Windows apply the target screen's scaling before
        // the final size is set.
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        if activate {
            SetForegroundWindow(hwnd);
        }
    }
    Ok(())
}

/// Opens an ordinary window in front, without Tauri's `set_focus` for the same
/// reason. The player has just clicked in the overlay, so Windows allows it.
pub fn open(window: &WebviewWindow, rect: Rect) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as HWND;
    let Rect {
        x,
        y,
        width,
        height,
    } = rect;
    unsafe {
        // As in `show`.
        SetWindowPos(hwnd, HWND_TOP, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        SetWindowPos(hwnd, HWND_TOP, x, y, width, height, SWP_SHOWWINDOW);
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

pub fn hide(window: &WebviewWindow) -> tauri::Result<()> {
    unsafe { ShowWindow(window.hwnd()?.0 as HWND, SW_HIDE) };
    Ok(())
}

/// Puts the window behind all others, where other programs can still capture it.
pub fn send_back(window: &WebviewWindow) -> tauri::Result<()> {
    const KEEP: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    unsafe { SetWindowPos(window.hwnd()?.0 as HWND, HWND_BOTTOM, 0, 0, 0, 0, KEEP) };
    Ok(())
}

/// Opens a web page in the player's own browser. Has to be called on the main
/// thread. Returns whether that worked.
pub fn open_in_browser(address: &str) -> bool {
    let address: Vec<u16> = address.encode_utf16().chain([0]).collect();
    // SAFETY: both texts end with a zero and live until the end.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            address.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    // Errors are small numbers.
    result as usize > 32
}

/// Opens a web page as if the player came `from` another one. Tauri can't do that.
pub fn visit_from(window: &WebviewWindow, address: &Url, from: &str) -> tauri::Result<()> {
    let address = HSTRING::from(address.as_str());
    let headers = HSTRING::from(format!("Referer: {from}"));
    window.with_webview(move |webview| {
        let visit = || unsafe {
            let browser: ICoreWebView2Environment2 = webview.environment().cast()?;
            let request = browser.CreateWebResourceRequest(
                &address,
                windows::core::w!("GET"),
                None,
                &headers,
            )?;
            let page: ICoreWebView2_2 = webview.controller().CoreWebView2()?.cast()?;
            page.NavigateWithWebResourceRequest(&request)
        };
        // A page that doesn't load is tried again.
        let _ = visit();
    })
}

/// Lets the player use the window, or lets clicks through to the game. Tauri can do
/// this too, but it also hides every window that wasn't shown with its own `show`.
/// Has to be called on the main thread.
pub fn take_clicks(window: &WebviewWindow, clicks: bool) -> tauri::Result<()> {
    const PASS: u32 = WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE;
    let hwnd = window.hwnd()?.0 as HWND;
    unsafe {
        let old = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let new = if clicks { old & !PASS } else { old | PASS };
        if new != old {
            SetWindowLongW(hwnd, GWL_EXSTYLE, new as i32);
            // Windows only looks at the new style after this.
            let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, keep | SWP_FRAMECHANGED);
        }
    }
    Ok(())
}

/// Calls `changed` on the main thread whenever a screen gets another size.
/// Windows tells every window about that, also hidden ones, but Tauri doesn't
/// pass it on. Has to be called on the main thread, once for the whole app.
pub fn on_screen_change(window: &WebviewWindow, changed: impl Fn() + 'static) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as HWND;
    // Kept until the app ends, as the window is.
    let changed = Box::into_raw(Box::<Callback>::new(Box::new(changed)));
    unsafe { SetWindowSubclass(hwnd, Some(watch_screen), 1, changed as usize) };
    Ok(())
}

type Callback = Box<dyn Fn()>;

unsafe extern "system" fn watch_screen(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    changed: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    if message == WM_DISPLAYCHANGE {
        let changed = unsafe { &*(changed as *const Callback) };
        changed();
    }
    result
}

enum Command {
    Bind {
        keys: Box<Bindings>,
        reply: Sender<bool>,
    },
    Pause(bool),
    WatchMouse(bool),
}

/// The thread that listens for keys, and for mouse buttons while it has to.
pub struct Keys {
    commands: Sender<Command>,
    window: isize,
}

const WAKE: u32 = WM_APP;

impl Keys {
    /// `on_button` also gets whether the button went down.
    pub fn start(
        on_press: impl Fn(KeyPress) + Send + 'static,
        on_button: impl Fn(ThrowButton, bool) + Send + 'static,
    ) -> Self {
        let (commands, receiver) = channel();
        let (send_window, window) = channel();
        thread::spawn(move || {
            // A hidden window that only receives messages.
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    w!("STATIC"),
                    null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    null_mut(),
                    null_mut(),
                    null(),
                )
            };
            assert!(!hwnd.is_null(), "could not create the key listener window");
            watch_device(KEYBOARD, Some(hwnd));
            let _ = send_window.send(hwnd as isize);
            Listener {
                hwnd,
                commands: receiver,
                keys: None,
                hotkeys: vec![],
            }
            .run(on_press, on_button);
        });
        let window = window.recv().expect("the key listener starts");
        Self { commands, window }
    }

    /// Switches to new keys. Returns false, keeping any old ones, if another
    /// program has reserved the settings key.
    pub fn bind(&self, keys: Bindings) -> bool {
        let (reply, answer) = channel();
        let keys = Box::new(keys);
        self.send(Command::Bind { keys, reply });
        answer.recv().unwrap_or(false)
    }

    /// Lets go of the settings key while the player is choosing a new one.
    pub fn pause(&self, paused: bool) {
        self.send(Command::Pause(paused));
    }

    pub fn watch_mouse(&self, watched: bool) {
        self.send(Command::WatchMouse(watched));
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            unsafe { PostMessageW(self.window as HWND, WAKE, 0, 0) };
        }
    }
}

/// Numbers of devices in the HID standard.
const KEYBOARD: u16 = 6;
const MOUSE: u16 = 2;

/// Sends a copy of what a device reports to this window, or to none. Only one
/// window per process can get it. Tauri's event loop also asks for it when it
/// starts, so this has to run after that.
fn watch_device(device: u16, window: Option<HWND>) {
    let device = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: device,
        dwFlags: if window.is_some() {
            RIDEV_INPUTSINK
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: window.unwrap_or(null_mut()),
    };
    unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) };
}

struct Listener {
    hwnd: HWND,
    commands: Receiver<Command>,
    keys: Option<Bindings>,
    hotkeys: Vec<i32>,
}

impl Listener {
    fn run(mut self, on_press: impl Fn(KeyPress), on_button: impl Fn(ThrowButton, bool)) {
        let mut presses = PressDetector::default();
        let mut message: MSG = unsafe { zeroed() };
        while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
            match message.message {
                WM_HOTKEY => on_press(KeyPress::Settings),
                WM_INPUT => match read_input(message.lParam as HRAWINPUT) {
                    Some(Report::Key(scancode, down)) => {
                        let pressed = presses.on_key(scancode, down);
                        if let Some(keys) = self.keys.as_ref().filter(|_| pressed) {
                            let pressed = keys.pressed(scancode, held_modifiers());
                            pressed.into_iter().for_each(&on_press);
                        }
                    }
                    Some(Report::Mouse(flags)) => {
                        for (flag, button, down) in BUTTONS {
                            if flags & flag != 0 {
                                on_button(button, down);
                            }
                        }
                    }
                    None => {}
                },
                WAKE => self.run_commands(),
                _ => {}
            }
            unsafe { DispatchMessageW(&message) };
        }
    }

    fn run_commands(&mut self) {
        while let Ok(command) = self.commands.try_recv() {
            match command {
                Command::Bind { keys, reply } => {
                    let free = self.reserve(&keys.settings);
                    match self.keys.clone() {
                        Some(old) if !free => {
                            self.reserve(&old.settings);
                        }
                        // At startup the other keys should work even if the
                        // settings key is taken.
                        _ => self.keys = Some(*keys),
                    }
                    let _ = reply.send(free);
                }
                Command::WatchMouse(watched) => {
                    watch_device(MOUSE, watched.then_some(self.hwnd));
                }
                Command::Pause(paused) => {
                    self.release();
                    if let (false, Some(keys)) = (paused, self.keys.clone()) {
                        self.reserve(&keys.settings);
                    }
                }
            }
        }
    }

    /// A reserved hotkey is what allows the settings window to come to the
    /// front of the game. It normally needs the exact modifiers, so the same
    /// key is also reserved with Shift and Ctrl held, as when running or
    /// crouching. Only the exact combination has to succeed.
    fn reserve(&mut self, chord: &Chord) -> bool {
        self.release();
        let Some(scancode) = chord.scancode() else {
            return false;
        };
        let key = unsafe { MapVirtualKeyW(u32::from(scancode), MAPVK_VSC_TO_VK_EX) };
        if key == 0 {
            return false;
        }
        let exact = modifier_flags(chord.mods);
        let mut wanted = vec![exact];
        for extra in [MOD_SHIFT, MOD_CONTROL, MOD_SHIFT | MOD_CONTROL] {
            if !wanted.contains(&(exact | extra)) {
                wanted.push(exact | extra);
            }
        }
        for (id, mods) in (1..).zip(wanted) {
            let reserved = unsafe { RegisterHotKey(self.hwnd, id, mods | MOD_NOREPEAT, key) } != 0;
            if reserved {
                self.hotkeys.push(id);
            } else if mods == exact {
                return false;
            }
        }
        true
    }

    fn release(&mut self) {
        for id in self.hotkeys.drain(..) {
            unsafe { UnregisterHotKey(self.hwnd, id) };
        }
    }
}

enum Report {
    /// Scan code of a key, and whether it went down.
    Key(u16, bool),
    /// What happened to the buttons of the mouse. Nothing if it was only moved.
    Mouse(u32),
}

/// What tells that a button went down or up.
const BUTTONS: [(u32, ThrowButton, bool); 4] = [
    (RI_MOUSE_RIGHT_BUTTON_DOWN, ThrowButton::Power, true),
    (RI_MOUSE_RIGHT_BUTTON_UP, ThrowButton::Power, false),
    (RI_MOUSE_LEFT_BUTTON_DOWN, ThrowButton::Attack, true),
    (RI_MOUSE_LEFT_BUTTON_UP, ThrowButton::Attack, false),
];

fn read_input(handle: HRAWINPUT) -> Option<Report> {
    let mut input: RAWINPUT = unsafe { zeroed() };
    let mut size = size_of::<RAWINPUT>() as u32;
    let read = unsafe {
        GetRawInputData(
            handle,
            RID_INPUT,
            (&raw mut input).cast(),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if read == u32::MAX {
        return None;
    }
    match input.header.dwType {
        RIM_TYPEKEYBOARD => Some(read_key(unsafe { input.data.keyboard })),
        RIM_TYPEMOUSE => Some(read_mouse(unsafe { input.data.mouse })),
        _ => None,
    }
}

fn read_mouse(mouse: RAWMOUSE) -> Report {
    Report::Mouse(u32::from(unsafe {
        mouse.Anonymous.Anonymous.usButtonFlags
    }))
}

fn read_key(key: RAWKEYBOARD) -> Report {
    let extended = u32::from(key.Flags) & RI_KEY_E0 != 0;
    let scancode = key.MakeCode | if extended { 0xE000 } else { 0 };
    Report::Key(scancode, u32::from(key.Flags) & RI_KEY_BREAK == 0)
}

fn held_modifiers() -> Mods {
    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    Mods {
        ctrl: held(VK_CONTROL),
        alt: held(VK_MENU),
        shift: held(VK_SHIFT),
    }
}

fn modifier_flags(mods: Mods) -> HOT_KEY_MODIFIERS {
    let mut flags = 0;
    if mods.ctrl {
        flags |= MOD_CONTROL;
    }
    if mods.alt {
        flags |= MOD_ALT;
    }
    if mods.shift {
        flags |= MOD_SHIFT;
    }
    flags
}
