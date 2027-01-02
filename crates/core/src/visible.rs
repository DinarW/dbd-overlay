//! Decides when the map, the name of a map that was just read, or nothing is on
//! the screen.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// What happens with the map when it was read from the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoOpen {
    /// Only its name is shown for a moment.
    Never,
    /// The map is shown for `BRIEFLY`.
    Briefly,
    /// The map stays until the player closes it.
    Stay,
}

/// How long the name of a map that was just read stays on screen.
const NAME: Duration = Duration::from_millis(2600);
/// How long the hint stays that no map is chosen.
const HINT: Duration = Duration::from_secs(5);
/// Long enough to find your way at the start of a match. The number is also in
/// ui/i18n.js.
pub const BRIEFLY: Duration = Duration::from_secs(10);

/// What the map window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    Nothing,
    Map,
    /// Only the name of the map that was just read.
    Notice,
}

/// A map was just read. Its `end` has to be called once this time is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Announcement {
    round: u32,
    pub lasts: Duration,
}

/// The map closes by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Closing {
    /// Another number means that the time starts again.
    pub round: u32,
    /// The whole time in milliseconds, counted from when the map opened.
    pub millis: u128,
}

#[derive(Default)]
pub struct Visible {
    /// Opened with the key, or left open after it was read.
    map: bool,
    settings: bool,
    /// The settings make way, so that the player sees what they change.
    see_through: bool,
    /// The announcement that is on screen now.
    announced: Option<AutoOpen>,
    /// Counts what the player and the reader do, so an old announcement can't
    /// change anything newer when it ends.
    round: u32,
}

impl Visible {
    pub fn show(&self) -> Show {
        // The settings cover the whole screen.
        if self.covered() {
            return Show::Nothing;
        }
        if self.map || self.settings {
            return Show::Map;
        }
        match self.announced {
            None => Show::Nothing,
            Some(AutoOpen::Never) => Show::Notice,
            Some(AutoOpen::Briefly | AutoOpen::Stay) => Show::Map,
        }
    }

    pub fn settings(&self) -> bool {
        self.settings
    }

    /// Whether the settings hide everything else.
    pub fn covered(&self) -> bool {
        self.settings && !self.see_through
    }

    /// The player holds something in the settings, or lets it go.
    pub fn look_through(&mut self, see_through: bool) {
        self.see_through = see_through && self.settings;
    }

    /// Whether the map closes by itself.
    pub fn closing(&self) -> Option<Closing> {
        let briefly = self.announced == Some(AutoOpen::Briefly);
        briefly.then_some(Closing {
            round: self.round,
            millis: BRIEFLY.as_millis(),
        })
    }

    /// The map key was pressed. Returns whether that changed anything.
    pub fn toggle(&mut self, may_open: bool) -> bool {
        // The settings show the map anyway, and the key may be typed there to
        // search for a map.
        if self.settings {
            return false;
        }
        // Closing always works, so the map can't get stuck on the desktop.
        let open = self.show() != Show::Map;
        if open && !may_open {
            return false;
        }
        self.map = open;
        self.forget_announcement();
        true
    }

    /// Opens or closes the settings. Returns whether that changed anything.
    pub fn set_settings(&mut self, open: bool) -> bool {
        let changed = self.settings != open;
        if changed {
            self.settings = open;
            self.see_through = false;
            self.forget_announcement();
        }
        changed
    }

    /// A map was read from the screen. Nothing has to be announced while the
    /// map is open already.
    pub fn announce(&mut self, open: AutoOpen) -> Option<Announcement> {
        if self.map || self.settings {
            return None;
        }
        self.round += 1;
        self.announced = Some(open);
        let lasts = if open == AutoOpen::Never {
            NAME
        } else {
            BRIEFLY
        };
        Some(Announcement {
            round: self.round,
            lasts,
        })
    }

    /// The map key was pressed, but there is no map. Shows a hint for a moment.
    pub fn hint(&mut self) -> Option<Announcement> {
        let announcement = self.announce(AutoOpen::Never)?;
        Some(Announcement {
            lasts: HINT,
            ..announcement
        })
    }

    /// Ends an announcement. `hides_title` tells that the map is where the next
    /// match shows its name. It can't stay there, or that name is never read.
    pub fn end(&mut self, announcement: Announcement, hides_title: bool) {
        if announcement.round != self.round {
            return;
        }
        self.map = self.announced == Some(AutoOpen::Stay) && !hides_title;
        self.announced = None;
    }

    /// The match is over, so its map isn't needed any more.
    pub fn match_over(&mut self) {
        self.map = false;
        self.forget_announcement();
    }

    fn forget_announcement(&mut self) {
        self.announced = None;
        self.round += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_opens_and_closes_the_map() {
        let mut view = Visible::default();
        assert!(!view.toggle(false), "only in the game");
        assert!(view.toggle(true));
        assert_eq!(view.show(), Show::Map);
        assert!(view.toggle(false), "closing works everywhere");
        assert_eq!(view.show(), Show::Nothing);
    }

    #[test]
    fn a_map_that_was_read_is_shown_as_the_player_wants() {
        for (open, first, later) in [
            (AutoOpen::Never, Show::Notice, Show::Nothing),
            (AutoOpen::Briefly, Show::Map, Show::Nothing),
            (AutoOpen::Stay, Show::Map, Show::Map),
        ] {
            let mut view = Visible::default();
            let announcement = view.announce(open).unwrap();
            assert_eq!(view.show(), first, "{open:?}");
            view.end(announcement, false);
            assert_eq!(view.show(), later, "{open:?}");
        }
    }

    #[test]
    fn a_map_over_the_next_title_does_not_stay() {
        let mut view = Visible::default();
        let announcement = view.announce(AutoOpen::Stay).unwrap();
        view.end(announcement, true);
        assert_eq!(view.show(), Show::Nothing);
    }

    #[test]
    fn the_key_closes_a_map_that_opened_by_itself() {
        for open in [AutoOpen::Briefly, AutoOpen::Stay] {
            let mut view = Visible::default();
            let announcement = view.announce(open).unwrap();
            assert!(view.toggle(true));
            assert_eq!(view.show(), Show::Nothing);
            // Opened again by hand, it stays when the announcement would end.
            assert!(view.toggle(true));
            view.end(announcement, true);
            assert_eq!(view.show(), Show::Map);
        }
        // With only the name on screen, the key opens the map.
        let mut view = Visible::default();
        view.announce(AutoOpen::Never);
        assert!(view.toggle(true));
        assert_eq!(view.show(), Show::Map);
    }

    #[test]
    fn the_hint_goes_away_by_itself() {
        let mut view = Visible::default();
        let hint = view.hint().unwrap();
        assert_eq!(view.show(), Show::Notice);
        view.end(hint, false);
        assert_eq!(view.show(), Show::Nothing);
        // A map that is read meanwhile opens as usual.
        let hint = view.hint().unwrap();
        let announcement = view.announce(AutoOpen::Briefly).unwrap();
        view.end(hint, false);
        assert_eq!(view.show(), Show::Map);
        view.end(announcement, false);
        assert_eq!(view.show(), Show::Nothing);
    }

    #[test]
    fn the_map_closes_when_the_match_is_over() {
        for open in [AutoOpen::Briefly, AutoOpen::Stay] {
            let mut view = Visible::default();
            let announcement = view.announce(open).unwrap();
            view.match_over();
            assert_eq!(view.show(), Show::Nothing);
            view.end(announcement, false);
            assert_eq!(view.show(), Show::Nothing);
        }
        // The settings stay open, and the map doesn't come back behind them.
        let mut view = Visible::default();
        view.toggle(true);
        view.set_settings(true);
        view.match_over();
        assert!(view.settings());
        view.set_settings(false);
        assert_eq!(view.show(), Show::Nothing);
    }

    #[test]
    fn a_newer_map_gets_its_full_time() {
        let mut view = Visible::default();
        let first = view.announce(AutoOpen::Briefly).unwrap();
        let second = view.announce(AutoOpen::Briefly).unwrap();
        view.end(first, false);
        assert_eq!(view.show(), Show::Map);
        view.end(second, false);
        assert_eq!(view.show(), Show::Nothing);
    }

    #[test]
    fn the_settings_cover_the_map_until_the_player_holds_something() {
        let mut view = Visible::default();
        view.look_through(true);
        assert_eq!(view.show(), Show::Nothing);
        view.set_settings(true);
        assert!(view.covered());
        assert_eq!(view.show(), Show::Nothing);
        view.look_through(true);
        assert_eq!(view.show(), Show::Map);
        view.look_through(false);
        assert_eq!(view.show(), Show::Nothing);
        // They were closed with the key meanwhile.
        view.look_through(true);
        view.set_settings(false);
        view.set_settings(true);
        assert!(view.covered());
    }

    #[test]
    fn nothing_is_announced_over_an_open_map_or_the_settings() {
        let mut view = Visible::default();
        view.toggle(true);
        assert_eq!(view.announce(AutoOpen::Briefly), None);
        assert_eq!(view.show(), Show::Map);

        let mut view = Visible::default();
        let announcement = view.announce(AutoOpen::Stay).unwrap();
        assert!(view.set_settings(true));
        assert!(!view.set_settings(true));
        assert!(!view.toggle(true));
        assert_eq!(view.announce(AutoOpen::Stay), None);
        view.set_settings(false);
        view.end(announcement, false);
        assert_eq!(view.show(), Show::Nothing);
    }
}
