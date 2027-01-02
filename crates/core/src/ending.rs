//! Notices that a match is over. The screens after a match, and no others that
//! belong to one, have a button to continue in the bottom right corner. It is
//! found by its shape, as `title` finds the names of the maps. A web page of the
//! player may cover it. Then the button for the game's settings tells the same, which
//! only these screens have in the bottom left corner.

use crate::shape::{Lettering, Shape, Size, Strip};
use ab_glyph::FontRef;
use std::{f32::consts::FRAC_PI_4, sync::LazyLock};

/// The words on the button in the game's languages, one in each line.
const WORDS: &str = include_str!("../fonts/continue.txt");
/// The button's font with the letters of these words, made by
/// tools/game_fonts.py.
const FONT: &[u8] = include_bytes!("../fonts/roboto-buttons.ttf");

/// Size of the font at the reading size of `reader::Spot::Button`, and where the
/// word ends, from the right and the bottom of the picture.
const SIZE: f32 = 20.2;
const RIGHT: f32 = 118.5;
const BASELINE: f32 = 71.0;
/// The game's menu scales. The button and its place grow with them.
const SCALES: [f32; 7] = [1.0, 0.95, 0.9, 0.85, 0.8, 0.75, 0.7];
/// Rows of the word above and below the baseline. The button has a frame, which
/// has to stay out.
const ABOVE: usize = 18;
const BELOW: usize = 6;
/// How far the word may be from its usual place, in each direction.
const SLACK: usize = 2;
/// A 16:9 picture has this width in the reader. Wider ones have more on the right.
const USUAL_WIDTH: usize = 300;
/// A game of this height has the reading size.
const USUAL_HEIGHT: f32 = 1080.0;

/// The real button reaches 8 to 10, and other text of the same size up to 5.6.
/// Pictures without text stay below 3.
const LEAST_LIKENESS: f64 = 6.0;

static LETTERING: LazyLock<Lettering> = LazyLock::new(|| {
    let font = FontRef::try_from_slice(FONT).expect("the font is part of the app");
    Lettering::new(&font, SIZE, (ABOVE, BELOW))
});

/// Whether the picture has the button that follows a match. `prepared` is what
/// `reader::prepare` made of it, and `game` is the height of the game on the
/// screen.
pub fn is_over(prepared: &[u8], width: usize, game: i32) -> bool {
    likeness(prepared, width, game) >= LEAST_LIKENESS
}

fn likeness(prepared: &[u8], width: usize, game: i32) -> f64 {
    let shapes = SCALES.map(|scale| {
        let size = Size::new(SIZE, game as f32 / USUAL_HEIGHT * scale);
        let words = WORDS.lines();
        words
            .map(|word| Shape::new(word, &LETTERING, size))
            .collect::<Vec<_>>()
    });
    let widest = shapes
        .iter()
        .flatten()
        .map(|shape| shape.width)
        .max()
        .unwrap_or(0);
    let (columns, rows) = (widest + 2 * SLACK, LETTERING.rows() + 2 * SLACK);
    if prepared.is_empty() {
        return 0.0;
    }
    let height = prepared.len() / width;
    // On a wide screen, the button may be in the corner or where that of a 16:9
    // picture in the middle would be.
    let beside = width.saturating_sub(USUAL_WIDTH);
    let ends = if beside > 0 {
        vec![width, width - beside]
    } else {
        vec![width]
    };
    let mut best = 0.0;
    let scales = SCALES.iter().zip(&shapes);
    for (end, (scale, shapes)) in ends
        .iter()
        .flat_map(|e| scales.clone().map(move |scale| (*e, scale)))
    {
        let left = end as f32 - (RIGHT + (columns - SLACK) as f32) * scale;
        let top = height as f32 - (BASELINE + (ABOVE + SLACK) as f32) * scale;
        let strip = Strip::new(prepared, width, (left, top), (columns, rows), *scale);
        for rows in (0..=2 * SLACK).map(|y| strip.rows(y, LETTERING.rows(), 1)) {
            for shape in shapes {
                let start = widest - shape.width;
                for x in 0..=2 * SLACK {
                    best = shape.likeness(&rows, start + x).max(best);
                }
            }
        }
    }
    best
}

/// How far the gear on the other button reaches from its middle to each side, and
/// where that is, from the left and the bottom of `reader::Spot::Sign`.
const GEAR: i32 = 16;
const GEAR_LEFT: f32 = 120.0;
const GEAR_BOTTOM: f32 = 78.7;
/// A 16:9 picture of that corner has this width.
const USUAL_CORNER: usize = 300;
/// Real gears reach 0.87 to 0.91, and everything else there up to 0.34.
const LEAST_ALIKE: f32 = 0.7;

/// The gear, white on black: a ring with eight teeth. It is moved so the average is
/// 0, and the squares add up to 1.
static GEAR_SHAPE: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let covered = |x: i32, y: i32| {
        let (x, y) = (x as f32, y as f32);
        let distance = x.hypot(y);
        let between = FRAC_PI_4;
        let angle = y.atan2(x);
        let angle = angle - (angle / between).round() * between;
        let (along, beside) = (distance * angle.cos(), (distance * angle.sin()).abs());
        let tooth = beside < 2.6 && along < 14.6;
        f32::from(u8::from(distance > 4.8 && (distance < 9.8 || tooth)))
    };
    let side = || -GEAR..=GEAR;
    let mut shape: Vec<_> = side()
        .flat_map(|y| side().map(move |x| covered(x, y)))
        .collect();
    let strength = center(&mut shape);
    shape.iter_mut().for_each(|value| *value /= strength);
    shape
});

/// Moves the values so their average is 0. Returns how much they then differ from
/// it.
fn center(values: &mut [f32]) -> f32 {
    let average = values.iter().sum::<f32>() / values.len() as f32;
    values.iter_mut().for_each(|value| *value -= average);
    values.iter().map(|value| value * value).sum::<f32>().sqrt()
}

/// Whether the picture has the gear that follows a match. `bgra` shows
/// `reader::Spot::Sign`.
pub fn has_gear(bgra: &[u8], width: usize) -> bool {
    let (pixels, _) = bgra.as_chunks::<4>();
    let height = pixels.len() / width.max(1);
    let light = |x: f32, y: f32| {
        let (x, y) = (x.round() as usize, y.round() as usize);
        let pixel = (x < width && y < height).then(|| pixels[y * width + x]);
        // Roughly as bright as the eye sees it.
        pixel.map_or(0.0, |[b, g, r, _]| {
            0.1 * f32::from(b) + 0.6 * f32::from(g) + 0.3 * f32::from(r)
        })
    };
    let alike = |left: f32, top: f32, scale: f32| {
        let side = || (-GEAR..=GEAR).map(|own| own as f32 * scale);
        let mut seen: Vec<_> = side()
            .flat_map(|y| side().map(move |x| (left + x, top + y)))
            .map(|(x, y)| light(x, y))
            .collect();
        let strength = center(&mut seen);
        let common: f32 = seen.iter().zip(&*GEAR_SHAPE).map(|(a, b)| a * b).sum();
        common / strength.max(1.0)
    };
    // As for the other button, only on the left.
    let beside = width.saturating_sub(USUAL_CORNER);
    let starts = if beside > 0 { vec![0, beside] } else { vec![0] };
    let slack = || (-3i8..=3).map(f32::from);
    starts.iter().any(|start| {
        SCALES.iter().any(|scale| {
            let left = *start as f32 + GEAR_LEFT * scale;
            let top = height as f32 - GEAR_BOTTOM * scale;
            slack().any(|y| slack().any(|x| alike(left + x, top + y, *scale) >= LEAST_ALIKE))
        })
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const HEIGHT: usize = 100;

    /// A prepared picture with a word that ends `beside` pixels further left than
    /// usual.
    pub(crate) fn picture(word: &str, width: usize, beside: usize, scale: f32) -> Vec<u8> {
        let shape = Shape::new(word, &LETTERING, Size::new(SIZE, scale));
        let (drawn_width, drawn) = (shape.width, shape.draw(LETTERING.rows()));
        let left = (width - beside) as f32 - (RIGHT + drawn_width as f32) * scale;
        let top = HEIGHT as f32 - (BASELINE + ABOVE as f32) * scale;
        let mut prepared = vec![255; width * HEIGHT];
        for (y, row) in prepared.chunks_exact_mut(width).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let (x, y) = ((x as f32 - left) / scale, (y as f32 - top) / scale);
                if x >= 0.0 && y >= 0.0 && (x as usize) < drawn_width && (y as usize) < ABOVE {
                    *pixel = 255 - drawn[y as usize * drawn_width + x as usize];
                }
            }
        }
        prepared
    }

    /// The bottom left corner after a match, dark on white like a prepared picture.
    pub(crate) fn corner(width: usize, start: usize, scale: f32) -> Vec<u8> {
        const ROWS: usize = 160;
        let (left, top) = (
            start as f32 + GEAR_LEFT * scale,
            ROWS as f32 - GEAR_BOTTOM * scale,
        );
        let pixel = |i: usize| {
            let (x, y) = ((i % width) as f32 - left, (i / width) as f32 - top);
            let (x, y) = ((x / scale).round() as i32, (y / scale).round() as i32);
            let (column, row) = (x + GEAR, y + GEAR);
            let inside = (0..=2 * GEAR).contains(&column) && (0..=2 * GEAR).contains(&row);
            let place = (row * (2 * GEAR + 1) + column) as usize;
            if inside && GEAR_SHAPE[place] > 0.0 {
                0
            } else {
                255
            }
        };
        (0..width * ROWS).map(pixel).collect()
    }

    #[test]
    fn finds_the_gear_in_every_size() {
        let seen = |picture: &[u8], width| {
            let bgra: Vec<_> = picture.iter().flat_map(|dark| [255 - dark; 4]).collect();
            has_gear(&bgra, width)
        };
        for scale in SCALES {
            assert!(seen(&corner(300, 0, scale), 300), "{scale}");
        }
        // On a wide screen it may be beside a 16:9 picture or in the corner.
        assert!(seen(&corner(600, 0, 1.0), 600));
        assert!(seen(&corner(600, 300, 1.0), 600));
        assert!(!seen(&corner(600, 150, 1.0), 600));
        assert!(!seen(&[255; 300 * 160], 300));
        assert!(!seen(&[0; 300 * 160], 300));
        assert!(!seen(&[], 300));
    }

    #[test]
    fn the_font_has_every_letter() {
        for word in WORDS.lines() {
            assert!(LETTERING.has(word), "{word}");
        }
    }

    #[test]
    fn finds_the_button_in_every_language_and_size() {
        for word in WORDS.lines() {
            for scale in SCALES {
                assert!(
                    is_over(&picture(word, 300, 0, scale), 300, 1080),
                    "{word} {scale}"
                );
            }
        }
    }

    #[test]
    fn finds_the_button_on_wide_screens() {
        let word = WORDS.lines().next().unwrap();
        for beside in [0, 60] {
            assert!(
                is_over(&picture(word, 360, beside, 1.0), 360, 1080),
                "{beside}"
            );
        }
    }

    #[test]
    fn other_buttons_do_not_end_a_match() {
        assert!(!is_over(&[255; 300 * HEIGHT], 300, 1080));
        assert!(!is_over(&[], 0, 1080));
        // The font only has the letters of the real words.
        for word in [
            "UNIT",
            "NOTICE",
            "RETTEN",
            "ТОЛПОЙ",
            "READY",
            "CANCELAR",
            "ANULUJ",
        ] {
            assert!(!is_over(&picture(word, 300, 0, 1.0), 300, 1080), "{word}");
        }
    }
}
