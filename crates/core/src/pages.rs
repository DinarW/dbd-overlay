//! Web pages that stay over the game, such as a player's stats or the song that is
//! playing. The player pastes their links. Each page gets a window of its own, as
//! many pages can't be shown inside another one.

use crate::{
    layout::Rect,
    timers::{FreePlace, WHOLE},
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
/// YouTube's smallest player, for both sides.
const LEAST_PLAYER: u16 = 200;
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
        let address = address(&self.link)?;
        Some(youtube_player(&address).unwrap_or(address))
    }

    /// Whether it is only YouTube's player. YouTube forbids to fade or to cover it.
    pub fn is_player(&self) -> bool {
        address(&self.link).is_some_and(|address| youtube_player(&address).is_some())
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
        if self.is_player() {
            self.width = self.width.max(LEAST_PLAYER);
            self.height = self.height.max(LEAST_PLAYER);
            self.cut = Cut::default();
            self.opacity = 100;
            self.ground = true;
            self.refresh = 0;
        }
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

/// Whether this is the panel that NeatQueue made for streams. It is as wide as its
/// numbers, at the top left of a page that is otherwise empty.
fn is_small_panel(address: &Url) -> bool {
    address
        .host_str()
        .is_some_and(|host| site(host) == "neatqueue.com")
        && address.path().starts_with("/overlay/")
}

/// Where YouTube has the player alone for a link to a video or to a playlist.
fn youtube_player(address: &Url) -> Option<Url> {
    let host = address.host_str()?.trim_end_matches('.');
    let (front, name) = host.split_once('.')?;
    let name = match front {
        "www" | "m" | "music" => name,
        _ => host,
    };
    let value = |wanted: &str| {
        let mut values = address.query_pairs();
        let (_, value) = values.find(|(name, _)| name == wanted)?;
        is_id(&value).then(|| value.into_owned())
    };
    let path: Vec<_> = address.path_segments()?.collect();
    let video = match (name, &path[..]) {
        // Code for embedding has it already, and its own choices for the player.
        ("youtube.com" | "youtube-nocookie.com", ["embed", id, ..]) if is_id(id) => {
            let mut address = address.clone();
            address.set_scheme("https").ok()?;
            address.set_host(Some(&format!("www.{name}"))).ok()?;
            return Some(address);
        }
        ("youtube.com", ["watch", ..]) => value("v"),
        ("youtube.com", ["playlist", ..]) => None,
        ("youtube.com", ["shorts" | "live" | "v", id, ..]) | ("youtu.be", [id, ..]) => {
            is_id(id).then(|| id.to_string())
        }
        _ => return None,
    };
    // Nobody else can open the videos that a player saved for later or liked.
    let list = value("list").filter(|list| !["WL", "LL"].contains(&list.as_str()));
    let id = match (&video, &list) {
        (Some(video), _) => video,
        (None, Some(_)) => "videoseries",
        (None, None) => return None,
    };
    let mut player = Url::parse(&format!("https://www.youtube.com/embed/{id}")).ok()?;
    if let Some(list) = list {
        player.query_pairs_mut().append_pair("list", &list);
    }
    let start = value("t").or_else(|| value("start"));
    if let Some(start) = start.and_then(|start| seconds(&start)) {
        player
            .query_pairs_mut()
            .append_pair("start", &start.to_string());
    }
    Some(player)
}

fn is_id(text: &str) -> bool {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    !text.is_empty() && text.chars().all(is_part)
}

/// Reads `90`, `90s` and `1h2m3s`.
fn seconds(text: &str) -> Option<u32> {
    let mut sum: u32 = 0;
    let mut number = String::new();
    for letter in text.chars() {
        let unit = match letter {
            '0'..='9' => {
                number.push(letter);
                continue;
            }
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return None,
        };
        let part = number.parse::<u32>().ok()?.checked_mul(unit)?;
        sum = sum.checked_add(part)?;
        number.clear();
    }
    let rest = if number.is_empty() {
        0
    } else {
        number.parse().ok()?
    };
    sum.checked_add(rest).filter(|sum| *sum > 0)
}

/// What one window for pages has to show.
#[derive(Clone, Debug, PartialEq)]
pub struct WantedPage {
    pub address: Url,
    /// Whether it is YouTube's player, which wants to know what program it is in, and
    /// may only play while it can be seen.
    pub is_player: bool,
    /// Where the whole page is in its window, which only shows what wasn't cut.
    pub whole: Rect,
    /// Of the page, on top of the scale of the screen.
    pub zoom: f64,
    /// Percent.
    pub opacity: u8,
    pub ground: bool,
    /// Whether what the page shows goes to its right and to its bottom edge, for one
    /// that is known to leave space there. All others keep their look.
    pub ends: Option<(bool, bool)>,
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
        let address = page.address()?;
        let is_far = |share: u16| share > WHOLE / 2;
        let ends = is_small_panel(&address).then(|| (is_far(page.place.x), is_far(page.place.y)));
        Some(Self {
            address,
            is_player: page.is_player(),
            ends,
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

/// Where the settings have room to show a page. Its height follows from the width.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Preview {
    /// In pixels from the left upper corner of the screen.
    pub x: i32,
    pub y: i32,
    pub width: i32,
}

/// Where a page goes in the settings.
pub(crate) fn place_preview(screen: Rect, page: &Page, preview: Preview) -> PlacedPage {
    let Cut {
        left,
        top,
        right,
        bottom,
    } = page.cut;
    let shown = page.width.saturating_sub(left + right).max(1);
    let unit = f64::from(preview.width.max(1)) / f64::from(shown);
    let pixels = |own: u16| (f64::from(own) * unit).round() as i32;
    let whole = Rect {
        x: -pixels(left),
        y: -pixels(top),
        width: pixels(page.width),
        height: pixels(page.height),
    };
    let drawn = Rect {
        x: screen.x + preview.x,
        y: screen.y + preview.y,
        width: preview.width.max(1),
        height: (whole.height - pixels(top) - pixels(bottom)).max(1),
    };
    PlacedPage { drawn, whole, unit }
}

/// `read` is as for `place_widgets`.
pub(crate) fn place_page(screen: Rect, read: &[Rect], page: &Page) -> PlacedPage {
    let unit = f64::from(screen.height) / 1080.0 * f64::from(page.size) / 100.0;
    let pixels = |own: u16| (f64::from(own) * unit).round() as i32;
    let [left, top, right, bottom] =
        [page.cut.left, page.cut.top, page.cut.right, page.cut.bottom].map(pixels);
    let whole = Rect {
        x: -left,
        y: -top,
        width: pixels(page.width).min(screen.width + left + right),
        height: pixels(page.height).min(screen.height + top + bottom),
    };
    let width = whole.width - left - right;
    let height = whole.height - top - bottom;
    let drawn = beside(page.place.on(screen, width, height), screen, read);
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
    fn a_youtube_link_opens_only_the_player() {
        let player = |link: &str| page(link).is_player().then(|| page(link).address());
        for (link, wanted) in [
            ("https://www.youtube.com/watch?v=aB3-_x", "aB3-_x"),
            (
                "youtube.com/watch?app=desktop&v=aB3&t=1h2m3s",
                "aB3?start=3723",
            ),
            ("https://m.youtube.com/watch?v=aB3&t=90", "aB3?start=90"),
            (
                "https://music.youtube.com/watch?v=aB3&list=RD1",
                "aB3?list=RD1",
            ),
            ("https://youtu.be/aB3?si=x%20y&t=90s", "aB3?start=90"),
            ("https://youtu.be/aB3?t=99999999999", "aB3"),
            ("https://www.youtube.com/shorts/aB3", "aB3"),
            ("https://www.youtube.com/live/aB3?si=x", "aB3"),
            (
                "https://www.youtube.com/playlist?list=PL1",
                "videoseries?list=PL1",
            ),
            // The list of one person.
            ("https://www.youtube.com/watch?v=aB3&list=WL", "aB3"),
            (
                "http://youtube.com/embed/aB3?rel=0&mute=1",
                "aB3?rel=0&mute=1",
            ),
        ] {
            let wanted = Url::parse(&format!("https://www.youtube.com/embed/{wanted}"));
            assert_eq!(player(link), Some(wanted.ok()), "{link}");
        }
        let careful = "https://www.youtube-nocookie.com/embed/aB3";
        assert_eq!(player(careful), Some(Url::parse(careful).ok()));
        for link in [
            "https://www.youtube.com/",
            "https://www.youtube.com/watch",
            "https://www.youtube.com/watch?v=a%2F..%2Fb",
            "https://www.youtube.com/playlist?list=WL",
            "https://www.youtube.com/live_chat?v=aB3",
            "https://www.youtube.com/@somebody/live",
            "https://youtu.be/",
            "https://youtube.com.example.com/watch?v=aB3",
            "https://example.com/watch?v=aB3",
        ] {
            assert_eq!(player(link), None, "{link}");
            assert_eq!(page(link).address(), address(link), "{link}");
        }
    }

    #[test]
    fn youtubes_player_is_shown_as_it_is() {
        let changed = Page {
            width: 100,
            height: 30,
            opacity: 50,
            ground: false,
            refresh: 5,
            cut: Cut {
                left: 20,
                ..Cut::default()
            },
            ..page("https://youtu.be/aB3")
        };
        let mut pages = vec![changed];
        repair(&mut pages);
        let good = Page {
            width: 200,
            height: 200,
            ..page("https://youtu.be/aB3")
        };
        assert_eq!(pages, [good]);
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
            let PlacedPage { drawn, unit, .. } = place_page(screen, &[], &page("example.com"));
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
        let read = Spot::NEEDED.map(|spot| spot.area(screen));
        let corner = |x: u16, width: u16| {
            let page = Page {
                place: FreePlace { x, y: 1000 },
                width,
                ..page("example.com")
            };
            place_page(screen, &read, &page).drawn
        };
        for x in (0..=1000).step_by(50) {
            let drawn = corner(x, 400);
            assert!(read.iter().all(|read| !read.overlaps(drawn)), "{x}");
        }
        // The bottom right corner is free.
        for width in [100, 400, 510] {
            let drawn = corner(1000, width);
            assert_eq!(
                (drawn.x + drawn.width, drawn.y + drawn.height),
                (1920, 1080)
            );
        }
    }

    #[test]
    fn only_neatqueues_panel_goes_to_the_edges() {
        let ends = |link: &str, x, y| {
            let page = Page {
                place: FreePlace { x, y },
                ..page(link)
            };
            let screen = Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            };
            let placed = place_page(screen, &[], &page);
            WantedPage::new(&page, &placed, 1.0, false, true)
                .unwrap()
                .ends
        };
        let panel = "https://www.neatqueue.com/overlay/1/2";
        assert_eq!(ends(panel, 1000, 1000), Some((true, true)));
        assert_eq!(ends(panel, 1000, 0), Some((true, false)));
        assert_eq!(
            ends("neatqueue.com/overlay/1/2", 0, 0),
            Some((false, false))
        );
        assert_eq!(ends("neatqueue.com/stats/1/2", 1000, 1000), None);
        assert_eq!(
            ends("neatqueue.com.example.com/overlay/1/2", 1000, 1000),
            None
        );
    }

    #[test]
    fn a_large_page_stays_on_the_screen() {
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
        let drawn = place_page(screen, &[], &large).drawn;
        assert_eq!((drawn.x, drawn.width, drawn.height), (0, 1280, 720));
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
        let placed = place_page(screen(3840, 2160), &[], &page);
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
        let placed = place_page(screen(1920, 1080), &[], &wide);
        assert_eq!((placed.drawn.width, placed.whole.width), (870, 1920));
    }

    #[test]
    fn the_settings_show_what_is_left_of_a_page() {
        let screen = Rect {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let page = Page {
            cut: Cut {
                left: 100,
                top: 20,
                right: 100,
                bottom: 0,
            },
            size: 50,
            ..page("example.com")
        };
        let room = Preview {
            x: 1000,
            y: 400,
            width: 300,
        };
        let placed = place_preview(screen, &page, room);
        let drawn = Rect {
            x: 2920,
            y: 400,
            width: 300,
            height: 150,
        };
        let whole = Rect {
            x: -150,
            y: -30,
            width: 600,
            height: 180,
        };
        assert_eq!((placed.drawn, placed.whole), (drawn, whole));
        assert!((placed.unit - 1.5).abs() < 1e-9);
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
