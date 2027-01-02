//! Web pages that stay over the game, such as a player's stats or the song that is
//! playing. The player pastes their links. Each page gets a window of its own, as
//! many pages can't be shown inside another one.

use crate::{
    layout::Rect,
    timers::FreePlace,
    widgets::{beside, WIDGET_OPACITY},
};
use serde::{Deserialize, Serialize};
use std::{ops::RangeInclusive, time::Duration};
use url::{Host, Url};

/// Every page takes the memory of a browser tab. All of these are also in
/// ui/pages-tab.js.
pub const MOST_PAGES: usize = 4;
/// Letters. Links that were made for one player can be long.
pub const LONGEST_LINK: usize = 2000;
/// What the page takes for the size of its window, in its own pixels.
pub const PAGE_WIDTH: RangeInclusive<u16> = 100..=1920;
pub const PAGE_HEIGHT: RangeInclusive<u16> = 30..=1080;
/// What has to be left of the width and of the height when the player cuts a page.
pub const LEAST_LEFT: (u16, u16) = (40, 20);
/// Percent.
pub const PAGE_SIZE: RangeInclusive<u8> = 20..=200;
/// Minutes until the page is loaded again. 0 is never.
pub const REFRESH: [u8; 4] = [0, 1, 5, 15];

fn yes() -> bool {
    true
}

fn whole() -> u8 {
    100
}

/// How much of each side of a page isn't shown, in the page's own pixels. The page
/// itself doesn't notice, so the rest keeps its look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cut {
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

impl Cut {
    fn repair(&mut self, width: u16, height: u16) {
        let fit = |near: &mut u16, far: &mut u16, most: u16| {
            *near = (*near).min(most);
            *far = (*far).min(most - *near);
        };
        fit(&mut self.left, &mut self.right, width - LEAST_LEFT.0);
        fit(&mut self.top, &mut self.bottom, height - LEAST_LEFT.1);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    #[serde(default = "yes")]
    pub shown: bool,
    /// As the player pasted it.
    pub link: String,
    pub width: u16,
    pub height: u16,
    #[serde(default)]
    pub cut: Cut,
    /// Percent. The page is as large as on a screen of 1080 lines at 100.
    #[serde(default = "whole")]
    pub size: u8,
    /// Percent.
    #[serde(default = "whole")]
    pub opacity: u8,
    /// Whether the page keeps its own background.
    #[serde(default = "yes")]
    pub ground: bool,
    #[serde(default)]
    pub refresh: u8,
    pub place: FreePlace,
    /// How far the player scrolled, in the page's own pixels. The app fills it in,
    /// and the settings on the screen don't know it.
    #[serde(default)]
    pub scroll: (u32, u32),
}

impl Page {
    /// Where the page is, if the link leads to one.
    pub fn address(&self) -> Option<Url> {
        address(&self.link)
    }

    fn repair(&mut self) {
        self.link = self.link.trim().chars().take(LONGEST_LINK).collect();
        self.width = self.width.clamp(*PAGE_WIDTH.start(), *PAGE_WIDTH.end());
        self.height = self.height.clamp(*PAGE_HEIGHT.start(), *PAGE_HEIGHT.end());
        self.cut.repair(self.width, self.height);
        self.size = self.size.clamp(*PAGE_SIZE.start(), *PAGE_SIZE.end());
        self.opacity = (self.opacity).clamp(*WIDGET_OPACITY.start(), *WIDGET_OPACITY.end());
        if !REFRESH.contains(&self.refresh) {
            self.refresh = 0;
        }
        self.place = self.place.repaired();
    }
}

/// Brings numbers into range, and leaves out what is too much.
pub(crate) fn repair(pages: &mut Vec<Page>) {
    pages.truncate(MOST_PAGES);
    pages.iter_mut().for_each(Page::repair);
}

/// Reads a link to a web page. People often copy one without its beginning.
fn address(link: &str) -> Option<Url> {
    let link = link.trim();
    let address = match Url::parse(link) {
        Ok(address) if may_open(&address) => address,
        // `localhost:8080/song` looks like an address of the kind `localhost`.
        _ if !link.contains("://") => Url::parse(&format!("https://{link}")).ok()?,
        _ => return None,
    };
    // A word alone isn't a link. Programs that tell the song run on this computer.
    let is_host = match address.host()? {
        Host::Domain(name) => name.contains('.') || name == "localhost",
        Host::Ipv4(_) | Host::Ipv6(_) => true,
    };
    (is_host && may_open(&address)).then_some(address)
}

/// Whether a window for pages may go to this address, where the page can also send
/// it. Never to the overlay's own screens, which are at such addresses.
pub fn may_open(address: &Url) -> bool {
    let is_web = matches!(address.scheme(), "http" | "https");
    let name = address.host_str().unwrap_or_default();
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    is_web && !name.is_empty() && !name.ends_with(".localhost")
}

/// Where the website of a page starts, which is where players sign in.
pub fn start_of(address: &Url) -> Url {
    let mut start = address.clone();
    start.set_path("/");
    start.set_query(None);
    start.set_fragment(None);
    start
}

/// Whether two addresses belong to the same website, such as `music.example.com`
/// and `login.example.com`. If that isn't sure, they don't.
pub fn same_site(one: &Url, other: &Url) -> bool {
    match (one.host(), other.host()) {
        (Some(Host::Domain(one)), Some(Host::Domain(other))) => site(one) == site(other),
        (one, other) => one.is_some() && one == other,
    }
}

/// The part of the name that somebody registered: `example.com` or `example.co.uk`.
fn site(name: &str) -> &str {
    let name = name.trim_end_matches('.');
    let parts: Vec<_> = name.rsplitn(4, '.').collect();
    let many = match parts[..] {
        // Names as short as `co` mostly belong to a country.
        [country, short, ..] if country.len() == 2 && short.len() <= 3 => 3,
        _ => 2,
    };
    let length: usize = parts.iter().take(many).map(|part| part.len() + 1).sum();
    &name[(name.len() + 1).saturating_sub(length)..]
}

/// What one window for pages has to show.
#[derive(Clone, Debug, PartialEq)]
pub struct WantedPage {
    pub address: Url,
    /// Where the whole page is in its window, which only shows what wasn't cut.
    pub whole: Rect,
    /// Of the page, on top of the scale of the screen.
    pub zoom: f64,
    /// Percent.
    pub opacity: u8,
    pub ground: bool,
    pub scroll: (u32, u32),
    /// The player can click and scroll in it. Otherwise the game gets that.
    pub clicks: bool,
    /// When to load it again.
    pub refresh: Option<Duration>,
    /// Whether it is on the screen, unless it is still loading.
    pub seen: bool,
}

impl WantedPage {
    /// `scale` is the one of the screen.
    pub(crate) fn new(
        page: &Page,
        placed: &PlacedPage,
        scale: f64,
        clicks: bool,
        seen: bool,
    ) -> Option<Self> {
        let refresh = Duration::from_secs(60 * u64::from(page.refresh));
        Some(Self {
            address: page.address()?,
            whole: placed.whole,
            zoom: placed.unit / scale,
            opacity: page.opacity,
            ground: page.ground,
            scroll: page.scroll,
            clicks,
            refresh: (!refresh.is_zero()).then_some(refresh),
            seen,
        })
    }
}

/// How a page is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageState {
    /// It is switched off, or it isn't a link.
    #[default]
    Off,
    WrongLink,
    Loading,
    Shown,
    /// It didn't load, and the overlay tries again.
    NotFound,
}

/// Where a page goes.
pub(crate) struct PlacedPage {
    /// What is left of it on the screen.
    pub drawn: Rect,
    /// See `WantedPage`.
    pub whole: Rect,
    /// How many pixels of the screen one of its own gets.
    pub unit: f64,
}

/// `read` and `taken` are as for `place_widgets`.
pub(crate) fn place_page(screen: Rect, read: &[Rect], taken: i32, page: &Page) -> PlacedPage {
    let unit = f64::from(screen.height) / 1080.0 * f64::from(page.size) / 100.0;
    let pixels = |own: u16| (f64::from(own) * unit).round() as i32;
    let [left, top, right, bottom] =
        [page.cut.left, page.cut.top, page.cut.right, page.cut.bottom].map(pixels);
    let whole = Rect {
        x: -left,
        y: -top,
        width: pixels(page.width).min(screen.width - taken + left + right),
        height: pixels(page.height).min(screen.height + top + bottom),
    };
    let width = whole.width - left - right;
    let height = whole.height - top - bottom;
    let mut drawn = beside(page.place.on(screen, width, height), screen, read);
    // Beside the settings, so the player sees it.
    drawn.x = drawn.x.max(screen.x + taken);
    PlacedPage { drawn, whole, unit }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::reader::Spot;

    pub(crate) fn page(link: &str) -> Page {
        Page {
            shown: true,
            link: link.into(),
            width: 400,
            height: 120,
            cut: Cut::default(),
            size: 100,
            opacity: 100,
            ground: true,
            refresh: 0,
            place: FreePlace { x: 0, y: 0 },
            scroll: (0, 0),
        }
    }

    #[test]
    fn knows_links_to_web_pages() {
        for (link, wanted) in [
            ("https://example.com/a?b=c", "https://example.com/a?b=c"),
            (" example.com/song ", "https://example.com/song"),
            ("http://localhost:8080/song", "http://localhost:8080/song"),
            ("http://127.0.0.1:9000", "http://127.0.0.1:9000/"),
        ] {
            let address = address(link).map(String::from);
            assert_eq!(address.as_deref(), Some(wanted), "{link}");
        }
        for link in [
            "",
            "my stats",
            "stats",
            "https://",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "data:text/html,hello",
            "ms-settings:display",
            "steam://run/381210",
        ] {
            assert_eq!(address(link), None, "{link}");
        }
    }

    #[test]
    fn never_opens_the_overlays_own_screens() {
        for link in [
            "http://tauri.localhost/settings.html",
            "https://TAURI.localhost./settings.html",
            "http://picture.localhost/coal-tower",
            "http://ipc.localhost/quit",
            "tauri://localhost/settings.html",
        ] {
            assert_eq!(address(link), None, "{link}");
            assert!(!may_open(&Url::parse(link).unwrap()), "{link}");
        }
    }

    #[test]
    fn a_website_can_only_open_its_own_sign_in() {
        let url = |host: &str| Url::parse(&format!("https://{host}/a?b=c#d")).unwrap();
        for (one, other, same) in [
            ("music.example.com", "login.example.com", true),
            ("example.com", "login.eu.example.com", true),
            ("example.com", "example.com.", true),
            ("localhost", "localhost", true),
            ("127.0.0.1", "127.0.0.1", true),
            ("music.example.com", "ads.com", false),
            ("example.com", "notexample.com", false),
            ("one.co.uk", "two.co.uk", false),
            ("a.one.co.uk", "b.one.co.uk", true),
            ("127.0.0.1", "127.0.0.2", false),
            ("com", "example.com", false),
        ] {
            assert_eq!(same_site(&url(one), &url(other)), same, "{one} {other}");
            assert_eq!(same_site(&url(other), &url(one)), same, "{other} {one}");
        }
        assert_eq!(
            start_of(&url("example.com")).as_str(),
            "https://example.com/"
        );
    }

    #[test]
    fn a_page_has_the_same_look_on_every_screen() {
        for height in [1080, 1440, 2160] {
            let screen = Rect {
                x: 0,
                y: 0,
                width: height * 16 / 9,
                height,
            };
            let PlacedPage { drawn, unit, .. } = place_page(screen, &[], 0, &page("example.com"));
            let share = f64::from(height) / 1080.0;
            assert!((unit - share).abs() < 1e-9);
            assert_eq!(drawn.width, (400.0 * share).round() as i32);
            assert_eq!(drawn.height, (120.0 * share).round() as i32);
        }
    }

    #[test]
    fn a_small_page_leaves_the_maps_name_free() {
        let screen = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let read = Spot::ALL.map(|spot| spot.area(screen));
        for x in (0..=1000).step_by(50) {
            let page = Page {
                place: FreePlace { x, y: 1000 },
                ..page("example.com")
            };
            let drawn = place_page(screen, &read, 0, &page).drawn;
            assert!(read.iter().all(|read| !read.overlaps(drawn)), "{x}");
        }
    }

    #[test]
    fn a_large_page_stays_beside_the_settings() {
        let screen = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };
        let large = Page {
            width: 1920,
            height: 1080,
            size: 200,
            ..page("example.com")
        };
        let drawn = place_page(screen, &[], 500, &large).drawn;
        assert_eq!((drawn.x, drawn.width, drawn.height), (500, 780, 720));
    }

    #[test]
    fn a_cut_page_keeps_its_look() {
        let cut = Cut {
            left: 100,
            top: 20,
            right: 50,
            bottom: 40,
        };
        let page = Page {
            cut,
            size: 50,
            ..page("example.com")
        };
        let screen = |width, height| Rect {
            x: 0,
            y: 0,
            width,
            height,
        };
        let placed = place_page(screen(3840, 2160), &[], 0, &page);
        assert_eq!((placed.drawn.width, placed.drawn.height), (250, 60));
        let whole = Rect {
            x: -100,
            y: -20,
            width: 400,
            height: 120,
        };
        assert_eq!(placed.whole, whole);
        // What was cut needs no room on the screen.
        let wide = Page {
            width: 1920,
            size: 100,
            cut: Cut { left: 1000, ..cut },
            ..page
        };
        let placed = place_page(screen(1920, 1080), &[], 500, &wide);
        assert_eq!((placed.drawn.width, placed.whole.width), (870, 1920));
    }

    #[test]
    fn something_is_left_of_a_cut_page() {
        let mut pages = vec![Page {
            cut: Cut {
                left: 300,
                top: 500,
                right: 300,
                bottom: 7,
            },
            ..page("example.com")
        }];
        repair(&mut pages);
        let left = Cut {
            left: 300,
            top: 100,
            right: 60,
            bottom: 0,
        };
        assert_eq!(pages[0].cut, left);
        // Settings from before pages could be cut.
        let old = r#"{"link": "", "width": 400, "height": 120, "place": {"x": 0, "y": 0}}"#;
        let old: Page = serde_json::from_str(old).unwrap();
        assert_eq!(old.cut, Cut::default());
    }

    #[test]
    fn repairs_what_was_edited_by_hand() {
        let bad = Page {
            width: 0,
            height: 9999,
            size: 1,
            opacity: 0,
            refresh: 7,
            place: FreePlace { x: 5000, y: 3 },
            ..page(&format!(" {}", "x".repeat(LONGEST_LINK + 5)))
        };
        let mut pages = vec![bad; MOST_PAGES + 2];
        repair(&mut pages);
        assert_eq!(pages.len(), MOST_PAGES);
        let good = Page {
            width: 100,
            height: 1080,
            size: 20,
            opacity: 20,
            refresh: 0,
            place: FreePlace { x: 1000, y: 3 },
            ..page(&"x".repeat(LONGEST_LINK))
        };
        assert_eq!(pages[0], good);
    }
}
