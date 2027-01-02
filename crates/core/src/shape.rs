//! Compares part of a picture with text that the game always draws in the same
//! font and place. This still works on snow or grass, where text recognition
//! gives up.

use ab_glyph::{point, Font, FontRef, OutlinedGlyph, PxScale, ScaleFont};
use std::{
    cell::LazyCell,
    collections::{BTreeMap, BTreeSet},
};

/// A letter is drawn at this many places between two pixels.
const PARTS: usize = 4;

/// How the game writes something, at the reading size.
pub struct Lettering {
    /// Rows of a text above and below the baseline.
    above: usize,
    below: usize,
    letters: BTreeMap<char, Letter>,
}

struct Letter {
    /// The space it takes in a text, as a share of the font's size.
    advance: f32,
    /// One for each of the `PARTS`.
    drawings: [Drawing; PARTS],
}

/// A letter on all rows of a text.
struct Drawing {
    /// Where its first column is, seen from the letter's place.
    left: i32,
    width: usize,
    /// How much each pixel is covered.
    pixels: Vec<u8>,
}

/// The game's size of the letters on the screen.
#[derive(Clone, Copy)]
pub struct Size {
    /// Pixels of the screen for each one of the reading size.
    unit: f32,
    /// The font's size in pixels of the screen.
    font: f32,
}

impl Size {
    /// The game only uses whole numbers for the size of a font. `size` is the one
    /// at the reading size.
    pub fn new(size: f32, unit: f32) -> Self {
        Self {
            unit,
            font: (size * unit).round(),
        }
    }

    /// Both whole numbers around it, for a size that isn't known well enough to tell
    /// which one the game takes.
    pub fn either(size: f32, unit: f32) -> [Self; 2] {
        let font = size * unit;
        [font.floor(), font.ceil()].map(|font| Self { unit, font })
    }

    /// The space that a letter takes in a text at the reading size. The game
    /// starts each letter at a whole pixel of the screen, and it doesn't move any
    /// pairs of letters closer together.
    fn advance(self, letter: &Letter) -> f32 {
        (letter.advance * self.font).round() / self.unit
    }
}

impl Lettering {
    /// `size` is the font's, and `above` and `below` are the rows of a text on both
    /// sides of the baseline.
    pub fn new(font: &FontRef, size: f32, (above, below): (usize, usize)) -> Self {
        let units = font.units_per_em().unwrap_or(2048.0);
        let scale = PxScale::from(size * font.height_unscaled() / units);
        let letters = font.codepoint_ids().map(|(id, letter)| {
            let drawings = std::array::from_fn(|part| {
                let place = point(part as f32 / PARTS as f32, above as f32);
                let outline = font.outline_glyph(id.with_scale_and_position(scale, place));
                outline.map_or_else(Drawing::empty, |outline| {
                    Drawing::new(&outline, above + below)
                })
            });
            let advance = font.as_scaled(scale).h_advance(id) / size;
            (letter, Letter { advance, drawings })
        });
        Self {
            above,
            below,
            letters: letters.collect(),
        }
    }

    pub fn rows(&self) -> usize {
        self.above + self.below
    }

    /// Whether the font has all letters of a text.
    #[cfg(test)]
    pub fn has(&self, text: &str) -> bool {
        text.to_uppercase()
            .chars()
            .all(|letter| self.letters.contains_key(&letter))
    }
}

impl Drawing {
    fn empty() -> Self {
        Self {
            left: 0,
            width: 0,
            pixels: vec![],
        }
    }

    fn new(outline: &OutlinedGlyph, rows: usize) -> Self {
        let bounds = outline.px_bounds();
        let (width, top) = (bounds.width() as usize, bounds.min.y as i32);
        let mut pixels = vec![0; width * rows];
        outline.draw(|x, y, covered| {
            let y = y as i32 + top;
            if (x as usize) < width && (0..rows as i32).contains(&y) {
                pixels[y as usize * width + x as usize] = (covered * 255.0).round() as u8;
            }
        });
        Self {
            left: bounds.min.x as i32,
            width,
            pixels,
        }
    }
}

/// What a text looks like.
pub struct Shape<'a> {
    pub width: usize,
    /// The letters, the columns that they start at, and how many of each one's columns
    /// can be seen.
    letters: Vec<(usize, usize, &'a Drawing)>,
    /// How much a pixel is covered on average.
    average: f64,
    /// The square root of the sum of the squares of what each pixel is above that.
    strength: f64,
}

impl<'a> Shape<'a> {
    /// A text in capitals, as the game writes it.
    pub fn new(text: &str, lettering: &'a Lettering, size: Size) -> Self {
        Self::cut(text, lettering, size, usize::MAX)
    }

    /// The same, if something covers all but the first `columns`.
    fn cut(text: &str, lettering: &'a Lettering, size: Size, columns: usize) -> Self {
        let mut x = 0.0;
        let mut letters = vec![];
        for letter in text.to_uppercase().chars() {
            let Some(letter) = lettering.letters.get(&letter) else {
                continue;
            };
            let place = (x * PARTS as f32).round() as usize;
            let drawing = &letter.drawings[place % PARTS];
            let column = ((place / PARTS) as i32 + drawing.left).max(0) as usize;
            let seen = drawing.width.min(columns.saturating_sub(column));
            letters.push((column, seen, drawing));
            x += size.advance(letter);
        }
        letters.retain(|(column, _, _)| *column < columns);
        let ends = letters.iter().map(|(column, seen, _)| column + seen);
        let width = ends.fold((x.ceil() as usize).min(columns), usize::max);
        let pixels = letters.iter().flat_map(|(_, seen, drawing)| {
            let rows = drawing.pixels.chunks_exact(drawing.width.max(1));
            rows.flat_map(|row| &row[..*seen])
        });
        let pixels = pixels.map(|pixel| f64::from(*pixel));
        let (sum, squares) = pixels.fold((0.0, 0.0), |(sum, squares), pixel| {
            (sum + pixel, squares + pixel.powi(2))
        });
        let count = (width * lettering.rows()) as f64;
        Self {
            width,
            letters,
            average: sum / count,
            strength: (squares - sum.powi(2) / count).sqrt(),
        }
    }

    /// How much each pixel is covered.
    #[cfg(test)]
    pub fn draw(&self, rows: usize) -> Vec<u8> {
        let mut picture = vec![0; self.width * rows];
        for (column, _, drawing) in &self.letters {
            let rows = drawing.pixels.chunks_exact(drawing.width.max(1));
            for (row, letter) in picture.chunks_exact_mut(self.width).zip(rows) {
                for (pixel, covered) in row[*column..].iter_mut().zip(letter) {
                    *pixel = (*pixel).max(*covered);
                }
            }
        }
        picture
    }

    /// How much a text that starts `left` pixels into these rows looks like this
    /// one. It is the correlation of both, which counts more the longer the text
    /// is, because a few letters are easily found in any scenery.
    pub fn likeness(&self, rows: &Rows, left: usize) -> f64 {
        let Some(end) = rows.before.get(left + self.width) else {
            return 0.0;
        };
        let start = rows.before[left];
        let (sum, squares) = ((end.0 - start.0) as f64, (end.1 - start.1) as f64);
        let count = (self.width * rows.height.div_ceil(rows.step)) as f64;
        let spread = squares - sum.powi(2) / count;
        if spread < 1.0 {
            return 0.0;
        }
        // Only the letters cover anything.
        let mut covered = 0;
        for (column, seen, drawing) in &self.letters {
            let letter = drawing.pixels.chunks_exact(drawing.width.max(1));
            for (row, letter) in rows.light().zip(letter.step_by(rows.step)) {
                let row = &row[left + column..][..*seen];
                let products = row.iter().zip(letter);
                let products = products.map(|(light, l)| u32::from(*light) * u32::from(*l));
                covered += u64::from(products.sum::<u32>());
            }
        }
        let common = covered as f64 - self.average * sum;
        let strength = self.strength / (rows.step as f64).sqrt();
        common / (spread.sqrt() * strength) * (self.width as f64).sqrt()
    }
}

/// Some rows of a strip, to compare with many shapes.
pub struct Rows<'a> {
    strip: &'a Strip,
    top: usize,
    height: usize,
    step: usize,
    /// The sum of all pixels to the left of each column, and of their squares.
    before: Vec<(i64, i64)>,
}

impl Rows<'_> {
    fn light(&self) -> impl Iterator<Item = &[u8]> {
        let rows = self.strip.light.chunks_exact(self.strip.width);
        rows.skip(self.top).take(self.height).step_by(self.step)
    }
}

/// The part of a picture where a text may be, brought to the size of the shapes.
pub struct Strip {
    pub width: usize,
    light: Vec<u8>,
}

impl Strip {
    /// Takes `columns` and `rows` from a prepared picture, which start at the
    /// corner and are `scale` pixels apart.
    pub fn new(
        prepared: &[u8],
        picture_width: usize,
        (left, top): (f32, f32),
        (columns, rows): (usize, usize),
        scale: f32,
    ) -> Self {
        let height = prepared.len() / picture_width;
        let across: Vec<_> = (0..columns)
            .map(|x| Between::new(left + x as f32 * scale, picture_width))
            .collect();
        let mut light = Vec::with_capacity(columns * rows);
        for y in 0..rows {
            let y = Between::new(top + y as f32 * scale, height);
            let row = |y: usize| &prepared[y * picture_width..][..picture_width];
            let (above, below) = (row(y.first), row(y.second));
            light.extend(across.iter().map(|x| {
                let (a, b) = (x.mix(above), x.mix(below));
                255 - ((a * (256 - y.share) + b * y.share) >> 16) as u8
            }));
        }
        Self {
            width: columns,
            light,
        }
    }

    /// One in `step` of the `height` rows from `top` on.
    pub fn rows(&self, top: usize, height: usize, step: usize) -> Rows<'_> {
        let mut rows = Rows {
            strip: self,
            top,
            height,
            step,
            before: Vec::with_capacity(self.width + 1),
        };
        let mut columns = vec![(0u32, 0u32); self.width];
        for row in rows.light() {
            for ((sum, squares), light) in columns.iter_mut().zip(row) {
                let light = u32::from(*light);
                *sum += light;
                *squares += light * light;
            }
        }
        let mut total = (0, 0);
        rows.before.push(total);
        rows.before.extend(columns.iter().map(|(sum, squares)| {
            total.0 += i64::from(*sum);
            total.1 += i64::from(*squares);
            total
        }));
        rows
    }
}

/// What a text stands for, and its shape.
pub type Named = (&'static str, Shape<'static>);

/// The shapes of names in capitals, with what they stand for. Some are the same in
/// several languages. Only the first `columns` can be seen.
pub fn shapes_of<'a>(
    names: impl IntoIterator<Item = (&'static str, &'a str)>,
    lettering: &'static Lettering,
    size: Size,
    columns: usize,
) -> Vec<Named> {
    let names = names
        .into_iter()
        .map(|(id, name)| (id, name.to_uppercase()));
    let names: BTreeSet<_> = names.collect();
    let shapes = names.iter();
    shapes
        .map(|(id, name)| (*id, Shape::cut(name, lettering, size, columns)))
        .collect()
}

/// How far a text may be from its usual place in a strip, from the left and the
/// top. The usual one is the first.
pub const SHIFTS: [(usize, usize); 5] = [(1, 1), (0, 1), (2, 1), (1, 0), (1, 2)];
/// Only shapes that are a bit alike are looked at closely.
const WORTH_A_LOOK: f64 = 1.0;

/// The text that a picture is most like.
#[derive(Clone, Copy, Debug, Default)]
pub struct Best {
    pub id: &'static str,
    pub likeness: f64,
    /// The likeness, as a share of what the same text drawn cleanly has.
    pub share: f64,
    /// The likeness of the next one that stands for something else.
    pub runner_up: f64,
}

impl Best {
    /// Compares all shapes with a strip that has room for `SHIFTS` around the text.
    /// The first look only takes one in `quick` rows.
    pub fn compare(&mut self, strip: &Strip, shapes: &[Named], rows: usize, quick: usize) {
        let (left, top) = SHIFTS[0];
        let first = strip.rows(top, rows, quick);
        let close = LazyCell::new(|| SHIFTS.map(|(left, top)| (left, strip.rows(top, rows, 1))));
        for (id, shape) in shapes {
            if shape.likeness(&first, left) < WORTH_A_LOOK {
                continue;
            }
            let likeness = close
                .iter()
                .map(|(left, rows)| shape.likeness(rows, *left))
                .fold(0.0, f64::max);
            if likeness > self.likeness {
                let runner_up = if *id == self.id {
                    self.runner_up
                } else {
                    self.likeness
                };
                *self = Self {
                    id,
                    likeness,
                    share: likeness / (shape.width as f64).sqrt(),
                    runner_up,
                };
            } else if *id != self.id {
                self.runner_up = likeness.max(self.runner_up);
            }
        }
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
