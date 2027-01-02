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
/// finish. Slightly longer than `--closing` in the styles of the screens.
pub const MAP_CLOSING: Duration = Duration::from_millis(180);
pub const SETTINGS_CLOSING: Duration = Duration::from_millis(140);

/// The size of a screen for which ui/settings.css is made, without scaling.
const SETTINGS_FOR: (f64, f64) = (1920.0, 1080.0);

/// How much larger the settings are on a screen with this scale, so that they fill
/// large screens too. Small ones have their own rules in ui/settings.css.
pub fn settings_zoom(screen: Rect, scale: f64) -> f64 {
    let (width, height) = SETTINGS_FOR;
    let fits = (f64::from(screen.width) / width).min(f64::from(screen.height) / height);
    (fits / scale).max(1.0)
}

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
/// Room for the name when the map is small, as a share of the screen height.
const MIN_WIDTH: f64 = 0.36;

/// Width of the window, as a share of the screen height. The notice has large words,
/// so it is wider than most maps.
const WINDOW_WIDTH: f64 = 0.76;

/// Where the map goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapPlace {
    /// The space for the map and its name.
    pub drawn: Rect,
    /// The part of it that the map and its name fill. Most maps are wider than high.
    pub filled: Rect,
    /// The window, which is larger by the margin so the map can slide in, and has room
    /// for the notice.
    pub window: Rect,
    /// One percent of the screen height, as a share of the window height.
    pub unit: f64,
    /// Height of the space for the name, as a share of the window height.
    pub caption: f64,
}

/// Where the map goes on a screen. `size` is its height in percent of the
/// screen height. `named` leaves space for its name. `shape` is the width of the
/// map divided by its height, if that is known.
pub fn place_map(
    screen: Rect,
    size: u8,
    position: Position,
    named: bool,
    shape: Option<f64>,
) -> MapPlace {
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
        TopLeft | Left | BottomLeft => margin,
        Top | Center | Bottom => free_x / 2,
        TopRight | Right | BottomRight => free_x - margin,
    };
    // How much of the free height is above it.
    let above = |free: i32| match position {
        TopLeft | Top | TopRight => 0,
        Left | Center | Right => free / 2,
        BottomLeft | Bottom | BottomRight => free,
    };
    let y = margin + above(free_y - 2 * margin);
    let drawn = Rect {
        x: screen.x + x,
        y: screen.y + y,
        width,
        height,
    };
    // As in ui/map.css.
    let map_height = shape.map_or(map, |shape| {
        map.min((f64::from(map) / MAP_ASPECT / shape).round() as i32)
    });
    let filled = Rect {
        y: drawn.y + above(map - map_height),
        height: map_height + caption,
        ..drawn
    };
    let around = drawn.grown(margin);
    let wide = share(WINDOW_WIDTH).clamp(around.width, screen.width.max(around.width));
    let window = Rect {
        x: match position {
            TopLeft | Left | BottomLeft => around.x,
            Top | Center | Bottom => around.x - (wide - around.width) / 2,
            TopRight | Right | BottomRight => around.x + around.width - wide,
        },
        width: wide,
        ..around
    };
    MapPlace {
        drawn,
        filled,
        window,
        unit: screen_height / 100.0 / f64::from(window.height),
        caption: f64::from(caption) / f64::from(window.height),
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
        let place = place_map(HD, 40, Position::TopRight, false, None);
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
            let place = place_map(HD, size, Position::Top, true, None);
            let unit = place.unit * f64::from(place.window.height);
            assert!((unit - 10.8).abs() < 1e-9);
        }
    }

    #[test]
    fn the_space_for_the_name_follows_the_map_size() {
        let caption = |size, named| {
            let place = place_map(HD, size, Position::Top, named, None);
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
        let r = place_map(left, 50, Position::TopLeft, false, None).drawn;
        assert_eq!((r.x, r.y), (-2560 + 29, -200 + 29));
    }

    #[test]
    fn always_stays_on_screen() {
        let tall = Rect {
            width: 1080,
            height: 1920,
            ..HD
        };
        let maps = [(15, false), (15, true), (100, false), (100, true)];
        for screen in [HD, tall] {
            for (position, (size, named)) in
                Position::ALL.iter().flat_map(|p| maps.map(|map| (*p, map)))
            {
                let r = place_map(screen, size, position, named, None).window;
                assert!(r.x >= 0 && r.y >= 0, "{position:?} {r:?}");
                assert!(right(r) <= screen.width, "{position:?} {r:?}");
                assert!(r.y + r.height <= screen.height, "{position:?} {r:?}");
            }
        }
    }

    #[test]
    fn the_settings_fill_large_screens() {
        let zoom = |width, height, scale| {
            let screen = Rect {
                width,
                height,
                ..HD
            };
            settings_zoom(screen, scale)
        };
        assert_eq!(zoom(1920, 1080, 1.0), 1.0);
        assert_eq!(zoom(3840, 2160, 1.0), 2.0);
        assert_eq!(zoom(3840, 2160, 2.0), 1.0);
        // With both, it is always as on a screen with 1080 rows.
        assert_eq!(zoom(3840, 2160, 1.5) * 1.5, 2.0);
        assert_eq!(zoom(3440, 1440, 1.0), 1440.0 / 1080.0);
        // What is small stays readable.
        assert_eq!(zoom(1920, 1080, 1.5), 1.0);
        assert_eq!(zoom(1280, 720, 1.0), 1.0);
    }

    #[test]
    fn a_wide_map_leaves_space_free() {
        let wide = |position| place_map(HD, 30, position, true, Some(1.8));
        for (position, y) in [
            (Position::TopRight, 22),
            (Position::Right, 437),
            (Position::BottomRight, 853),
        ] {
            let MapPlace { drawn, filled, .. } = wide(position);
            assert_eq!((filled.y, filled.height), (y, 164 + 41), "{position:?}");
            assert!(drawn.holds(filled));
        }
        // Without a shape, and with a narrow one, it may need all of it.
        for shape in [None, Some(0.8)] {
            let place = place_map(HD, 30, Position::TopRight, true, shape);
            assert_eq!(place.filled, place.drawn);
        }
    }

    #[test]
    fn a_glide_starts_and_ends_exactly() {
        let from = place_map(HD, 40, Position::TopRight, false, None).window;
        let to = place_map(HD, 40, Position::BottomLeft, false, None).window;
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
