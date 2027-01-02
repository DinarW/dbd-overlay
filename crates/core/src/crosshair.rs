//! A crosshair for killers who throw, shoot or strike from afar, and where it
//! goes on the screen. Where the hatchets of the Huntress land was measured. For
//! all others, the overlay doesn't know it, so their crosshair starts in the middle
//! and the player moves it to where the hits land.

use crate::{layout::Rect, timers::Color};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::RangeInclusive, time::Duration};

/// The killers to choose from. The names are translated in ui/i18n.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Killer {
    Huntress,
    Springtrap,
    Clown,
    Plague,
    Unknown,
    Krasue,
    Art,
    Trickster,
    Deathslinger,
    Jason,
    Singularity,
    Artist,
    PyramidHead,
    Nemesis,
    Xenomorph,
    Dracula,
    /// Any other one.
    Other,
}

/// The values are drawn in ui/crosshair-shape.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Dot,
    Cross,
    Circle,
    /// An upright line, to turn the view the right way.
    Line,
    /// A dot with three marks below it, to aim higher at what is far away.
    Steps,
    /// Where a hatchet lands, near to far, and how far to aim ahead of a survivor
    /// who runs. It changes with the charge, see ui/landing.js. Only for the Huntress.
    Landing,
}

impl Killer {
    pub const ALL: [Killer; 17] = {
        use Killer::*;
        [
            Huntress,
            Springtrap,
            Clown,
            Plague,
            Unknown,
            Krasue,
            Art,
            Trickster,
            Deathslinger,
            Jason,
            Singularity,
            Artist,
            PyramidHead,
            Nemesis,
            Xenomorph,
            Dracula,
            Other,
        ]
    };

    /// The one for a killer of `killers`. Those who don't aim at anything have that of
    /// any other one.
    pub fn of(id: &str) -> Self {
        use Killer::*;
        match id {
            "huntress" => Huntress,
            "animatronic" => Springtrap,
            "clown" => Clown,
            "plague" => Plague,
            "unknown" => Unknown,
            "krasue" => Krasue,
            "terrifier" => Art,
            "trickster" => Trickster,
            "deathslinger" => Deathslinger,
            "slasher" => Jason,
            "singularity" => Singularity,
            "artist" => Artist,
            "executioner" => PyramidHead,
            "nemesis" => Nemesis,
            "xenomorph" => Xenomorph,
            "dark-lord" => Dracula,
            _ => Other,
        }
    }

    /// What suits the killer's power, as of game version 10.3.2. The settings
    /// offer the same, in ui/killers.js.
    pub fn shape(self) -> Shape {
        use Killer::*;
        match self {
            Huntress => Shape::Landing,
            // What they throw or spit falls on its way.
            Springtrap | Clown | Plague | Unknown | Krasue => Shape::Steps,
            // These fly straight ahead. Art has other toys too, but only his
            // handgun needs good aim.
            Art | Trickster | Deathslinger | Jason | Singularity | Other => Shape::Cross,
            // These hit everything along a line, so only the direction matters.
            Artist | PyramidHead | Nemesis | Xenomorph | Dracula => Shape::Line,
        }
    }

    /// How long the player holds the power button until a throw is at full
    /// charge, in milliseconds and without add-ons, as of game version 10.3.2.
    /// Only for killers whose crosshair can follow that. The settings start with
    /// the same, in ui/killers.js.
    pub fn charge(self) -> Option<u16> {
        match self {
            // 0.9 s until she can throw, and another second to full speed.
            Killer::Huntress => Some(1900),
            Killer::Springtrap => Some(1000),
            _ => None,
        }
    }

    /// Whether the attack button ends the throw that the player holds.
    pub(crate) fn attack_ends_throw(self, charged: bool) -> bool {
        match self {
            // He throws with it, but not before the axe is ready.
            Killer::Springtrap => charged,
            // The Huntress puts the hatchet away.
            _ => true,
        }
    }
}

/// What a crosshair looks like and where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crosshair {
    pub shape: Shape,
    /// Percent.
    pub size: u8,
    /// Percent.
    pub opacity: u8,
    pub color: Color,
    /// How far it is right of the middle and below it, in thousandths of the
    /// height of the game's picture. So it fits every resolution.
    pub x: i16,
    pub y: i16,
    /// Only show it while the player holds the power button, with marks that
    /// close in until the throw is at full charge.
    #[serde(default)]
    pub follows: bool,
    /// How long that takes, in milliseconds. Add-ons and new versions of the game
    /// change it. Zero for killers whose crosshair can't follow.
    #[serde(default)]
    pub charge: u16,
    /// Whether `Shape::Landing` has the marks for survivors who run.
    #[serde(default = "yes")]
    pub sides: bool,
    /// The killer's field of view in the game's settings, in degrees.
    /// `Shape::Landing` needs it.
    #[serde(default = "widest")]
    pub fov: u8,
}

fn yes() -> bool {
    true
}

fn widest() -> u8 {
    *FOV.end()
}

/// The ends of the sliders in ui/killers.js, and how far the crosshair can be
/// moved there.
pub const CROSSHAIR_SIZE: RangeInclusive<u8> = 50..=250;
pub const CROSSHAIR_OPACITY: RangeInclusive<u8> = 20..=100;
pub const CHARGE: RangeInclusive<u16> = 500..=3000;
/// The ends of the slider in the game.
pub const FOV: RangeInclusive<u8> = 87..=103;
pub const FARTHEST: i16 = 200;

impl Crosshair {
    /// The one that a killer has until the player changes it.
    pub fn of(killer: Killer) -> Self {
        Self {
            shape: killer.shape(),
            size: 100,
            opacity: 100,
            color: Color::White,
            x: 0,
            y: 0,
            follows: false,
            charge: killer.charge().unwrap_or(0),
            sides: true,
            fov: widest(),
        }
    }

    /// Brings numbers into range.
    pub(crate) fn repair(&mut self, killer: Killer) {
        let (size, opacity) = (CROSSHAIR_SIZE, CROSSHAIR_OPACITY);
        self.size = self.size.clamp(*size.start(), *size.end());
        self.opacity = self.opacity.clamp(*opacity.start(), *opacity.end());
        self.x = self.x.clamp(-FARTHEST, FARTHEST);
        self.y = self.y.clamp(-FARTHEST, FARTHEST);
        self.fov = self.fov.clamp(*FOV.start(), *FOV.end());
        if self.shape == Shape::Landing && killer != Killer::Huntress {
            self.shape = killer.shape();
        }
        self.follows &= killer.charge().is_some();
        self.charge = match killer.charge() {
            // Was saved before crosshairs could follow a throw.
            Some(usual) if self.charge == 0 => usual,
            Some(_) => self.charge.clamp(*CHARGE.start(), *CHARGE.end()),
            None => 0,
        };
    }

    /// Whether it changes while the player holds a throw.
    pub(crate) fn moves(&self) -> bool {
        self.follows || self.shape == Shape::Landing
    }

    pub(crate) fn charge_time(&self) -> Duration {
        Duration::from_millis(self.charge.into())
    }

    /// Where it goes in the game's picture.
    pub fn place(&self, picture: Rect) -> CrosshairPlace {
        let height = f64::from(picture.height);
        let unit = height / 100.0 * f64::from(self.size) / 100.0;
        let moved = |by: i16| (f64::from(by) / 1000.0 * height).round() as i32;
        let x = picture.x + picture.width / 2 + moved(self.x);
        let y = picture.y + picture.height / 2 + moved(self.y);
        // An even size, so that the middle is between two pixels like that of
        // the picture.
        let around = |half: f64| {
            let half = half.ceil() as i32;
            Rect {
                x: x - half,
                y: y - half,
                width: 2 * half,
                height: 2 * half,
            }
        };
        let marks = if self.follows { MARKS_REACH } else { 0.0 };
        let mut reach = self.shape.reach().max(marks) * unit;
        if self.shape == Shape::Landing {
            // These places don't change with the size of the marks.
            let half = f64::from(self.fov).to_radians() / 2.0;
            reach += FARTHEST_AHEAD * height * 8.0 / 9.0 / half.tan();
        }
        CrosshairPlace {
            drawn: around(reach),
            window: around(reach.max(SMALLEST * height)),
            unit,
        }
    }
}

/// The crosshairs that the player changed. The others are as `Crosshair::of`.
pub type Crosshairs = BTreeMap<Killer, Crosshair>;

impl Shape {
    /// Space from its middle to each side, in percent of the screen height.
    fn reach(self) -> f64 {
        match self {
            Shape::Dot => 0.6,
            Shape::Cross | Shape::Circle => 1.8,
            Shape::Line => 3.8,
            Shape::Steps => 6.4,
            // Only the marks themselves, see `place`.
            Shape::Landing => 2.0,
        }
    }
}

/// The same for the marks beside it that close in, before they do.
const MARKS_REACH: f64 = 4.8;

/// How far to aim ahead of a survivor who runs straight across, at most: 4 metres
/// for every 25 that the hatchet flies.
const FARTHEST_AHEAD: f64 = 4.0 / 25.0;

/// Half of the smallest window, as a share of the screen height. Windows makes
/// smaller ones wider, to 136 pixels at the usual scale and more at others, and
/// the crosshair would no longer be in the middle.
const SMALLEST: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrosshairPlace {
    pub drawn: Rect,
    /// Has the same middle and is often larger.
    pub window: Rect,
    /// One percent of its size on the screen, in pixels.
    pub unit: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Spot;

    const HD: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn middle(rect: Rect) -> (i32, i32) {
        (rect.x + rect.width / 2, rect.y + rect.height / 2)
    }

    #[test]
    fn starts_exactly_in_the_middle_of_the_picture() {
        let in_a_window = Rect {
            x: -1500,
            y: 131,
            width: 1280,
            height: 720,
        };
        for killer in Killer::ALL {
            for picture in [HD, in_a_window] {
                for size in CROSSHAIR_SIZE {
                    let crosshair = Crosshair {
                        size,
                        ..Crosshair::of(killer)
                    };
                    let place = crosshair.place(picture);
                    assert_eq!(middle(place.window), middle(picture), "{killer:?}");
                    assert_eq!(middle(place.drawn), middle(picture), "{killer:?}");
                    assert!(place.window.holds(place.drawn));
                    assert_eq!(place.window.width % 2, 0);
                    assert!(place.window.width >= 136);
                }
            }
        }
    }

    #[test]
    fn is_moved_by_the_same_part_of_every_picture() {
        let crosshair = Crosshair {
            x: -10,
            y: 100,
            ..Crosshair::of(Killer::Huntress)
        };
        assert_eq!(middle(crosshair.place(HD).window), (960 - 11, 540 + 108));
        let large = Rect {
            width: 3840,
            height: 2160,
            ..HD
        };
        let window = crosshair.place(large).window;
        assert_eq!(middle(window), (1920 - 22, 1080 + 216));
    }

    #[test]
    fn stays_in_the_picture() {
        for (x, y) in [(FARTHEST, FARTHEST), (-FARTHEST, -FARTHEST)] {
            let crosshair = Crosshair {
                shape: Shape::Steps,
                size: *CROSSHAIR_SIZE.end(),
                x,
                y,
                ..Crosshair::of(Killer::Other)
            };
            assert!(HD.holds(crosshair.place(HD).window));
        }
    }

    #[test]
    fn leaves_what_is_read_alone_until_the_player_moves_it() {
        for killer in Killer::ALL {
            let drawn = Crosshair::of(killer).place(HD).drawn;
            for spot in Spot::ALL {
                assert!(!drawn.overlaps(spot.area(HD)), "{killer:?} {spot:?}");
            }
        }
    }

    #[test]
    fn only_follows_throws_that_are_charged() {
        let saved_before =
            r#"{"shape": "dot", "size": 100, "opacity": 100, "color": "white", "x": 0, "y": 0}"#;
        for killer in Killer::ALL {
            let mut crosshair: Crosshair = serde_json::from_str(saved_before).unwrap();
            crosshair.repair(killer);
            assert!(!crosshair.follows);
            assert_eq!(crosshair.charge, killer.charge().unwrap_or(0));
            for charge in [1, u16::MAX] {
                crosshair.follows = true;
                crosshair.charge = charge;
                crosshair.repair(killer);
                let can = killer.charge().is_some();
                assert_eq!(crosshair.follows, can, "{killer:?}");
                assert_eq!(CHARGE.contains(&crosshair.charge), can, "{killer:?}");
            }
        }
    }

    #[test]
    fn only_the_huntress_has_measured_landing_places() {
        for killer in Killer::ALL {
            let mut crosshair = Crosshair {
                shape: Shape::Landing,
                fov: 0,
                ..Crosshair::of(killer)
            };
            crosshair.repair(killer);
            let may = killer == Killer::Huntress;
            assert_eq!(crosshair.shape == Shape::Landing, may, "{killer:?}");
            assert_eq!(crosshair.fov, 87);
        }
    }

    #[test]
    fn the_size_of_the_marks_does_not_move_the_landing_places() {
        let reach = |size, fov| {
            let crosshair = Crosshair {
                size,
                fov,
                ..Crosshair::of(Killer::Huntress)
            };
            let place = crosshair.place(HD);
            f64::from(place.drawn.width) / 2.0 - 2.0 * place.unit
        };
        // 4 metres to the side after 25 metres, seen at 103 degrees.
        let widest = 0.16 * 960.0 / 51.5_f64.to_radians().tan();
        for size in [50, 100, 250] {
            assert!((reach(size, 103) - widest).abs() <= 1.0, "{size}");
        }
        assert!(reach(100, 87) > 1.3 * widest);
    }

    #[test]
    fn has_space_for_the_marks_that_close_in() {
        let mut crosshair = Crosshair {
            shape: Shape::Dot,
            size: *CROSSHAIR_SIZE.end(),
            ..Crosshair::of(Killer::Huntress)
        };
        let still = crosshair.place(HD);
        crosshair.follows = true;
        let follows = crosshair.place(HD);
        assert_eq!(middle(follows.window), middle(still.window));
        assert!(f64::from(follows.drawn.width) >= 2.0 * 4.8 * follows.unit);
        assert!(follows.window.holds(follows.drawn));
    }
}
