//! Decides which pictures of the screen are worth reading. Recognising text is
//! by far the most work the overlay does during a match, but a title only
//! appears at the start of one.
//!
//! None of the signs below is needed for a title to be found. They only make
//! reading more frequent, and the reader still looks now and then without them.

use crate::reader::{Sighting, CONFIRM_WITHIN};
use std::time::{Duration, Instant};

/// How long every picture is read once the overlay sees the game again.
const ALERT: Duration = Duration::from_secs(60);
/// The longest time without reading, in case a title goes unnoticed.
const FALLBACK: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Watch {
    /// Whether the last look at the game succeeded.
    watching: bool,
    alert_until: Option<Instant>,
    last_read: Option<Instant>,
}

impl Watch {
    /// The game can't be seen, so the start of a match may be missed.
    pub fn lose_sight(&mut self) {
        self.watching = false;
    }

    /// Whether to read this picture. `bar` tells whether it has a black bar, and
    /// `prepared` is what `reader::prepare` made of it.
    pub fn should_read(&mut self, bar: bool, prepared: &[u8], width: usize, now: Instant) -> bool {
        if !self.watching {
            self.alert_until = Some(now + ALERT);
        }
        self.watching = true;
        let alert = self.alert_until.is_some_and(|until| now < until);
        let overdue = self
            .last_read
            .is_none_or(|last| now.duration_since(last) >= FALLBACK);
        let read = alert || overdue || bar || has_large_text(prepared, width);
        if read {
            self.last_read = Some(now);
        }
        read
    }

    /// Takes into account what the reader found.
    pub fn found(&mut self, sighting: Sighting, now: Instant) {
        self.alert_until = match sighting {
            Sighting::Unsure => self.alert_until.max(Some(now + CONFIRM_WITHIN)),
            // The map is known until the next match.
            Sighting::New | Sighting::Known => None,
        };
    }
}

/// While the title is shown, the game has a black bar along the top and the
/// bottom of the screen, as in a film. Most loading screens are black there too.
/// `bgra` is the picture that the title is looked for in.
pub fn has_black_bar(bgra: &[u8], width: usize) -> bool {
    /// The bar is about 60 rows high at the reading size.
    const ROWS: usize = 40;
    const BLACK: u8 = 16;
    let (pixels, _) = bgra.as_chunks::<4>();
    let bottom = &pixels[pixels.len().saturating_sub(ROWS * width)..];
    let black = bottom
        .iter()
        .filter(|[b, g, r, _]| *b.max(g).max(r) <= BLACK)
        .count();
    black * 100 >= bottom.len() * 98
}

/// Whether there could be a line of letters as large as in a title: several
/// rows in a block that each cross many thin strokes. `prepared` has dark text
/// on white.
fn has_large_text(prepared: &[u8], width: usize) -> bool {
    /// The shortest map name crosses at least 9.
    const STROKES: usize = 5;
    /// Letters of the smallest title are 22 rows high. Not every row of a
    /// letter crosses all of its strokes.
    const BLOCK: usize = 16;
    const ROWS: usize = 12;
    let rows: Vec<bool> = prepared
        .chunks_exact(width)
        .map(|row| count_strokes(row) >= STROKES)
        .collect();
    rows.windows(BLOCK)
        .any(|block| block.iter().filter(|crosses| **crosses).count() >= ROWS)
}

/// The number of thin dark stretches in a row of pixels.
fn count_strokes(row: &[u8]) -> usize {
    const THICKEST: usize = 14;
    row.chunk_by(|a, b| (*a < 128) == (*b < 128))
        .filter(|stretch| stretch[0] < 128 && stretch.len() <= THICKEST)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 200;
    const HEIGHT: usize = 60;

    fn picture(gray: u8) -> Vec<u8> {
        vec![gray; WIDTH * HEIGHT * 4]
    }

    /// Upright strokes of a height, like large letters.
    fn strokes(count: usize, height: usize) -> Vec<u8> {
        let mut prepared = vec![255; WIDTH * HEIGHT];
        for y in 10..10 + height {
            for stroke in 0..count {
                prepared[y * WIDTH + 10 + stroke * 12..][..3].fill(0);
            }
        }
        prepared
    }

    /// A watch that has seen the game for long enough to be calm, and the time.
    fn calm() -> (Watch, Instant) {
        let start = Instant::now();
        let mut watch = Watch::default();
        assert!(look(&mut watch, start), "reads at once after the start");
        let now = start + ALERT;
        assert!(look(&mut watch, now), "the last reading is long ago");
        (watch, now)
    }

    /// Whether an ordinary scene without text is read.
    fn look(watch: &mut Watch, now: Instant) -> bool {
        watch.should_read(false, &strokes(0, 0), WIDTH, now)
    }

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    #[test]
    fn tells_large_text_from_scenery() {
        assert!(has_large_text(&strokes(9, 22), WIDTH));
        // Grass, small text, a wall.
        assert!(!has_large_text(&strokes(3, 40), WIDTH));
        assert!(!has_large_text(&strokes(15, 11), WIDTH));
        assert!(!has_large_text(&vec![0; WIDTH * HEIGHT], WIDTH));
    }

    #[test]
    fn ordinary_scenes_are_rarely_read() {
        let (mut watch, now) = calm();
        let read = (1..=60).filter(|s| look(&mut watch, now + seconds(*s)));
        assert_eq!(read.count(), 12);
    }

    #[test]
    fn a_title_is_read_without_any_other_sign() {
        let (mut watch, now) = calm();
        let now = now + seconds(1);
        assert!(watch.should_read(false, &strokes(9, 34), WIDTH, now));
    }

    #[test]
    fn everything_is_read_above_a_black_bar() {
        let (mut watch, now) = calm();
        let mut scene = picture(90);
        scene[15 * WIDTH * 4..].fill(0);
        assert!(has_black_bar(&scene, WIDTH));
        let mut read = |s| watch.should_read(true, &strokes(0, 0), WIDTH, now + seconds(s));
        assert!((1..20).all(&mut read));
        // A dark corner isn't a bar.
        scene[50 * WIDTH * 4..].fill(90);
        assert!(!has_black_bar(&scene, WIDTH));
        assert!(!look(&mut watch, now + seconds(20)));
    }

    #[test]
    fn reading_calms_down_once_the_map_is_known() {
        let start = Instant::now();
        let mut watch = Watch::default();
        assert!(look(&mut watch, start));
        assert!(look(&mut watch, start + seconds(1)));
        watch.found(Sighting::New, start + seconds(1));
        assert!(!look(&mut watch, start + seconds(2)));
    }

    #[test]
    fn everything_is_read_after_returning_to_the_game() {
        let (mut watch, now) = calm();
        watch.lose_sight();
        assert!((1..60).all(|s| look(&mut watch, now + seconds(s))));
    }

    #[test]
    fn a_first_sighting_is_checked_again() {
        let (mut watch, now) = calm();
        watch.found(Sighting::Unsure, now);
        assert!(look(&mut watch, now + Duration::from_millis(300)));
        assert!(!look(&mut watch, now + CONFIRM_WITHIN));
    }
}
