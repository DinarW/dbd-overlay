//! Small panels with the player's streaks, which stay over the game, and where
//! they go on the screen.

use crate::{
    layout::{Rect, MARGIN},
    timers::{Color, FreePlace},
};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    /// The streak that is played.
    Streak,
    /// The matches won and lost.
    Score,
    /// The try to win with every killer.
    Run,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetLook {
    #[default]
    Card,
    /// Only the text and the picture.
    Plain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Widget {
    pub shown: bool,
    #[serde(default)]
    pub look: WidgetLook,
    /// Percent.
    pub size: u8,
    /// Percent.
    pub opacity: u8,
    #[serde(default)]
    pub color: Color,
    pub place: FreePlace,
}

/// The ends of the sliders in ui/widget-cards.js.
pub const WIDGET_SIZE: RangeInclusive<u8> = 50..=200;
pub const WIDGET_OPACITY: RangeInclusive<u8> = 20..=100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widgets {
    pub streak: Widget,
    pub score: Widget,
    pub run: Widget,
}

impl Default for Widgets {
    /// None is shown. There is room for all of them at the top, between the
    /// buttons of the game's menus on the left and the map on the right, and above
    /// the players in the table after a match.
    fn default() -> Self {
        let widget = |x, y| Widget {
            shown: false,
            look: WidgetLook::default(),
            size: 100,
            opacity: 100,
            color: Color::default(),
            place: FreePlace { x, y },
        };
        Self {
            streak: widget(328, 12),
            score: widget(328, 122),
            run: widget(596, 12),
        }
    }
}

impl Widgets {
    fn all(&self) -> [(WidgetKind, &Widget); 3] {
        [
            (WidgetKind::Streak, &self.streak),
            (WidgetKind::Score, &self.score),
            (WidgetKind::Run, &self.run),
        ]
    }

    pub fn get(&self, kind: WidgetKind) -> &Widget {
        match kind {
            WidgetKind::Streak => &self.streak,
            WidgetKind::Score => &self.score,
            WidgetKind::Run => &self.run,
        }
    }

    pub fn any(&self) -> bool {
        self.all().iter().any(|(_, widget)| widget.shown)
    }

    /// Brings numbers into range, and widgets that nobody moved to their first
    /// place.
    pub(crate) fn repair(&mut self) {
        let first = Self::default();
        for (widget, old_y, first) in [
            (&mut self.streak, 22, first.streak.place),
            (&mut self.score, 132, first.score.place),
            (&mut self.run, 242, first.run.place),
        ] {
            // Where they were at first before, over buttons of the game.
            if widget.place == (FreePlace { x: 13, y: old_y }) {
                widget.place = first;
            }
        }
        for widget in [&mut self.streak, &mut self.score, &mut self.run] {
            widget.size = (widget.size).clamp(*WIDGET_SIZE.start(), *WIDGET_SIZE.end());
            widget.opacity = (widget.opacity).clamp(*WIDGET_OPACITY.start(), *WIDGET_OPACITY.end());
            widget.place = widget.place.repaired();
        }
    }
}

/// Space for one widget of 100 %, in percent of the screen height, as in
/// ui/widget.css.
const WIDTH: f64 = 28.0;
const HEIGHT: f64 = 9.0;

/// Where one widget goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetPlace {
    pub kind: WidgetKind,
    pub drawn: Rect,
    /// One percent of its size on the screen, in pixels.
    pub unit: f64,
}

/// Where the widgets go.
#[derive(Clone, Debug, PartialEq)]
pub struct WidgetsPlace {
    pub window: Rect,
    pub widgets: Vec<WidgetPlace>,
}

/// The place nearest to this one that hides none of the parts of the screen that
/// are read. A widget is always there, so nothing could be read any more.
fn beside(drawn: Rect, screen: Rect, read: &[Rect]) -> Rect {
    let hides = |place: Rect| read.iter().any(|read| read.overlaps(place));
    if !hides(drawn) {
        return drawn;
    }
    let ways = read.iter().flat_map(|read| {
        [
            (drawn.x, read.y - drawn.height),
            (drawn.x, read.y + read.height),
            (read.x - drawn.width, drawn.y),
            (read.x + read.width, drawn.y),
        ]
    });
    let places = ways.map(|(x, y)| Rect { x, y, ..drawn });
    let free = places.filter(|place| place.within(screen) == *place && !hides(*place));
    let far = |place: &Rect| place.x.abs_diff(drawn.x) + place.y.abs_diff(drawn.y);
    free.min_by_key(far).unwrap_or(drawn)
}

/// Where the shown widgets go. `read` are the parts of the screen that are read,
/// and `taken` is the width that the settings cover on the left. Returns `None`
/// if no widget is shown.
pub fn place_widgets(
    screen: Rect,
    read: &[Rect],
    taken: i32,
    widgets: &Widgets,
) -> Option<WidgetsPlace> {
    let shown = widgets.all().into_iter().filter(|(_, widget)| widget.shown);
    let places = shown.map(|(kind, widget)| {
        let unit = f64::from(screen.height) / 100.0 * f64::from(widget.size) / 100.0;
        let pixels = |units: f64| (units * unit).round() as i32;
        let put = widget.place.on(screen, pixels(WIDTH), pixels(HEIGHT));
        let mut drawn = beside(put, screen, read);
        // Beside the settings, so the player sees it.
        drawn.x = drawn.x.max(screen.x + taken);
        WidgetPlace { kind, drawn, unit }
    });
    let widgets: Vec<_> = places.collect();
    let around = widgets.iter().map(|widget| widget.drawn);
    let around = around.reduce(Rect::around)?;
    let margin = (f64::from(screen.height) * MARGIN / 2.0).round() as i32;
    let window = if taken > 0 {
        // The player may be moving widgets, and the window shouldn't change then.
        Rect {
            x: screen.x + taken,
            width: screen.width - taken,
            ..screen
        }
    } else {
        around.grown(margin).within(screen)
    };
    Some(WidgetsPlace { window, widgets })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{reader::Spot, timers::free_place};

    const HD: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn all_shown() -> Widgets {
        let mut widgets = Widgets::default();
        for widget in [&mut widgets.streak, &mut widgets.score, &mut widgets.run] {
            widget.shown = true;
        }
        widgets
    }

    #[test]
    fn at_first_they_stand_clear_of_the_menus_and_the_map() {
        // 16:9, 16:10, 4:3 and 21:9.
        for (width, height) in [(1920, 1080), (1920, 1200), (1440, 1080), (3440, 1440)] {
            let screen = Rect {
                width,
                height,
                ..HD
            };
            let read = Spot::ALL.map(|spot| spot.area(screen));
            let place = place_widgets(screen, &read, 0, &all_shown()).unwrap();
            let [streak, score, run] = [0, 1, 2].map(|n| place.widgets[n].drawn);
            let what = format!("{width}x{height} {streak:?} {score:?} {run:?}");
            assert!(streak.y > 0 && run.y == streak.y, "{what}");
            assert!(score.x == streak.x && score.y > streak.y + streak.height);
            assert!(run.x >= streak.x + streak.width, "{what}");
            if width * 9 == height * 16 {
                // Measured there: the game's buttons end, its currencies start.
                assert!(streak.x * 100 > width * 27, "{what}");
                assert!((run.x + run.width) * 100 < width * 67, "{what}");
            }
            // The first player in the table after a match.
            assert!((score.y + score.height) * 100 < height * 21, "{what}");
            let around = streak.around(score).around(run);
            assert!(place.window.holds(around), "{what}");
            // The window is no larger than needed, because it is always there.
            assert!(place.window.width < around.width + height / 25);
            assert!(place.window.height < around.height + height / 25);
        }
    }

    #[test]
    fn only_widgets_that_were_not_moved_go_to_the_new_first_place() {
        let old = |y| FreePlace { x: 13, y };
        let mut widgets = Widgets::default();
        widgets.streak.place = old(22);
        widgets.score.place = old(133);
        widgets.run.place = old(242);
        widgets.repair();
        let first = Widgets::default();
        assert_eq!(widgets.streak, first.streak);
        assert_eq!(widgets.score.place, old(133));
        assert_eq!(widgets.run, first.run);
    }

    #[test]
    fn only_shown_ones_have_a_place() {
        let mut widgets = Widgets::default();
        assert_eq!(place_widgets(HD, &[], 0, &widgets), None);
        assert!(!widgets.any());
        widgets.run.shown = true;
        let place = place_widgets(HD, &[], 0, &widgets).unwrap();
        assert_eq!(place.widgets.len(), 1);
        assert_eq!(place.widgets[0].kind, WidgetKind::Run);
        assert!(widgets.any());
    }

    #[test]
    fn a_widget_never_hides_what_is_read() {
        let wide = Rect {
            width: 3440,
            height: 1440,
            ..HD
        };
        let left = Rect {
            x: -1728,
            width: 1728,
            height: 1080,
            ..HD
        };
        for screen in [HD, wide, left] {
            let read = Spot::ALL.map(|spot| spot.area(screen));
            for (x, y) in (0..=10).flat_map(|x| (0..=10).map(move |y| (x * 100, y * 100))) {
                for size in [50, 100, 200] {
                    let mut widgets = all_shown();
                    widgets.streak.place = FreePlace { x, y };
                    widgets.streak.size = size;
                    let place = place_widgets(screen, &read, 0, &widgets).unwrap();
                    let drawn = place.widgets[0].drawn;
                    let what = format!("{screen:?} {x} {y} {size} {drawn:?}");
                    assert!(screen.holds(drawn), "{what}");
                    assert!(!read.iter().any(|read| read.overlaps(drawn)), "{what}");
                    if y <= 400 {
                        let wanted = free_place(screen, drawn);
                        assert!(wanted.x.abs_diff(x) <= 1 && wanted.y.abs_diff(y) <= 1);
                    }
                }
            }
        }
    }

    #[test]
    fn beside_the_settings_the_window_stays() {
        let mut widgets = all_shown();
        let before = place_widgets(HD, &[], 500, &widgets).unwrap();
        assert!(before.widgets.iter().all(|w| w.drawn.x >= 500));
        widgets.score.place = FreePlace { x: 900, y: 0 };
        let after = place_widgets(HD, &[], 500, &widgets).unwrap();
        assert_eq!(before.window, after.window);
        assert_ne!(before.widgets, after.widgets);
    }
}
