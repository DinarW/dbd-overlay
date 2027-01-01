//! The app must never touch the game: no hooks, no injected input, no access to
//! its process. Keys are observed through Raw Input, which only delivers a copy,
//! so the game still receives every key it would get without the overlay.

use overlay_core::{
    is_game_title,
    keys::{Bindings, Chord, KeyPress, Mods, PressDetector},
    layout::Rect,
};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};
use tauri::WebviewWindow;
use windows_sys::{
    w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        UI::{
            Input::{
                GetRawInputData, KeyboardAndMouse::*, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
                RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD,
            },
            Shell::{DefSubclassProc, SetWindowSubclass},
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

pub fn hide(window: &WebviewWindow) -> tauri::Result<()> {
    unsafe { ShowWindow(window.hwnd()?.0 as HWND, SW_HIDE) };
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
}

/// The thread that listens for keys.
pub struct Keys {
    commands: Sender<Command>,
    window: isize,
}

const WAKE: u32 = WM_APP;

impl Keys {
    pub fn start(on_press: impl Fn(KeyPress) + Send + 'static) -> Self {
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
            watch_keyboard(hwnd);
            let _ = send_window.send(hwnd as isize);
            Listener {
                hwnd,
                commands: receiver,
                keys: None,
                hotkeys: vec![],
            }
            .run(on_press);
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

    fn send(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            unsafe { PostMessageW(self.window as HWND, WAKE, 0, 0) };
        }
    }
}

/// Only one window per process can watch the keyboard. Tauri's event loop also
/// asks for it when it starts, so this has to run after that.
fn watch_keyboard(hwnd: HWND) {
    let keyboard = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 6,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    unsafe { RegisterRawInputDevices(&keyboard, 1, size_of::<RAWINPUTDEVICE>() as u32) };
}

struct Listener {
    hwnd: HWND,
    commands: Receiver<Command>,
    keys: Option<Bindings>,
    hotkeys: Vec<i32>,
}

impl Listener {
    fn run(mut self, on_press: impl Fn(KeyPress)) {
        let mut presses = PressDetector::default();
        let mut message: MSG = unsafe { zeroed() };
        while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
            match message.message {
                WM_HOTKEY => on_press(KeyPress::Settings),
                WM_INPUT => {
                    let event = read_key(message.lParam as HRAWINPUT);
                    if let (Some((scancode, down)), Some(keys)) = (event, &self.keys) {
                        if presses.on_key(scancode, down) {
                            let pressed = keys.pressed(scancode, held_modifiers());
                            pressed.into_iter().for_each(&on_press);
                        }
                    }
                }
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

/// Scan code of a key event and whether the key went down.
fn read_key(handle: HRAWINPUT) -> Option<(u16, bool)> {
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
    if read == u32::MAX || input.header.dwType != RIM_TYPEKEYBOARD {
        return None;
    }
    let key = unsafe { input.data.keyboard };
    let extended = u32::from(key.Flags) & RI_KEY_E0 != 0;
    let scancode = key.MakeCode | if extended { 0xE000 } else { 0 };
    Some((scancode, u32::from(key.Flags) & RI_KEY_BREAK == 0))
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
