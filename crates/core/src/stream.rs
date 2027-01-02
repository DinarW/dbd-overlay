//! The overlay for streams: a page on this computer that programs such as OBS show
//! over the picture of the game. So viewers see the overlay, but nothing else from
//! the screen.

use crate::{layout::Rect, overlay::View};
use serde::Serialize;

/// Where the page is. It always has to be the same place, because the player gives
/// the address to OBS once. Also in docs/obs-guide.md.
pub const PORT: u16 = 28714;
pub const ADDRESS: &str = "http://127.0.0.1:28714/";

/// What the page shows.
#[derive(Clone, Debug, Serialize)]
pub struct Scene {
    /// The size of the screen in pixels, and its scale.
    pub width: i32,
    pub height: i32,
    pub scale: f64,
    pub panes: Panes,
    /// What the windows over the game draw, without what is only for the settings.
    pub state: View,
}

/// Where the windows are on the screen. Nothing for those that aren't there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Panes {
    pub map: Option<Area>,
    pub timers: Option<Area>,
    pub crosshair: Option<Area>,
    pub widgets: Option<Area>,
}

/// In pixels, from the left upper corner of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub(crate) fn on(screen: Rect, window: Rect) -> Self {
        Self {
            x: window.x - screen.x,
            y: window.y - screen.y,
            width: window.width,
            height: window.height,
        }
    }
}

/// Why a request isn't answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Only reading is possible.
    Method,
    /// A website that the player visits can give its own name to this computer's
    /// address. Then the browser would let it read the answers.
    Host,
    Unreadable,
}

/// The path that a browser asks for, from the head of its request.
pub fn wanted_path(head: &str) -> Result<&str, Refusal> {
    let mut lines = head.lines();
    let mut start = lines.next().unwrap_or_default().split(' ');
    let (method, target) = (start.next(), start.next());
    let target = target.ok_or(Refusal::Unreadable)?;
    if method != Some("GET") {
        return Err(Refusal::Method);
    }
    let host = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, host)| host.trim());
    let own = ["127.0.0.1", "localhost"].map(|name| format!("{name}:{PORT}"));
    if !host.is_some_and(|host| own.iter().any(|own| own == host)) {
        return Err(Refusal::Host);
    }
    let path = target.split(['?', '#']).next().unwrap_or_default();
    path.strip_prefix('/').ok_or(Refusal::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_has_the_port() {
        assert_eq!(ADDRESS, format!("http://127.0.0.1:{PORT}/"));
    }

    #[test]
    fn reads_what_a_browser_asks_for() {
        let path = |target: &str| {
            let head = format!("GET {target} HTTP/1.1\r\nAccept: */*\r\nhost: 127.0.0.1:28714\r\n");
            wanted_path(&head).map(str::to_owned)
        };
        assert_eq!(path("/"), Ok(String::new()));
        assert_eq!(path("/maps/badham.svg?2"), Ok("maps/badham.svg".into()));
        assert_eq!(path("maps"), Err(Refusal::Unreadable));
    }

    #[test]
    fn refuses_everybody_else() {
        let refusal = |head: &str| wanted_path(head).unwrap_err();
        assert_eq!(
            refusal("POST / HTTP/1.1\r\nHost: 127.0.0.1:28714"),
            Refusal::Method
        );
        for host in [
            "evil.example:28714",
            "127.0.0.1",
            "127.0.0.1:28714.evil.example",
        ] {
            let head = format!("GET / HTTP/1.1\r\nHost: {host}");
            assert_eq!(refusal(&head), Refusal::Host);
        }
        assert_eq!(refusal("GET / HTTP/1.1"), Refusal::Host);
        assert_eq!(refusal(""), Refusal::Unreadable);
    }
}
