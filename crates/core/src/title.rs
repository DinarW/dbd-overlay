//! Finds the title of a match by its shape. The game always draws it in the same
//! font and place, so a picture can be compared with every title there is. This
//! still works on snow or grass, where text recognition gives up. `reader` takes
//! over when a title isn't quite where it is expected.

use crate::{
    maps,
    shape::{Lettering, Shape, Strip},
};
use ab_glyph::FontRef;
use std::sync::LazyLock;

/// The game's font with the letters of all names, made by tools/game_fonts.py.
const FONT: &[u8] = include_bytes!("../fonts/roboto-titles.ttf");

/// Size of the font at the reading size of `reader::Spot::Title`, and where the
/// title starts, from the left and the bottom of the picture.
const SIZE: f32 = 44.0;
const LEFT: f32 = 88.5;
const BASELINE: f32 = 162.0;
/// The game's interface scales. The title and its place grow with them.
const SCALES: [f32; 7] = [1.0, 0.95, 0.9, 0.85, 0.8, 0.75, 0.7];
/// Rows of a title above and below the baseline, with room for accents.
const ABOVE: usize = 42;
const BELOW: usize = 12;
const ROWS: usize = ABOVE + BELOW;
/// A 16:9 picture has this width in the reader. Wider ones have more on the left.
const USUAL_WIDTH: usize = 1536;

/// How far the title may be from its usual place.
const SHIFTS: [(usize, usize); 5] = [(1, 1), (0, 1), (2, 1), (1, 0), (1, 2)];
/// Only shapes that are a bit alike are looked at closely.
const WORTH_A_LOOK: f64 = 1.0;
const QUICK: usize = 3;

/// Titles on snow and grass reach 4.4 to 7 in real pictures, and clean ones 18.
/// Pictures without a title stay below 2.
const LEAST_LIKENESS: f64 = 3.5;
/// The same without the dark bar of a match that starts. The player may stand
/// still in front of grass that happens to look a little like a title.
const LEAST_WITHOUT_BAR: f64 = 5.0;
/// How much more alike the picture has to be than any other title.
const LEAD: f64 = 1.25;

static LETTERING: LazyLock<Lettering> = LazyLock::new(|| Lettering {
    font: FontRef::try_from_slice(FONT).expect("the font is part of the app"),
    size: SIZE,
    above: ABOVE,
    below: BELOW,
});

static SHAPES: LazyLock<Vec<(&str, Shape)>> = LazyLock::new(|| {
    let maps = maps::realms().iter().flat_map(|realm| &realm.maps);
    maps.flat_map(|map| {
        let names = [&map.name.en, &map.name.de, &map.name.ru];
        names.map(|name| (map.id.as_str(), Shape::new(name, &LETTERING)))
    })
    .collect()
});

/// The part of a picture where a title may be, with room for `SHIFTS` around it.
/// `start` is where the left edge of a 16:9 screen would be.
fn strip(prepared: &[u8], width: usize, start: usize, scale: f32) -> Strip {
    let height = prepared.len() / width;
    let left = start as f32 + (LEFT - 1.0) * scale;
    let top = height as f32 - (BASELINE + ABOVE as f32 + 1.0) * scale;
    let columns = ((width as f32 - left) / scale) as usize;
    Strip::new(prepared, width, (left, top), (columns, ROWS + 2), scale)
}

/// The map whose title is in the picture, if one clearly is. `prepared` is what
/// `reader::prepare` made of it, and `bar` tells whether it has the dark bar of a
/// match that starts.
pub fn find_title(prepared: &[u8], width: usize, bar: bool) -> Option<&'static str> {
    if prepared.is_empty() {
        return None;
    }
    // On a wide screen, the title may start at the edge or where a 16:9 picture
    // in the middle would.
    let beside = width.saturating_sub(USUAL_WIDTH);
    let starts = if beside > 0 { vec![0, beside] } else { vec![0] };
    let mut best = (0.0, "");
    let mut runner_up = 0.0;
    for (start, scale) in starts.iter().flat_map(|s| SCALES.map(|scale| (*s, scale))) {
        let strip = strip(prepared, width, start, scale);
        for (map, shape) in SHAPES.iter() {
            if shape.likeness(&strip, SHIFTS[0], QUICK) < WORTH_A_LOOK {
                continue;
            }
            let likeness = SHIFTS
                .iter()
                .map(|shift| shape.likeness(&strip, *shift, 1))
                .fold(0.0, f64::max);
            if likeness > best.0 {
                if *map != best.1 {
                    runner_up = best.0;
                }
                best = (likeness, *map);
            } else if *map != best.1 {
                runner_up = likeness.max(runner_up);
            }
        }
    }
    let least = if bar {
        LEAST_LIKENESS
    } else {
        LEAST_WITHOUT_BAR
    };
    (best.0 >= least && best.0 >= runner_up * LEAD).then_some(best.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ab_glyph::Font;

    const HEIGHT: usize = 378;

    /// A prepared picture with a title that is `left` pixels from its usual place.
    fn picture(name: &str, width: usize, left: usize, scale: f32) -> Vec<u8> {
        let (drawn_width, drawn) = LETTERING.draw(name);
        let mut prepared = vec![255; width * HEIGHT];
        let top = HEIGHT as f32 - (BASELINE + ABOVE as f32) * scale;
        for (y, row) in prepared.chunks_exact_mut(width).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate().skip(left) {
                let x = ((x - left) as f32 - LEFT * scale) / scale;
                let y = (y as f32 - top) / scale;
                if x >= 0.0 && y >= 0.0 && (x as usize) < drawn_width && (y as usize) < ROWS {
                    *pixel = 255 - drawn[y as usize * drawn_width + x as usize];
                }
            }
        }
        prepared
    }

    /// Adds leaning strokes, like grass, from a simple sequence of numbers.
    fn grow_grass(prepared: &mut [u8], width: usize, blades: usize) {
        let mut number = 7usize;
        let mut next = |below: usize| {
            number = (number * 1_103_515_245 + 12_345) % (1 << 31);
            (number >> 8) % below
        };
        for _ in 0..blades {
            let (x, y, lean) = (next(width - 60), next(HEIGHT - 60), next(5));
            for step in 0..50 {
                let start = (y + step) * width + x + step * lean / 4;
                prepared[start..start + 3].fill(0);
            }
        }
    }

    fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
        let maps = maps::realms().iter().flat_map(|realm| &realm.maps);
        maps.flat_map(|map| {
            [&map.name.en, &map.name.de, &map.name.ru].map(|name| (map.id.as_str(), name.as_str()))
        })
    }

    #[test]
    fn the_font_has_every_letter() {
        let font = &LETTERING.font;
        for (_, name) in names() {
            for letter in name.to_uppercase().chars() {
                assert_ne!(font.glyph_id(letter).0, 0, "{letter} in {name}");
            }
        }
    }

    #[test]
    fn finds_titles_in_grass() {
        for (index, (map, name)) in names().enumerate() {
            let scale = SCALES[index % SCALES.len()];
            let mut shown = picture(name, USUAL_WIDTH, 1, scale);
            grow_grass(&mut shown, USUAL_WIDTH, 700);
            let found = find_title(&shown, USUAL_WIDTH, true);
            assert_eq!(found, Some(map), "{name} at {scale}");
        }
    }

    #[test]
    fn finds_titles_on_wide_screens() {
        let (map, name) = names().next().unwrap();
        for left in [0, 320] {
            let shown = picture(name, USUAL_WIDTH + 320, left, 1.0);
            assert_eq!(find_title(&shown, USUAL_WIDTH + 320, false), Some(map));
        }
    }

    #[test]
    fn finds_nothing_without_a_title() {
        let mut empty = vec![255; USUAL_WIDTH * HEIGHT];
        assert_eq!(find_title(&empty, USUAL_WIDTH, true), None);
        for _ in 0..4 {
            grow_grass(&mut empty, USUAL_WIDTH, 400);
            assert_eq!(find_title(&empty, USUAL_WIDTH, true), None);
        }
        // Something else in the same place.
        let other = picture("PRESS SPACE TO SKIP", USUAL_WIDTH, 0, 1.0);
        assert_eq!(find_title(&other, USUAL_WIDTH, true), None);
        assert_eq!(find_title(&[], 0, true), None);
    }
}
