//! Notices that a match is over. The screens after a match, and no others that
//! belong to one, have a button to continue in the bottom right corner. It is
//! found by its shape, as `title` finds the names of the maps.

use crate::shape::{Lettering, Shape, Size, Strip};
use ab_glyph::FontRef;
use std::sync::LazyLock;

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
