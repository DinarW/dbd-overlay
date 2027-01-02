//! Finds the killer that the player has chosen. While the game looks for a match,
//! its name is at the bottom right, below the button to cancel. Nothing is there in
//! a custom match, or if the player is a survivor. The name is found by its shape,
//! as `title` finds the names of the maps.

use crate::{
    killers::killers,
    shape::{shapes_of, Best, Lettering, Named, Size, Strip},
};
use ab_glyph::FontRef;
use std::sync::LazyLock;

/// The font with the letters of all names, made by tools/game_fonts.py.
const FONT: &[u8] = include_bytes!("../fonts/roboto-killers.ttf");

/// Size of the font at the reading size of `reader::Spot::Killer`, and where the
/// name starts, from the right and the bottom of the game.
const SIZE: f32 = 17.4;
const LEFT: f32 = 516.0;
const BASELINE: f32 = 45.0;
/// The game's menu scales. The name and its place grow with them.
const SCALES: [f32; 7] = [1.0, 0.95, 0.9, 0.85, 0.8, 0.75, 0.7];
/// Rows of a name above and below the baseline, with room for accents.
const ABOVE: usize = 17;
const BELOW: usize = 5;
const ROWS: usize = ABOVE + BELOW;
/// The columns of the longest name, at the largest scale.
const WIDEST: usize = 314;
/// The fewest columns of a name that are looked at, if something covers the rest.
/// Most names differ in these. With 110 columns, all do.
const LEAST_COLUMNS: usize = 60;
/// The columns beside something that covers the name don't count. It may end a bit
/// further left.
const MARGIN: usize = 3;
/// The first look takes one in this many rows.
const QUICK: usize = 2;

/// The picture ends this far from the right edge of a 16:9 game. What is there
/// belongs to the longest name at the smallest scale.
pub(crate) const RIGHT: i32 = 148;
/// A picture of a 16:9 game has this width, and wider ones have more on the left.
pub(crate) const USUAL_WIDTH: i32 = 374;
/// A game of this height has the reading size.
const USUAL_HEIGHT: f32 = 1080.0;

/// The real name reaches 0.9, and names drawn on pictures of the game 0.75 to 0.98.
/// Everything else there stays below 0.4. Names of survivors reach 0.8 if only their
/// start is seen, but the game doesn't show them there.
const LEAST_SHARE: f64 = 0.7;
/// How much more alike the picture has to be than any other name. Some differ in a
/// single letter.
const LEAD: f64 = 1.02;

static LETTERING: LazyLock<Lettering> = LazyLock::new(|| {
    let font = FontRef::try_from_slice(FONT).expect("the font is part of the app");
    Lettering::new(&font, SIZE, (ABOVE, BELOW))
});

/// What the names of all killers look like in a game of one size.
#[derive(Default)]
pub struct KillerNames {
    /// The height of the game's picture on the screen.
    height: i32,
    /// Where a name may be in the picture, and the shapes for each place.
    places: Vec<Place>,
    shapes: Vec<Vec<Named>>,
}

/// Where a name may start, and how much of it can be seen there.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    left: f32,
    scale: f32,
    columns: usize,
}

/// The picture is `width` columns wide, and `whole` if nothing covers its right side.
fn places(width: usize, whole: usize) -> Vec<Place> {
    // On a wide screen, the button may be in the corner or where that of a 16:9
    // picture in the middle would be.
    let beside = whole as i32 - USUAL_WIDTH;
    let edges = if beside > 0 { vec![0, beside] } else { vec![0] };
    let places = edges.iter().flat_map(|edge| {
        let edge = (whole as i32 + RIGHT - edge) as f32;
        SCALES.map(|scale| {
            let left = edge - LEFT * scale;
            let seen = ((width as f32 - left) / scale) as usize;
            let is_covered = width < whole && seen < WIDEST + MARGIN;
            Place {
                left,
                scale,
                columns: if is_covered {
                    seen.saturating_sub(MARGIN)
                } else {
                    WIDEST
                },
            }
        })
    });
    places
        .filter(|place| place.columns >= LEAST_COLUMNS)
        .collect()
}

impl KillerNames {
    /// Gets ready for a game of this height.
    fn fit(&mut self, height: i32, places: Vec<Place>) {
        if self.height == height && self.places == places {
            return;
        }
        self.height = height;
        self.places = places;
        let killers = killers().iter();
        let names = killers.flat_map(|killer| killer.name.all().map(|name| (&killer.id, name)));
        // There is nothing beside a name. So a longer one doesn't count that starts
        // with the same letters.
        let names: Vec<_> = names.map(|(id, name)| (id, format!("{name}  "))).collect();
        let shapes = self.places.iter().map(|place| {
            let sizes = Size::either(SIZE, height as f32 / USUAL_HEIGHT * place.scale);
            let names = || names.iter().map(|(id, name)| (id.as_str(), name.as_str()));
            let shapes = sizes.map(|size| shapes_of(names(), &LETTERING, size, place.columns));
            shapes.into_iter().flatten().collect()
        });
        self.shapes = shapes.collect();
    }

    /// The killer whose name is in the picture, if one clearly is. `prepared` is what
    /// `reader::prepare` made of it, and `height` is the one of the game on the
    /// screen. `whole` is the width that the picture would have if nothing covered the
    /// right side of the area.
    pub fn find(
        &mut self,
        prepared: &[u8],
        width: usize,
        whole: usize,
        height: i32,
    ) -> Option<&'static str> {
        let best = self.best(prepared, width, whole, height);
        let clear = best.share >= LEAST_SHARE && best.likeness >= best.runner_up * LEAD;
        clear.then_some(best.id)
    }

    fn best(&mut self, prepared: &[u8], width: usize, whole: usize, height: i32) -> Best {
        let mut best = Best::default();
        if prepared.is_empty() {
            return best;
        }
        self.fit(height, places(width, whole));
        let rows = prepared.len() / width;
        for (place, shapes) in self.places.iter().zip(&self.shapes) {
            let scale = place.scale;
            let top = rows as f32 - (BASELINE + ABOVE as f32 + 1.0) * scale;
            let size = (place.columns + 2, ROWS + 2);
            let strip = Strip::new(prepared, width, (place.left - scale, top), size, scale);
            best.compare(&strip, shapes, ROWS, QUICK);
        }
        best
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::shape::Shape;

    const WIDTH: usize = USUAL_WIDTH as usize;
    const HEIGHT: usize = 66;

    /// A prepared picture with a name that is `beside` pixels further left than usual.
    pub(crate) fn picture(name: &str, width: usize, beside: usize, scale: f32) -> Vec<u8> {
        picture_in(1080, name, width, beside, scale)
    }

    /// The same for a game of another height.
    fn picture_in(game: i32, name: &str, width: usize, beside: usize, scale: f32) -> Vec<u8> {
        let size = Size::new(SIZE, game as f32 / USUAL_HEIGHT * scale);
        let shape = Shape::new(name, &LETTERING, size);
        let drawn = shape.draw(ROWS);
        let left = (width - beside) as f32 + RIGHT as f32 - LEFT * scale;
        let top = HEIGHT as f32 - (BASELINE + ABOVE as f32) * scale;
        let mut prepared = vec![255; width * HEIGHT];
        for (y, row) in prepared.chunks_exact_mut(width).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let (x, y) = ((x as f32 - left) / scale, (y as f32 - top) / scale);
                if x >= 0.0 && y >= 0.0 && (x as usize) < shape.width && (y as usize) < ROWS {
                    *pixel = 255 - drawn[y as usize * shape.width + x as usize];
                }
            }
        }
        prepared
    }

    fn find(prepared: &[u8], width: usize) -> Option<&'static str> {
        KillerNames::default().find(prepared, width, width, 1080)
    }

    fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
        let killers = killers().iter();
        killers.flat_map(|killer| killer.name.all().map(|name| (killer.id.as_str(), name)))
    }

    #[test]
    fn the_font_has_every_letter() {
        for (_, name) in names() {
            assert!(LETTERING.has(name), "{name}");
        }
    }

    #[test]
    fn every_name_fits_into_the_picture() {
        let mut all = KillerNames::default();
        for height in [720, 1080, 1440, 2160] {
            all.fit(height, places(WIDTH, WIDTH));
            for (scale, shapes) in SCALES.iter().zip(&all.shapes) {
                let longest = shapes.iter().map(|(_, shape)| shape.width).max().unwrap();
                assert!(longest <= WIDEST, "{longest} at {scale}");
                // The space behind a name may be cut off.
                let end = (LEFT - longest as f32 + 8.0) * scale;
                assert!(end >= RIGHT as f32, "{end} at {scale}");
            }
        }
        assert!(USUAL_WIDTH + RIGHT > LEFT as i32 + 2);
    }

    #[test]
    fn finds_every_killer_in_every_language() {
        let mut all = KillerNames::default();
        for (index, (killer, name)) in names().enumerate() {
            let scale = SCALES[index % SCALES.len()];
            let shown = picture(name, WIDTH, 0, scale);
            let found = all.find(&shown, WIDTH, WIDTH, 1080);
            assert_eq!(found, Some(killer), "{name} at {scale}");
        }
    }

    #[test]
    fn finds_names_in_games_of_every_size() {
        for height in [720, 1080, 1440, 2160] {
            let mut all = KillerNames::default();
            for scale in SCALES {
                let shown = picture_in(height, "The Lich", WIDTH, 0, scale);
                let found = all.find(&shown, WIDTH, WIDTH, height);
                assert_eq!(found, Some("lich"), "{height} {scale}");
            }
        }
    }

    #[test]
    fn finds_names_on_wide_screens() {
        for beside in [0, 320] {
            let shown = picture("The Lich", WIDTH + 320, beside, 1.0);
            assert_eq!(find(&shown, WIDTH + 320), Some("lich"));
        }
    }

    #[test]
    fn the_start_of_a_name_is_enough() {
        // NeatQueue's panel in the corner covers what is right of it, and the
        // picture ends there.
        let seen = WIDTH - (400 - RIGHT as usize);
        let start = |shown: &[u8], seen: usize| -> Vec<u8> {
            let rows = shown.as_chunks::<WIDTH>().0.iter();
            rows.flat_map(|row| &row[..seen]).copied().collect()
        };
        let mut all = KillerNames::default();
        for (killer, name) in names() {
            let shown = picture(name, WIDTH, 0, 1.0);
            let start = start(&shown, seen);
            let found = all.find(&start, seen, WIDTH, 1080);
            assert_eq!(found, Some(killer), "{name}");
        }
        // Too little of these is left to know.
        for (name, seen) in [("The Oni", 75), ("The Lich", 40), ("The Lich", 1)] {
            let shown = picture(name, WIDTH, 0, 1.0);
            let start = start(&shown, seen);
            assert_eq!(all.find(&start, seen, WIDTH, 1080), None, "{name} {seen}");
        }
    }

    /// The font has all letters of these.
    #[test]
    fn other_texts_are_no_killers() {
        assert_eq!(find(&[255; WIDTH * HEIGHT], WIDTH), None);
        assert_eq!(find(&[], 0), None);
        for text in [
            "Kate Denson",
            "Meg Thomas",
            "Dwight Fairfield",
            "The",
            "Done",
        ] {
            assert!(LETTERING.has(text), "{text}");
            assert_eq!(find(&picture(text, WIDTH, 0, 1.0), WIDTH), None, "{text}");
        }
    }
}
