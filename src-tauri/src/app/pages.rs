//! The windows with web pages. One thread opens them, loads them and closes them,
//! because a window can't be opened in the middle of what another one is doing.
//!
//! The pages come from strangers. They get no access to the app: Tauri only answers
//! pages from the internet whose window is in capabilities/default.json, and these
//! aren't. They also can't save files, use the microphone or open windows, except
//! the sign-in of their own website while the settings are open.

use super::{
    on_main_thread, panes::fit_page, screen, tell, window_for, Parts, NAME, PAGES, SIGN_IN,
};
use crate::platform;
use overlay_core::{
    layout::Rect,
    pages::{may_open, same_site, start_of, WantedPage, MOST_PAGES},
};
use serde_json::json;
use std::{
    sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent, PermissionResponse},
    AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

/// Styles the page and scrolls to where the player was.
const LOOK: &str = include_str!("page.js");
/// Tells what the window shows. Browsers show a page of their own if there is no
/// internet, and the last page for a moment after another one was wanted.
const PROBE: &str = "window.__overlayLeaves ? '' : location.protocol";
const LEAVE: &str = "window.__overlayLeaves = true";
/// Nothing while the page is still on its way to where the player was.
const SCROLL: &str =
    "window.__overlayScrolls ? null : [scrollX, scrollY].map((way) => Math.max(0, Math.round(way)))";

/// How long a page can take to load.
const PATIENCE: Duration = Duration::from_secs(45);
/// How long the browser takes to forget all websites.
const FORGETTING: Duration = Duration::from_secs(1);
/// When to try again after it didn't load.
const RETRY: Duration = Duration::from_secs(30);

enum Message {
    /// The overlay may want other pages by now.
    Update,
    Reload(usize),
    /// A page has finished loading. Comes with the answer to `PROBE`.
    Loaded(usize, String),
    /// Comes with the answer to `SCROLL`.
    Scrolled(usize, String),
    /// Opens the sign-in of a page's website. Without an address, its first page.
    SignIn(usize, Option<Url>),
    /// The player closed the window for that.
    SignedIn(Url),
    SignOut,
}

#[derive(Clone)]
pub struct PageThread(Sender<Message>);

impl PageThread {
    pub fn start(app: &AppHandle) -> Self {
        let (sender, messages) = channel();
        let thread = Windows {
            app: app.clone(),
            sender: sender.clone(),
            open: Default::default(),
        };
        std::thread::spawn(move || thread.run(&messages));
        Self(sender)
    }

    pub fn update(&self) {
        let _ = self.0.send(Message::Update);
    }

    pub fn reload(&self, page: usize) {
        let _ = self.0.send(Message::Reload(page));
    }

    pub fn sign_in(&self, page: usize) {
        let _ = self.0.send(Message::SignIn(page, None));
    }

    /// Forgets everything that websites have saved.
    pub fn sign_out(&self) {
        let _ = self.0.send(Message::SignOut);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Loading,
    Loaded,
    Failed,
}

struct Open {
    window: WebviewWindow,
    shown: WantedPage,
    state: State,
    /// When it got into that state.
    since: Instant,
}

impl Open {
    fn load(&mut self) {
        let _ = self.window.eval(LEAVE);
        self.go();
        self.state = State::Loading;
        self.since = Instant::now();
    }

    fn go(&self) {
        let address = self.shown.address.clone();
        let _ = if self.shown.is_player {
            // YouTube asks programs for their name at the place where browsers tell
            // from what page somebody comes, and plays nothing without it (error 153):
            // https://developers.google.com/youtube/terms/required-minimum-functionality
            let name = &self.window.config().identifier;
            platform::visit_from(&self.window, &address, &format!("https://{name}/"))
        } else {
            self.window.navigate(address)
        };
    }

    /// `start` is right after the page was loaded.
    fn dress(&self, start: bool) {
        let _ = self.window.set_zoom(self.shown.zoom);
        let _ = self.window.eval(look(&self.shown, start));
    }

    /// Lets the player use the page, or lets the game have the clicks.
    fn take_clicks(&self, app: &AppHandle) {
        let (window, clicks) = (self.window.clone(), self.shown.clicks);
        on_main_thread(app, move |_| {
            let _ = platform::take_clicks(&window, clicks);
        });
    }

    /// Whether it is time to load the page again.
    fn is_due(&self) -> bool {
        let wait = match self.state {
            State::Loading => return false,
            State::Failed => Some(RETRY),
            // Not while the player is doing something in it.
            State::Loaded => self.shown.refresh.filter(|_| !self.shown.clicks),
        };
        // Nothing is loaded while nobody could see it.
        self.shown.seen && wait.is_some_and(|wait| self.since.elapsed() >= wait)
    }
}

fn look(page: &WantedPage, start: bool) -> String {
    let values = json!({
        "opacity": page.opacity,
        "ground": page.ground,
        "ends": page.ends,
        "rests": page.is_player && !page.seen,
        "scroll": page.scroll,
        "start": start,
    });
    format!("{}({values});", LOOK.trim_end())
}

struct Windows {
    app: AppHandle,
    sender: Sender<Message>,
    open: [Option<Open>; MOST_PAGES],
}

impl Windows {
    fn run(mut self, messages: &Receiver<Message>) {
        loop {
            let is_idle = self.open.iter().all(Option::is_none);
            let wait = if is_idle {
                Duration::MAX
            } else {
                Duration::from_secs(1)
            };
            match messages.recv_timeout(wait) {
                Ok(Message::Update) => self.update(),
                Ok(Message::Reload(page)) => {
                    if let Some(open) = self.open.get_mut(page).and_then(Option::as_mut) {
                        open.load();
                    }
                }
                Ok(Message::Loaded(page, protocol)) => self.loaded(page, &protocol),
                Ok(Message::Scrolled(page, way)) => self.scrolled(page, &way),
                Ok(Message::SignIn(page, address)) => self.sign_in(page, address),
                Ok(Message::SignedIn(address)) => {
                    self.load_all(|page| same_site(page, &address));
                    tell(&self.app, |overlay| overlay.return_from_sign_in());
                }
                Ok(Message::SignOut) => self.sign_out(),
                Err(RecvTimeoutError::Timeout) => self.look_at_clock(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn update(&mut self) {
        let wanted = self.app.state::<Parts>().overlay().wanted_pages();
        for (page, wanted) in wanted.into_iter().enumerate() {
            let Some(wanted) = wanted else {
                if let Some(open) = self.open[page].take() {
                    let _ = open.window.destroy();
                }
                continue;
            };
            let Some(open) = &mut self.open[page] else {
                self.open[page] = self.create(page, wanted);
                continue;
            };
            if open.shown == wanted {
                continue;
            }
            let mut old = std::mem::replace(&mut open.shown, wanted);
            if old.whole != open.shown.whole {
                on_main_thread(&self.app, move |app| fit_page(app, page));
                old.whole = open.shown.whole;
                if old == open.shown {
                    continue;
                }
            }
            if old.clicks != open.shown.clicks {
                open.take_clicks(&self.app);
            }
            if old.address != open.shown.address {
                open.load();
                continue;
            }
            open.dress(false);
            if old.clicks && !open.shown.clicks && open.state == State::Loaded {
                let sender = self.sender.clone();
                let _ = open.window.eval_with_callback(SCROLL, move |way| {
                    let _ = sender.send(Message::Scrolled(page, way));
                });
            }
        }
    }

    fn create(&self, page: usize, wanted: WantedPage) -> Option<Open> {
        let address = if wanted.is_player {
            // See `go`.
            Url::parse("about:blank").ok()?
        } else {
            wanted.address.clone()
        };
        let address = WebviewUrl::External(address);
        let sender = self.sender.clone();
        let opener = (self.app.clone(), self.sender.clone());
        let window = window_for(&self.app, PAGES[page], address)
            // OBS finds a window by its title.
            .title(format!("{NAME} web page {}", page + 1))
            .initialization_script(look(&wanted, true))
            .on_navigation(|address| {
                may_open(address) || matches!(address.scheme(), "about" | "blob")
            })
            .on_new_window(move |address, _| {
                let (app, sender) = &opener;
                let parts = app.state::<Parts>();
                let overlay = parts.overlay();
                // Not for ads, and not during a match.
                let wanted = overlay.wanted_page(page).filter(|wanted| wanted.clicks);
                if wanted.is_some_and(|wanted| same_site(&wanted.address, &address)) {
                    let _ = sender.send(Message::SignIn(page, Some(address)));
                }
                NewWindowResponse::Deny
            })
            .on_download(|_, _| false)
            .on_permission_request(|_, _| PermissionResponse::Deny)
            .on_page_load(move |window, load| {
                let is_empty = load.url().scheme() == "about";
                if load.event() == PageLoadEvent::Finished && !is_empty {
                    let sender = sender.clone();
                    let _ = window.eval_with_callback(PROBE, move |protocol| {
                        let _ = sender.send(Message::Loaded(page, protocol));
                    });
                }
            });
        let window = window.build().ok()?;
        // Alt+F4 doesn't close it.
        window.on_window_event(|event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
            }
        });
        let open = Open {
            window,
            shown: wanted,
            state: State::Loading,
            since: Instant::now(),
        };
        if open.shown.is_player {
            open.go();
        }
        let _ = open.window.set_zoom(open.shown.zoom);
        open.take_clicks(&self.app);
        Some(open)
    }

    fn load_all(&mut self, which: impl Fn(&Url) -> bool) {
        for open in self.open.iter_mut().flatten() {
            if which(&open.shown.address) {
                open.load();
            }
        }
    }

    /// An ordinary window, so the player sees whose page it is and can move and
    /// close it. It has the cookies of the pages, so they are signed in as well.
    fn sign_in(&mut self, page: usize, address: Option<Url>) {
        let Some(open) = &self.open[page] else {
            return;
        };
        let address = address.unwrap_or_else(|| start_of(&open.shown.address));
        if !may_open(&address) {
            return;
        }
        let window = match self.app.get_webview_window(SIGN_IN) {
            Some(window) => {
                let _ = window.navigate(address);
                window
            }
            None => match self.create_sign_in(address) {
                Ok(window) => window,
                Err(_) => return,
            },
        };
        tell(&self.app, |overlay| overlay.leave_for_sign_in());
        self.save();
        on_main_thread(&self.app, move |app| {
            if let Some((bounds, scale)) = screen(app) {
                let _ = platform::open(&window, middle(bounds, scale));
            }
        });
    }

    fn create_sign_in(&self, address: Url) -> tauri::Result<WebviewWindow> {
        let site = address.clone();
        let page = WebviewUrl::External(address);
        let window = WebviewWindowBuilder::new(&self.app, SIGN_IN, page)
            .title(NAME)
            .visible(false)
            .focused(false)
            .on_navigation(|address| {
                may_open(address) || matches!(address.scheme(), "about" | "blob")
            })
            // Some websites let another one sign the player in, in a small window.
            .on_new_window(|address, _| {
                if may_open(&address) || address.scheme() == "about" {
                    NewWindowResponse::Allow
                } else {
                    NewWindowResponse::Deny
                }
            })
            .on_download(|_, _| false)
            .on_permission_request(|_, _| PermissionResponse::Deny)
            .on_page_load(|window, load| {
                // There is no address bar that could tell whose page this is.
                let host = load.url().host_str().unwrap_or_default();
                let _ = window.set_title(&format!("{}://{host} - {NAME}", load.url().scheme()));
            })
            .build()?;
        let sender = self.sender.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::Destroyed = event {
                let _ = sender.send(Message::SignedIn(site.clone()));
            }
        });
        Ok(window)
    }

    fn sign_out(&mut self) {
        let window = self.open.iter().flatten().next().map(|open| &open.window);
        let settings = self.app.get_webview_window(super::SETTINGS);
        if let Some(window) = window.or(settings.as_ref()) {
            let _ = window.clear_all_browsing_data();
        }
        std::thread::sleep(FORGETTING);
        tell(&self.app, |overlay| overlay.signed_out());
        self.save();
        self.load_all(|_| true);
    }

    /// The settings are also saved on the main thread.
    fn save(&self) {
        on_main_thread(&self.app, |app| {
            let parts = app.state::<Parts>();
            let _ = parts.overlay().settings().save(&parts.settings_file);
        });
    }

    fn loaded(&mut self, page: usize, protocol: &str) {
        // The answer is JSON.
        let protocol = protocol.trim_matches('"');
        if protocol.is_empty() {
            return;
        }
        self.finish(page, ["http:", "https:"].contains(&protocol));
    }

    fn finish(&mut self, page: usize, worked: bool) {
        let Some(open) = &mut self.open[page] else {
            return;
        };
        open.state = if worked { State::Loaded } else { State::Failed };
        open.since = Instant::now();
        if worked {
            open.dress(true);
        }
        tell(&self.app, |overlay| overlay.page_loaded(page, worked));
    }

    /// Keeps how far the player scrolled for the next time.
    fn scrolled(&self, page: usize, way: &str) {
        let Ok(Some(way)) = serde_json::from_str::<Option<(u32, u32)>>(way) else {
            return;
        };
        // The settings are also saved there.
        on_main_thread(&self.app, move |app| {
            let parts = app.state::<Parts>();
            let mut overlay = parts.overlay();
            if overlay.scroll_page(page, way) {
                let _ = overlay.settings().save(&parts.settings_file);
                app.state::<PageThread>().update();
            }
        });
    }

    fn look_at_clock(&mut self) {
        for page in 0..MOST_PAGES {
            let Some(open) = &mut self.open[page] else {
                continue;
            };
            if open.state == State::Loading && open.since.elapsed() > PATIENCE {
                self.finish(page, false);
            } else if open.is_due() {
                open.load();
            }
        }
    }
}

/// A place in the middle of a screen with this scale.
fn middle(screen: Rect, scale: f64) -> Rect {
    let side = |wanted: f64, most: i32| ((wanted * scale).round() as i32).min(most * 9 / 10);
    let (width, height) = (side(1000.0, screen.width), side(760.0, screen.height));
    Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height) / 2,
        width,
        height,
    }
}
