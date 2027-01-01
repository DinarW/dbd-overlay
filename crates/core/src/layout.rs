use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[cfg(test)]
impl Position {
    pub(crate) const ALL: [Position; 9] = {
        use Position::*;
        [
            TopLeft,
            Top,
            TopRight,
            Left,
            Center,
            Right,
            BottomLeft,
            Bottom,
            BottomRight,
        ]
    };
}

/// How long a window stays after it was closed, so its closing animation can
/// finish. Slightly longer than `--closing` in ui/map.css, ui/timers.css and
/// ui/settings.css.
pub const MAP_CLOSING: Duration = Duration::from_millis(180);
pub const DRAWER_CLOSING: Duration = Duration::from_millis(260);

/// A rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// The smallest rectangle that holds both.
    pub fn around(self, other: Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }

    /// The same rectangle with a border of this width around it.
    pub(crate) fn grown(self, border: i32) -> Rect {
        Rect {
            x: self.x - border,
            y: self.y - border,
            width: self.width + 2 * border,
            height: self.height + 2 * border,
        }
    }

    /// The part of it that is in the other one.
    pub(crate) fn within(self, other: Rect) -> Rect {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        Rect {
            x,
            y,
            width: (self.x + self.width).min(other.x + other.width) - x,
            height: (self.y + self.height).min(other.y + other.height) - y,
        }
    }

    #[cfg(test)]
    pub(crate) fn holds(self, other: Rect) -> bool {
        self.around(other) == self
    }

    pub fn overlaps(self, other: Rect) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

/// Height of the space for a callout map divided by its width.
const MAP_ASPECT: f64 = 1.1;
/// Gap to the screen edge, as a share of the screen height.
pub(crate) const MARGIN: f64 = 0.02;
/// Space for the map's name below it, as a share of the map's height.
const CAPTION: f64 = 0.125;
/// Limits for that space, as shares of the screen height. The name stays
/// readable below a small map and doesn't get huge below a large one.
const CAPTION_LIMITS: (f64, f64) = (0.028, 0.075);
/// Room for the notice when the map is small, as a share of the screen height.
const MIN_WIDTH: f64 = 0.36;

/// Where the map goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapPlace {
    /// The space for the map and its name.
    pub drawn: Rect,
    /// The window, which is larger by the margin so the map can slide in.
    pub window: Rect,
    /// One percent of the screen height, as a share of the window height.
    pub unit: f64,
    /// Height of the space for the name, as a share of the window height.
    pub caption: f64,
}

/// Where the map goes on a screen. `size` is its height in percent of the
/// screen height. `named` leaves space for its name. `taken` is the width that
/// the settings cover on the left.
pub fn place_map(screen: Rect, size: u8, position: Position, named: bool, taken: i32) -> MapPlace {
    use Position::*;
    let screen_height = f64::from(screen.height);
    let share = |part: f64| (screen_height * part).round() as i32;
    let size = f64::from(size) / 100.0;
    let margin = share(MARGIN);
    let caption = if named {
        share((size * CAPTION).clamp(CAPTION_LIMITS.0, CAPTION_LIMITS.1))
    } else {
        0
    };
    let map = share(size).min(screen.height - 2 * margin - caption);
    let height = map + caption;
    let width = ((f64::from(map) / MAP_ASPECT).round() as i32)
        .max(share(MIN_WIDTH))
        .min(screen.width - 2 * margin);
    let (free_x, free_y) = (screen.width - width, screen.height - height);
    let x = match position {
        TopLeft | Left | BottomLeft => taken + margin,
        Top | Center | Bottom => (taken + free_x) / 2,
        TopRight | Right | BottomRight => free_x - margin,
    }
    .min(free_x - margin);
    let y = match position {
        TopLeft | Top | TopRight => margin,
        Left | Center | Right => free_y / 2,
        BottomLeft | Bottom | BottomRight => free_y - margin,
    };
    let drawn = Rect {
        x: screen.x + x,
        y: screen.y + y,
        width,
        height,
    };
    let window = drawn.grown(margin);
    MapPlace {
        drawn,
        window,
        unit: screen_height / 100.0 / f64::from(window.height),
        caption: f64::from(caption) / f64::from(window.height),
    }
}

/// The settings: a drawer along the left edge, never wider than half the screen.
pub fn place_drawer(screen: Rect, width: f64) -> Rect {
    Rect {
        width: (width.round() as i32).min(screen.width / 2),
        ..screen
    }
}

/// A place on the way from one to the other, fast at first and slow at the
/// end. `done` runs from 0 to 1.
pub fn glide(from: Rect, to: Rect, done: f64) -> Rect {
    let done = 1.0 - (1.0 - done.clamp(0.0, 1.0)).powi(3);
    let between = |a: i32, b: i32| a + (f64::from(b - a) * done).round() as i32;
    Rect {
        x: between(from.x, to.x),
        y: between(from.y, to.y),
        ..to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn right(r: Rect) -> i32 {
        r.x + r.width
    }

    #[test]
    fn default_spot_is_the_top_right_corner() {
        let place = place_map(HD, 40, Position::TopRight, false, 0);
        assert_eq!(
            place.drawn,
            Rect {
                x: 1505,
                y: 22,
                width: 393,
                height: 432
            }
        );
        assert_eq!((place.window.y, right(place.window)), (0, 1920));
    }

    #[test]
    fn the_unit_is_one_percent_of_the_screen_height() {
        for size in [15, 40, 95] {
            let place = place_map(HD, size, Position::Top, true, 0);
            let unit = place.unit * f64::from(place.window.height);
            assert!((unit - 10.8).abs() < 1e-9);
        }
    }

    #[test]
    fn the_space_for_the_name_follows_the_map_size() {
        let caption = |size, named| {
            let place = place_map(HD, size, Position::Top, named, 0);
            (place.caption * f64::from(place.window.height)).round() as i32
        };
        assert_eq!([15, 40, 95].map(|size| caption(size, true)), [30, 54, 81]);
        assert_eq!([15, 40, 95].map(|size| caption(size, false)), [0; 3]);
    }

    #[test]
    fn follows_a_second_screen_left_of_the_first() {
        let left = Rect {
            x: -2560,
            y: -200,
            width: 2560,
            height: 1440,
        };
        let r = place_map(left, 50, Position::TopLeft, false, 0).drawn;
        assert_eq!((r.x, r.y), (-2560 + 29, -200 + 29));
    }

    #[test]
    fn always_stays_on_screen() {
        let tall = Rect {
            width: 1080,
            height: 1920,
            ..HD
        };
        let screens = [(HD, 0), (HD, 750), (tall, 0), (tall, 540)];
        let maps = [(15, false), (15, true), (100, false), (100, true)];
        for (screen, taken) in screens {
            for (position, (size, named)) in
                Position::ALL.iter().flat_map(|p| maps.map(|map| (*p, map)))
            {
                let r = place_map(screen, size, position, named, taken).window;
                assert!(r.x >= 0 && r.y >= 0, "{position:?} {r:?}");
                assert!(right(r) <= screen.width, "{position:?} {r:?}");
                assert!(r.y + r.height <= screen.height, "{position:?} {r:?}");
            }
        }
    }

    #[test]
    fn the_map_makes_room_for_the_settings() {
        let drawer = place_drawer(HD, 500.0);
        assert_eq!((drawer.width, drawer.height), (500, 1080));
        for position in Position::ALL {
            let r = place_map(HD, 95, position, true, drawer.width).drawn;
            assert!(!r.overlaps(drawer), "{position:?} {r:?}");
        }
        let beside = place_map(HD, 40, Position::TopRight, false, drawer.width);
        assert_eq!(beside, place_map(HD, 40, Position::TopRight, false, 0));
    }

    #[test]
    fn the_drawer_leaves_half_the_screen() {
        let small = Rect {
            width: 900,
            height: 600,
            ..HD
        };
        assert_eq!(place_drawer(small, 500.0).width, 450);
    }

    #[test]
    fn a_glide_starts_and_ends_exactly() {
        let from = place_map(HD, 40, Position::TopRight, false, 0).window;
        let to = place_map(HD, 40, Position::BottomLeft, false, 0).window;
        assert_eq!(glide(from, to, 0.0), from);
        assert_eq!(glide(from, to, 1.0), to);
        assert_eq!(glide(from, to, 7.0), to);
        let middle = glide(from, to, 0.5);
        assert!(middle.x < from.x && middle.x > to.x);
    }

    #[test]
    fn touching_edges_do_not_overlap() {
        let a = Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        assert!(a.overlaps(Rect {
            x: 9,
            y: 9,
            width: 5,
            height: 5
        }));
        assert!(!a.overlaps(Rect {
            x: 10,
            y: 0,
            width: 5,
            height: 5
        }));
    }
}
