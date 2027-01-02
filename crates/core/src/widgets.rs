//! Small panels with the player's streaks or a 1v1, which stay over the game, and
//! where they go on the screen.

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
    /// The timer for a 1v1.
    Duel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetLook {
    /// A bright edge on the left. 0.0.3 called it `card`.
    #[default]
    #[serde(alias = "card")]
    Edge,
    /// Slanted plates beside the killer.
    Plates,
    /// One low line.
    Strip,
    /// A circle around the killer that fills up.
    Ring,
    /// A mark for every win.
    Scratches,
    /// A glowing number with sparks.
    Embers,
    /// Only the words and the numbers. 0.0.3 had `plain` instead.
    #[serde(alias = "plain")]
    Line,
}

impl WidgetLook {
    pub const ALL: [Self; 7] = [
        Self::Edge,
        Self::Plates,
        Self::Strip,
        Self::Ring,
        Self::Scratches,
        Self::Embers,
        Self::Line,
    ];

    /// Those that can show matches won and lost. The others need a streak. Also
    /// in ui/widget-cards.js.
    pub const FOR_SCORE: [Self; 4] = [Self::Edge, Self::Plates, Self::Strip, Self::Line];

    /// Those of the 1v1 timer. Also in ui/duel.js.
    pub const FOR_DUEL: [Self; 3] = [Self::Strip, Self::Plates, Self::Edge];

    /// Width and height of 100 %, in percent of the screen height. Also in
    /// ui/widget.js and ui/duel.js.
    pub fn space(self, kind: WidgetKind) -> (f64, f64) {
        if kind == WidgetKind::Duel {
            return match self {
                Self::Edge => (26.0, 11.4),
                Self::Strip => (54.0, 4.2),
                _ => (44.0, 9.6),
            };
        }
        match self {
            Self::Edge => (28.0, 9.0),
            Self::Plates => (28.0, 12.5),
            Self::Strip => (36.0, 4.4),
            Self::Ring => (28.0, 11.0),
            Self::Scratches => (34.0, 9.4),
            Self::Embers => (26.0, 11.5),
            Self::Line => (37.0, 4.0),
        }
    }
}

/// What the widget of a streak shows beside the best.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Third {
    #[default]
    Goal,
    /// The longest streak that anyone had.
    Record,
    None,
}

/// When something moves on a widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Always,
    /// Only when a number changes.
    Matches,
    Off,
}

fn yes() -> bool {
    true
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
    /// Shown in place of the name of the streak, unless it is empty.
    #[serde(default)]
    pub heading: String,
    #[serde(default = "yes")]
    pub portrait: bool,
    #[serde(default = "yes")]
    pub best: bool,
    #[serde(default)]
    pub third: Third,
    /// Load the world records from the internet.
    #[serde(default)]
    pub load_records: bool,
    /// Whether it stands on a dark ground.
    #[serde(default = "yes")]
    pub ground: bool,
    #[serde(default)]
    pub motion: Motion,
    pub place: FreePlace,
}

/// The ends of the sliders in ui/widget-cards.js.
pub const WIDGET_SIZE: RangeInclusive<u8> = 50..=200;
pub const WIDGET_OPACITY: RangeInclusive<u8> = 20..=100;
/// Letters. Also in ui/widget-cards.js.
pub const LONGEST_HEADING: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widgets {
    pub streak: Widget,
    pub score: Widget,
    /// It has no heading, portrait, best, third number or motion to choose.
    pub duel: Widget,
}

impl Default for Widgets {
    /// None is shown. There is room for both at the top, between the
    /// buttons of the game's menus on the left and the map on the right, and above
    /// the players in the table after a match. The 1v1 is in the middle, because it
    /// is mostly alone.
    fn default() -> Self {
        let widget = |x, y| Widget {
            shown: false,
            look: WidgetLook::default(),
            size: 100,
            opacity: 100,
            color: Color::default(),
            heading: String::new(),
            portrait: true,
            best: true,
            third: Third::default(),
            load_records: false,
            ground: true,
            motion: Motion::default(),
            place: FreePlace { x, y },
        };
        Self {
            streak: widget(345, 12),
            score: widget(596, 12),
            duel: Widget {
                look: WidgetLook::Strip,
                ..widget(500, 12)
            },
        }
    }
}

impl Widgets {
    fn all(&self) -> [(WidgetKind, &Widget); 3] {
        [
            (WidgetKind::Streak, &self.streak),
            (WidgetKind::Score, &self.score),
            (WidgetKind::Duel, &self.duel),
        ]
    }

    pub fn get(&self, kind: WidgetKind) -> &Widget {
        match kind {
            WidgetKind::Streak => &self.streak,
            WidgetKind::Score => &self.score,
            WidgetKind::Duel => &self.duel,
        }
    }

    pub fn any(&self) -> bool {
        self.all().iter().any(|(_, widget)| widget.shown)
    }

    /// Whether the player sees what the keys for a match change.
    pub fn count_matches(&self) -> bool {
        self.streak.shown || self.score.shown
    }

    /// Brings numbers into range, and widgets that nobody moved to their first
    /// place.
    pub(crate) fn repair(&mut self) {
        let first = Self::default();
        // Where they were at first in 0.0.3. Some looks don't fit there.
        for (widget, old_y, first) in [
            (&mut self.streak, 12, first.streak.place),
            (&mut self.score, 122, first.score.place),
        ] {
            if widget.place == (FreePlace { x: 328, y: old_y }) {
                widget.place = first;
            }
        }
        if !WidgetLook::FOR_SCORE.contains(&self.score.look) {
            self.score.look = WidgetLook::default();
        }
        if !WidgetLook::FOR_DUEL.contains(&self.duel.look) {
            self.duel.look = first.duel.look;
        }
        for widget in [&mut self.streak, &mut self.score, &mut self.duel] {
            let heading = widget.heading.trim_start().chars();
            widget.heading = heading.take(LONGEST_HEADING).collect();
            widget.size = (widget.size).clamp(*WIDGET_SIZE.start(), *WIDGET_SIZE.end());
            widget.opacity = (widget.opacity).clamp(*WIDGET_OPACITY.start(), *WIDGET_OPACITY.end());
            widget.place = widget.place.repaired();
        }
    }
}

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
pub(crate) fn beside(drawn: Rect, screen: Rect, read: &[Rect]) -> Rect {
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
    // The 1v1 comes last and makes room for the others.
    let mut full = read.to_vec();
    let places = shown.map(|(kind, widget)| {
        let unit = f64::from(screen.height) / 100.0 * f64::from(widget.size) / 100.0;
        let pixels = |units: f64| (units * unit).round() as i32;
        let (width, height) = widget.look.space(kind);
        let put = widget.place.on(screen, pixels(width), pixels(height));
        let others = if kind == WidgetKind::Duel {
            &full
        } else {
            read
        };
        let mut drawn = beside(put, screen, others);
        // Beside the settings, so the player sees it.
        drawn.x = drawn.x.max(screen.x + taken);
        full.push(drawn.grown(screen.height / 100));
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
        for widget in [&mut widgets.streak, &mut widgets.score] {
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
            for look in WidgetLook::ALL {
                let mut widgets = all_shown();
                widgets.streak.look = look;
                let place = place_widgets(screen, &read, 0, &widgets).unwrap();
                let [streak, score] = [0, 1].map(|n| place.widgets[n].drawn);
                let what = format!("{width}x{height} {look:?} {streak:?} {score:?}");
                assert!(streak.y > 0 && score.y > 0, "{what}");
                if width * 9 >= height * 16 {
                    assert!(score.x >= streak.x + streak.width, "{what}");
                }
                if width * 9 == height * 16 {
                    // Measured there: the game's buttons end, its currencies start.
                    assert!(streak.x * 100 > width * 27, "{what}");
                    assert!((score.x + score.width) * 100 < width * 67, "{what}");
                }
                // The first player in the table after a match.
                assert!((streak.y + streak.height) * 100 < height * 21, "{what}");
                let around = streak.around(score);
                assert!(place.window.holds(around), "{what}");
                // The window is no larger than needed, because it is always there.
                assert!(place.window.width < around.width + height / 25);
                assert!(place.window.height < around.height + height / 25);
            }
        }
    }

    #[test]
    fn only_widgets_that_were_not_moved_go_to_the_new_first_place() {
        let old = |y| FreePlace { x: 328, y };
        let mut widgets = Widgets::default();
        widgets.streak.place = old(12);
        widgets.score.place = old(123);
        widgets.repair();
        assert_eq!(widgets.streak, Widgets::default().streak);
        assert_eq!(widgets.score.place, old(123));
    }

    #[test]
    fn widgets_of_0_0_3_are_still_there() {
        let widget = |look| {
            format!(
                r#"{{"shown": true, "look": "{look}", "size": 120, "opacity": 90,
                    "color": "blue", "place": {{"x": 5, "y": 6}}}}"#
            )
        };
        let (card, plain) = (widget("card"), widget("plain"));
        let saved = format!(r#"{{"streak": {card}, "score": {plain}, "run": {card}}}"#);
        let mut widgets: Widgets = serde_json::from_str(&saved).unwrap();
        widgets.repair();
        let Widgets { streak, score, .. } = widgets;
        assert_eq!(
            (streak.look, score.look),
            (WidgetLook::Edge, WidgetLook::Line)
        );
        assert_eq!((streak.size, streak.place), (120, FreePlace { x: 5, y: 6 }));
        assert!(streak.shown && streak.ground && streak.portrait && streak.best);
    }

    #[test]
    fn what_players_choose_is_brought_into_range() {
        let mut widgets = Widgets::default();
        widgets.score.look = WidgetLook::Ring;
        widgets.streak.look = WidgetLook::Ring;
        widgets.streak.heading = format!("  {}", "я".repeat(30));
        widgets.repair();
        assert_eq!(widgets.score.look, WidgetLook::Edge, "it has no streak");
        assert_eq!(widgets.streak.look, WidgetLook::Ring);
        assert_eq!(widgets.streak.heading, "я".repeat(LONGEST_HEADING));
    }

    #[test]
    fn the_1v1_stands_in_the_middle_unless_another_panel_does() {
        let mut widgets = Widgets::default();
        widgets.duel.shown = true;
        let alone = place_widgets(HD, &[], 0, &widgets).unwrap().widgets[0].drawn;
        assert!(
            (alone.x * 2 + alone.width - HD.width).abs() <= 2,
            "{alone:?}"
        );
        assert!(!widgets.count_matches());
        let read = Spot::ALL.map(|spot| spot.area(HD));
        for look in WidgetLook::FOR_DUEL {
            for other in WidgetLook::ALL {
                let mut widgets = all_shown();
                widgets.streak.look = other;
                widgets.duel.look = look;
                widgets.duel.shown = true;
                let place = place_widgets(HD, &read, 0, &widgets).unwrap();
                let (duel, others) = place.widgets.split_last().unwrap();
                let what = format!("{look:?} {other:?} {duel:?}");
                assert_eq!((duel.kind, others.len()), (WidgetKind::Duel, 2));
                assert!(
                    HD.holds(duel.drawn) && duel.drawn.y < HD.height / 3,
                    "{what}"
                );
                assert!(
                    !others.iter().any(|o| o.drawn.overlaps(duel.drawn)),
                    "{what}"
                );
            }
        }
        widgets.duel.look = WidgetLook::Ring;
        widgets.repair();
        assert_eq!(widgets.duel.look, WidgetLook::Strip);
    }

    #[test]
    fn only_shown_ones_have_a_place() {
        let mut widgets = Widgets::default();
        assert_eq!(place_widgets(HD, &[], 0, &widgets), None);
        assert!(!widgets.any());
        widgets.score.shown = true;
        let place = place_widgets(HD, &[], 0, &widgets).unwrap();
        assert_eq!(place.widgets.len(), 1);
        assert_eq!(place.widgets[0].kind, WidgetKind::Score);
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
