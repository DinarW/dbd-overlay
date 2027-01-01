//! Compares part of a picture with text that the game always draws in the same
//! font and place. This still works on snow or grass, where text recognition
//! gives up.

use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};

/// How the game writes something, at the reading size.
pub struct Lettering {
    pub font: FontRef<'static>,
    pub size: f32,
    /// Rows of a text above and below the baseline.
    pub above: usize,
    pub below: usize,
}

impl Lettering {
    pub fn rows(&self) -> usize {
        self.above + self.below
    }

    /// Draws a text in capitals, as the game does. Returns the width and how much
    /// each pixel is covered.
    pub fn draw(&self, text: &str) -> (usize, Vec<u8>) {
        let units = self.font.units_per_em().unwrap_or(2048.0);
        let scale = PxScale::from(self.size * self.font.height_unscaled() / units);
        let font = self.font.as_scaled(scale);
        let mut glyphs = Vec::new();
        let mut x = 0.0;
        let mut previous = None;
        for letter in text.to_uppercase().chars() {
            let id = font.glyph_id(letter);
            x += previous.map_or(0.0, |previous| font.kern(previous, id));
            glyphs.push(id.with_scale_and_position(font.scale(), point(x, self.above as f32)));
            x += font.h_advance(id);
            previous = Some(id);
        }
        let (width, rows) = (x.ceil() as usize, self.rows());
        let mut picture = vec![0; width * rows];
        for outline in glyphs.into_iter().filter_map(|g| font.outline_glyph(g)) {
            let corner = outline.px_bounds().min;
            outline.draw(|x, y, covered| {
                let (x, y) = (x as i32 + corner.x as i32, y as i32 + corner.y as i32);
                if (0..width as i32).contains(&x) && (0..rows as i32).contains(&y) {
                    let pixel = &mut picture[y as usize * width + x as usize];
                    *pixel = (covered * 255.0).round().max(f32::from(*pixel)) as u8;
                }
            });
        }
        (width, picture)
    }
}

/// What a text looks like.
pub struct Shape {
    pub width: usize,
    /// How much brighter each pixel is than the average one.
    pixels: Vec<i16>,
    /// The square root of the sum of their squares.
    strength: f64,
}

impl Shape {
    pub fn new(text: &str, lettering: &Lettering) -> Self {
        let (width, drawn) = lettering.draw(text);
        let sum: i32 = drawn.iter().map(|pixel| i32::from(*pixel)).sum();
        let average = (sum / drawn.len() as i32) as i16;
        let pixels: Vec<i16> = drawn.iter().map(|p| i16::from(*p) - average).collect();
        let squares: f64 = pixels.iter().map(|p| f64::from(*p).powi(2)).sum();
        Self {
            width,
            pixels,
            strength: squares.sqrt(),
        }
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
        let (mut count, mut common) = (0, 0i64);
        let shape = self.pixels.chunks_exact(self.width).step_by(rows.step);
        for (row, shape) in rows.light().zip(shape) {
            let row = &row[left..left + self.width];
            let products = row.iter().zip(shape);
            let products = products.map(|(light, s)| i32::from(*light) * i32::from(*s));
            common += i64::from(products.sum::<i32>());
            count += self.width;
        }
        let spread = squares - sum.powi(2) / count as f64;
        if spread < 1.0 {
            return 0.0;
        }
        let strength = self.strength / (rows.step as f64).sqrt();
        common as f64 / (spread.sqrt() * strength) * (self.width as f64).sqrt()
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
