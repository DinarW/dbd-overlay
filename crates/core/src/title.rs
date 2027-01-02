//! Finds the title of a match by its shape. The game always draws it in the same
//! font and place, so a picture can be compared with every title there is. This
//! still works on snow or grass, where text recognition gives up. `reader` takes
//! over when a title isn't quite where it is expected.

use crate::{
    maps,
    shape::{Lettering, Shape, Size, Strip},
};
use ab_glyph::FontRef;
use std::{cell::LazyCell, collections::BTreeSet, sync::LazyLock};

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
/// A game of this height has the reading size.
const USUAL_HEIGHT: f32 = 1080.0;

/// How far the title may be from its usual place.
const SHIFTS: [(usize, usize); 5] = [(1, 1), (0, 1), (2, 1), (1, 0), (1, 2)];
/// Only shapes that are a bit alike are looked at closely.
const WORTH_A_LOOK: f64 = 1.0;
const QUICK: usize = 3;

/// Titles on snow and grass reach 6 to 17 in real pictures, and clean ones 28.
/// Pictures without a title stay below 3.
const LEAST_LIKENESS: f64 = 3.5;
/// The same without the dark bar of a match that starts. The player may stand
/// still in front of grass that happens to look a little like a title.
const LEAST_WITHOUT_BAR: f64 = 5.0;
/// How much more alike the picture has to be than any other title.
const LEAD: f64 = 1.25;

static LETTERING: LazyLock<Lettering> = LazyLock::new(|| {
    let font = FontRef::try_from_slice(FONT).expect("the font is part of the app");
    Lettering::new(&font, SIZE, (ABOVE, BELOW))
});

/// What all titles look like in a game of one size.
#[derive(Default)]
pub struct Titles {
    /// The height of the game's picture on the screen.
    height: i32,
    /// For each of the `SCALES`, all maps with the shapes of their names.
    shapes: Vec<Vec<(&'static str, Shape<'static>)>>,
}

impl Titles {
    /// Gets ready for a game of this height.
    fn fit(&mut self, height: i32) {
        if self.height == height {
            return;
        }
        self.height = height;
        self.shapes = SCALES.map(|scale| shapes(height, scale)).into();
    }

    /// The map whose title is in the picture, if one clearly is. `prepared` is what
    /// `reader::prepare` made of it, and `bar` tells whether it has the dark bar of a
    /// match that starts. `height` is the one of the game on the screen.
    pub fn find(
        &mut self,
        prepared: &[u8],
        width: usize,
        height: i32,
        bar: bool,
    ) -> Option<&'static str> {
        if prepared.is_empty() {
            return None;
        }
        self.fit(height);
        // On a wide screen, the title may start at the edge or where a 16:9 picture
        // in the middle would.
        let beside = width.saturating_sub(USUAL_WIDTH);
        let starts = if beside > 0 { vec![0, beside] } else { vec![0] };
        let mut best = (0.0, "");
        let mut runner_up = 0.0;
        let scales = SCALES.iter().zip(&self.shapes);
        for (start, (scale, shapes)) in starts
            .iter()
            .flat_map(|s| scales.clone().map(move |scale| (*s, scale)))
        {
            let strip = strip(prepared, width, start, *scale);
            let (left, top) = SHIFTS[0];
            let quick = strip.rows(top, ROWS, QUICK);
            let close =
                LazyCell::new(|| SHIFTS.map(|(left, top)| (left, strip.rows(top, ROWS, 1))));
            for (map, shape) in shapes {
                if shape.likeness(&quick, left) < WORTH_A_LOOK {
                    continue;
                }
                let likeness = close
                    .iter()
                    .map(|(left, rows)| shape.likeness(rows, *left))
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
}

fn shapes(height: i32, scale: f32) -> Vec<(&'static str, Shape<'static>)> {
    let size = Size::new(SIZE, height as f32 / USUAL_HEIGHT * scale);
    let maps = maps::realms().iter().flat_map(|realm| &realm.maps);
    maps.flat_map(|map| {
        // Some names are the same in several languages.
        let names = BTreeSet::from(map.name.all().map(str::to_uppercase));
        let shapes = (names.into_iter()).map(move |name| Shape::new(&name, &LETTERING, size));
        shapes.map(|shape| (map.id.as_str(), shape))
    })
    .collect()
}

/// The part of a picture where a title may be, with room for `SHIFTS` around it.
/// `start` is where the left edge of a 16:9 screen would be.
fn strip(prepared: &[u8], width: usize, start: usize, scale: f32) -> Strip {
    let height = prepared.len() / width;
    let left = start as f32 + (LEFT - 1.0) * scale;
    let top = height as f32 - (BASELINE + ABOVE as f32 + 1.0) * scale;
    let columns = ((width as f32 - left) / scale) as usize;
    Strip::new(prepared, width, (left, top), (columns, ROWS + 2), scale)
}

/// Whether the picture has the thin bright line that the game draws between a
/// map's name and its realm. It is the same in every language. `bgra` shows
/// `reader::Spot::Sign`. The line can't be seen on bright snow.
pub fn has_line(bgra: &[u8], width: usize) -> bool {
    /// How far the line is above the bottom, and how much of it is looked at.
    const HEIGHT: f32 = 150.0;
    const LENGTH: f32 = 180.0;
    /// The rows this far above and below the line are darker by this much.
    const BESIDE: usize = 3;
    const CONTRAST: u8 = 8;
    /// How many rows it may be away from its usual place.
    const SLACK: usize = 2;
    /// In percent. Real lines reach 65 to 100, and scenery up to 41.
    const LEAST: usize = 55;
    const USUAL_WIDTH: usize = 300;
    let (pixels, _) = bgra.as_chunks::<4>();
    let light = |[b, g, r, _]: &[u8; 4]| *b.min(g).min(r);
    let beside = width.saturating_sub(USUAL_WIDTH);
    let is_line = |start: usize, scale: f32, shift: usize| {
        let left = start + (LEFT * scale) as usize + 2;
        let length = (LENGTH * scale) as usize;
        let row = |up: usize| {
            let first = pixels.len().checked_sub(up * width)? + left;
            pixels.get(first..first + length)
        };
        let up = (HEIGHT * scale).round() as usize + SLACK - shift;
        let (Some(above), Some(line), Some(below)) = (row(up + BESIDE), row(up), row(up - BESIDE))
        else {
            return false;
        };
        let bright = line
            .iter()
            .zip(above.iter().zip(below))
            .filter(|(l, (a, b))| light(l) > light(a).max(light(b)).saturating_add(CONTRAST));
        bright.count() * 100 >= length * LEAST
    };
    let starts = if beside > 0 { vec![0, beside] } else { vec![0] };
    starts.iter().any(|start| {
        let mut places = SCALES
            .iter()
            .flat_map(|scale| (0..=2 * SLACK).map(move |shift| (*scale, shift)));
        places.any(|(scale, shift)| is_line(*start, scale, shift))
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;

    const HEIGHT: usize = 378;

    /// A prepared picture with a title that is `left` pixels from its usual place,
    /// in a game of the reading size.
    pub(crate) fn picture(name: &str, width: usize, left: usize, scale: f32) -> Vec<u8> {
        picture_in(1080, name, width, left, scale)
    }

    /// The same for a game of another height.
    fn picture_in(game: i32, name: &str, width: usize, left: usize, scale: f32) -> Vec<u8> {
        let size = Size::new(SIZE, game as f32 / USUAL_HEIGHT * scale);
        let shape = Shape::new(name, &LETTERING, size);
        let (drawn_width, drawn) = (shape.width, shape.draw(ROWS));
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

    thread_local! {
        static TITLES: RefCell<Titles> = RefCell::default();
    }

    /// The map in a picture of a game of the reading size.
    fn find(prepared: &[u8], width: usize) -> Option<&'static str> {
        TITLES.with_borrow_mut(|titles| titles.find(prepared, width, 1080, true))
    }

    fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
        let maps = maps::realms().iter().flat_map(|realm| &realm.maps);
        maps.flat_map(|map| map.name.all().map(|name| (map.id.as_str(), name)))
    }

    #[test]
    fn the_font_has_every_letter() {
        for (_, name) in names() {
            assert!(LETTERING.has(name), "{name}");
        }
    }

    #[test]
    fn finds_titles_in_grass() {
        for (index, (map, name)) in names().enumerate() {
            let scale = SCALES[index % SCALES.len()];
            let mut shown = picture(name, USUAL_WIDTH, 1, scale);
            grow_grass(&mut shown, USUAL_WIDTH, 700);
            assert_eq!(find(&shown, USUAL_WIDTH), Some(map), "{name} at {scale}");
        }
    }

    /// Widths of titles in pictures of the real game, in pixels of the screen.
    #[test]
    fn letters_are_where_the_game_draws_them() {
        let west = "Западное крыло полицейского участка Раккун-сити";
        for (name, height, scale, width) in [
            ("Family Residence", 2160, 1.0, 781.0),
            ("Курорт «Гора Ормонд»", 2160, 1.0, 1048.0),
            (west, 2160, 0.7, 1793.0),
        ] {
            let unit = height as f32 / USUAL_HEIGHT * scale;
            let shape = Shape::new(name, &LETTERING, Size::new(SIZE, unit));
            let width = width / unit;
            assert!(
                (shape.width as f32 - width).abs() <= 2.5,
                "{name}: {} {width}",
                shape.width
            );
        }
    }

    #[test]
    fn finds_titles_in_games_of_every_size() {
        let (map, name) = ("family-residence", "Family Residence");
        for height in [720, 1080, 1440, 2160] {
            let mut titles = Titles::default();
            for scale in SCALES {
                let shown = picture_in(height, name, USUAL_WIDTH, 0, scale);
                let found = titles.find(&shown, USUAL_WIDTH, height, false);
                assert_eq!(found, Some(map), "{height} {scale}");
            }
        }
    }

    #[test]
    fn finds_titles_on_wide_screens() {
        let (map, name) = names().next().unwrap();
        for left in [0, 320] {
            let shown = picture(name, USUAL_WIDTH + 320, left, 1.0);
            assert_eq!(find(&shown, USUAL_WIDTH + 320), Some(map));
        }
    }

    /// A picture of the sign with a line in front of upright grass.
    fn sign(width: usize, left: usize, scale: f32, light: u8) -> Vec<u8> {
        let mut pixels = vec![[90, 80, 70, 255]; width * 160];
        for (index, pixel) in pixels.iter_mut().enumerate() {
            let (x, up) = (index % width, 160 - index / width);
            let from = left + (LEFT * scale) as usize;
            if up == (150.0 * scale).round() as usize && x >= from {
                *pixel = [light, light, light - 10, 255];
            } else if x % 5 == 0 {
                *pixel = [170; 4];
            }
        }
        pixels.concat()
    }

    #[test]
    fn finds_the_line_below_a_title() {
        for scale in SCALES {
            assert!(has_line(&sign(300, 0, scale, 200), 300), "{scale}");
            for left in [0, 320] {
                assert!(has_line(&sign(620, left, scale, 200), 620), "{scale}");
            }
        }
        assert!(!has_line(&sign(300, 0, 1.0, 80), 300), "only grass");
        assert!(!has_line(&[255; 300 * 160 * 4], 300), "only snow");
        // The edge of something large isn't a line.
        let mut wall = vec![60; 300 * 160 * 4];
        wall[..300 * 10 * 4].fill(200);
        assert!(!has_line(&wall, 300));
        assert!(!has_line(&[], 300));
    }

    #[test]
    fn finds_nothing_without_a_title() {
        let mut empty = vec![255; USUAL_WIDTH * HEIGHT];
        assert_eq!(find(&empty, USUAL_WIDTH), None);
        for _ in 0..4 {
            grow_grass(&mut empty, USUAL_WIDTH, 400);
            assert_eq!(find(&empty, USUAL_WIDTH), None);
        }
        // Something else in the same place.
        let other = picture("PRESS SPACE TO SKIP", USUAL_WIDTH, 0, 1.0);
        assert_eq!(find(&other, USUAL_WIDTH), None);
        assert_eq!(find(&[], 0), None);
    }
}
