//! Finds the title of a match by its shape. The game always draws it in the same
//! font and place, so a picture can be compared with every title there is. This
//! still works on snow or grass, where text recognition gives up. `reader` takes
//! over when a title isn't quite where it is expected.

use crate::maps;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use std::sync::LazyLock;

/// The game's font with the letters of all names, made by tools/title_font.py.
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

/// What a title looks like.
struct Shape {
    map: &'static str,
    width: usize,
    /// How much brighter each pixel is than the average one.
    pixels: Vec<i16>,
    /// The square root of the sum of their squares.
    strength: f64,
}

static SHAPES: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    let font = FontRef::try_from_slice(FONT).expect("the font is part of the app");
    let maps = maps::realms().iter().flat_map(|realm| &realm.maps);
    maps.flat_map(|map| {
        let names = [&map.name.en, &map.name.de, &map.name.ru];
        names.map(|name| Shape::new(&map.id, name, &font))
    })
    .collect()
});

impl Shape {
    fn new(map: &'static str, name: &str, font: &FontRef) -> Self {
        let (width, drawn) = draw(name, font);
        let sum: i32 = drawn.iter().map(|pixel| i32::from(*pixel)).sum();
        let average = (sum / drawn.len() as i32) as i16;
        let pixels: Vec<i16> = drawn.iter().map(|p| i16::from(*p) - average).collect();
        let squares: f64 = pixels.iter().map(|p| f64::from(*p).powi(2)).sum();
        Self {
            map,
            width,
            pixels,
            strength: squares.sqrt(),
        }
    }

    /// How much a strip looks like this title. It is the correlation of both,
    /// which counts more the longer the title is, because a few letters are
    /// easily found in any scenery. Only looks at one in `step` rows.
    fn likeness(&self, strip: &Strip, (left, top): (usize, usize), step: usize) -> f64 {
        if left + self.width > strip.width {
            return 0.0;
        }
        let rows = strip.light.chunks_exact(strip.width).skip(top);
        let (mut count, mut sum, mut squares, mut common) = (0, 0i64, 0i64, 0i64);
        for (row, shape) in rows.zip(self.pixels.chunks_exact(self.width)).step_by(step) {
            let row = &row[left..left + self.width];
            let light = || row.iter().map(|pixel| i32::from(*pixel));
            count += self.width;
            sum += i64::from(light().sum::<i32>());
            squares += i64::from(light().map(|l| l * l).sum::<i32>());
            let products = light().zip(shape).map(|(l, s)| l * i32::from(*s));
            common += i64::from(products.sum::<i32>());
        }
        let spread = squares as f64 - (sum as f64).powi(2) / count as f64;
        if spread < 1.0 {
            return 0.0;
        }
        let strength = self.strength / (step as f64).sqrt();
        common as f64 / (spread.sqrt() * strength) * (self.width as f64).sqrt()
    }
}

/// The part of a picture where a title may be, brought to the size of the
/// shapes. It has room for `SHIFTS` around it.
struct Strip {
    width: usize,
    light: Vec<u8>,
}

impl Strip {
    /// `start` is where the left edge of a 16:9 screen would be.
    fn new(prepared: &[u8], picture_width: usize, start: usize, scale: f32) -> Self {
        let height = prepared.len() / picture_width;
        let left = start as f32 + (LEFT - 1.0) * scale;
        let top = height as f32 - (BASELINE + ABOVE as f32 + 1.0) * scale;
        let width = ((picture_width as f32 - left) / scale) as usize;
        let columns: Vec<_> = (0..width)
            .map(|x| Between::new(left + x as f32 * scale, picture_width))
            .collect();
        let mut light = Vec::with_capacity(width * (ROWS + 2));
        for y in 0..ROWS + 2 {
            let y = Between::new(top + y as f32 * scale, height);
            let row = |y: usize| &prepared[y * picture_width..][..picture_width];
            let (above, below) = (row(y.first), row(y.second));
            light.extend(columns.iter().map(|x| {
                let (a, b) = (x.mix(above), x.mix(below));
                255 - ((a * (256 - y.share) + b * y.share) >> 16) as u8
            }));
        }
        Self { width, light }
    }
}

/// A place between two pixels.
struct Between {
    first: usize,
    second: usize,
    /// How much the second one counts, of 256.
    share: u32,
}

impl Between {
    fn new(place: f32, count: usize) -> Self {
        let place = place.clamp(0.0, count as f32 - 1.0);
        let first = place as usize;
        Self {
            first,
            second: (first + 1).min(count - 1),
            share: (place.fract() * 256.0) as u32,
        }
    }

    fn mix(&self, row: &[u8]) -> u32 {
        u32::from(row[self.first]) * (256 - self.share) + u32::from(row[self.second]) * self.share
    }
}

/// Draws a name as the game does. Returns the width and how much each pixel is
/// covered.
fn draw(name: &str, font: &FontRef) -> (usize, Vec<u8>) {
    let units = font.units_per_em().unwrap_or(2048.0);
    let font = font.as_scaled(PxScale::from(SIZE * font.height_unscaled() / units));
    let mut glyphs = Vec::new();
    let mut x = 0.0;
    let mut previous = None;
    for letter in name.to_uppercase().chars() {
        let id = font.glyph_id(letter);
        x += previous.map_or(0.0, |previous| font.kern(previous, id));
        glyphs.push(id.with_scale_and_position(font.scale(), point(x, ABOVE as f32)));
        x += font.h_advance(id);
        previous = Some(id);
    }
    let width = x.ceil() as usize;
    let mut picture = vec![0; width * ROWS];
    for outline in glyphs.into_iter().filter_map(|g| font.outline_glyph(g)) {
        let corner = outline.px_bounds().min;
        outline.draw(|x, y, covered| {
            let (x, y) = (x as i32 + corner.x as i32, y as i32 + corner.y as i32);
            if (0..width as i32).contains(&x) && (0..ROWS as i32).contains(&y) {
                let pixel = &mut picture[y as usize * width + x as usize];
                *pixel = (covered * 255.0).round().max(f32::from(*pixel)) as u8;
            }
        });
    }
    (width, picture)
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
        let strip = Strip::new(prepared, width, start, scale);
        for shape in SHAPES.iter() {
            if shape.likeness(&strip, SHIFTS[0], QUICK) < WORTH_A_LOOK {
                continue;
            }
            let likeness = SHIFTS
                .iter()
                .map(|shift| shape.likeness(&strip, *shift, 1))
                .fold(0.0, f64::max);
            if likeness > best.0 {
                if shape.map != best.1 {
                    runner_up = best.0;
                }
                best = (likeness, shape.map);
            } else if shape.map != best.1 {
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

    const HEIGHT: usize = 378;

    /// A prepared picture with a title that is `left` pixels from its usual place.
    fn picture(name: &str, width: usize, left: usize, scale: f32) -> Vec<u8> {
        let font = FontRef::try_from_slice(FONT).unwrap();
        let (drawn_width, drawn) = draw(name, &font);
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
        let font = FontRef::try_from_slice(FONT).unwrap();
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
