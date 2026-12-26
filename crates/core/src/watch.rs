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
/// A black bar that stays this long belongs to a loading screen or to the scene
/// at the start of a match.
const SCENE: Duration = Duration::from_secs(3);
/// Pictures are read about once a second, even while they are taken more often.
const BETWEEN_READS: Duration = Duration::from_millis(900);

#[derive(Default)]
pub struct Watch {
    /// Whether the last look at the game succeeded.
    watching: bool,
    alert_until: Option<Instant>,
    last_read: Option<Instant>,
    /// A map was seen once and has to be checked right away.
    unsure: bool,
    /// When the black bar appeared that is there now.
    bar_since: Option<Instant>,
    /// Whether the map was found since then.
    found: bool,
}

impl Watch {
    /// The game can't be seen, so the start of a match may be missed.
    pub fn lose_sight(&mut self) {
        self.watching = false;
        self.bar_since = None;
    }

    /// Takes into account whether there is a black bar. Returns true when a
    /// scene has just ended in which no map was found. The next match may have
    /// started then.
    pub fn see_bar(&mut self, bar: bool, now: Instant) -> bool {
        if bar {
            if self.bar_since.is_none() {
                self.bar_since = Some(now);
                self.found = false;
            }
            return false;
        }
        let since = self.bar_since.take();
        !self.found && since.is_some_and(|since| now.duration_since(since) >= SCENE)
    }

    /// Whether a title may be on screen that wasn't read yet. It is worth taking
    /// more pictures then.
    pub fn is_searching(&self) -> bool {
        self.bar_since.is_some() && !self.found
    }

    /// Whether to read this picture. `bar` tells whether it has a black bar, and
    /// `prepared` is what `reader::prepare` made of it.
    pub fn should_read(&mut self, bar: bool, prepared: &[u8], width: usize, now: Instant) -> bool {
        if !self.watching {
            self.alert_until = Some(now + ALERT);
        }
        self.watching = true;
        let alert = self.alert_until.is_some_and(|until| now < until);
        let waited = |time| {
            self.last_read
                .is_none_or(|last| now.duration_since(last) >= time)
        };
        let promising = || alert || bar || has_large_text(prepared, width);
        let read = self.unsure || waited(FALLBACK) || waited(BETWEEN_READS) && promising();
        self.unsure = false;
        if read {
            self.last_read = Some(now);
        }
        read
    }

    /// Takes into account what the reader found.
    pub fn found(&mut self, sighting: Sighting, now: Instant) {
        self.unsure = sighting == Sighting::Unsure;
        self.found |= !self.unsure;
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

/// Whether this could be the bottom of the match details: a line of text and
/// hardly anything else. `prepared` has dark text on white.
pub fn has_lone_text(prepared: &[u8], width: usize) -> bool {
    /// A line has a realm and a map, so it is never short.
    const STROKES: usize = 12;
    /// Letters are about 27 rows high, or 19 with a small interface scale.
    const BLOCK: usize = 14;
    const ROWS: usize = 9;
    /// In percent. The two lines cover less than 2.
    const MOST_INK: usize = 5;
    let ink = prepared.iter().filter(|pixel| **pixel < 128).count();
    ink * 100 <= prepared.len() * MOST_INK && has_text_rows(prepared, width, STROKES, BLOCK, ROWS)
}

/// Whether there could be a line of letters as large as in a title: several
/// rows in a block that each cross many thin strokes. `prepared` has dark text
/// on white.
pub fn has_large_text(prepared: &[u8], width: usize) -> bool {
    /// The shortest map name crosses at least 9.
    const STROKES: usize = 5;
    /// Letters of the smallest title are 22 rows high. Not every row of a
    /// letter crosses all of its strokes.
    const BLOCK: usize = 16;
    const ROWS: usize = 12;
    has_text_rows(prepared, width, STROKES, BLOCK, ROWS)
}

/// Whether enough rows in a block cross that many strokes.
fn has_text_rows(
    prepared: &[u8],
    width: usize,
    strokes: usize,
    block: usize,
    enough: usize,
) -> bool {
    let rows: Vec<bool> = prepared
        .chunks_exact(width)
        .map(|row| count_strokes(row) >= strokes)
        .collect();
    rows.windows(block)
        .any(|block| block.iter().filter(|crosses| **crosses).count() >= enough)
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
    fn match_details_are_text_on_an_empty_ground() {
        // 15 letters in 13 rows cover 5 percent of this small picture.
        assert!(has_lone_text(&strokes(15, 13), WIDTH));
        assert!(!has_lone_text(&strokes(6, 13), WIDTH), "too short");
        assert!(!has_lone_text(&strokes(15, 45), WIDTH), "too much");
        assert!(!has_lone_text(&vec![255; WIDTH * HEIGHT], WIDTH));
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
    fn frequent_pictures_are_not_all_read() {
        let (mut watch, now) = calm();
        let pictures = (1..=30).map(|n| now + n * Duration::from_millis(300));
        let read = pictures.filter(|now| watch.should_read(true, &strokes(0, 0), WIDTH, *now));
        assert_eq!(read.count(), 10);
    }

    #[test]
    fn notices_a_match_without_a_map() {
        // The bar is there for some seconds, and then it is gone.
        let ends = |lasts: u64, sighting: Option<Sighting>| {
            let (mut watch, now) = calm();
            assert!(!watch.see_bar(false, now));
            assert!(!watch.is_searching());
            for second in 0..=lasts {
                assert!(!watch.see_bar(true, now + seconds(second)));
            }
            assert!(watch.is_searching());
            if let Some(sighting) = sighting {
                watch.found(sighting, now + seconds(lasts));
                assert_eq!(watch.is_searching(), sighting == Sighting::Unsure);
            }
            let missed = watch.see_bar(false, now + seconds(lasts + 1));
            assert!(!watch.see_bar(false, now + seconds(lasts + 2)), "only once");
            missed
        };
        assert!(ends(5, None));
        assert!(ends(5, Some(Sighting::Unsure)));
        assert!(!ends(5, Some(Sighting::New)));
        assert!(!ends(5, Some(Sighting::Known)));
        assert!(!ends(1, None), "too short");
    }

    #[test]
    fn a_first_sighting_is_checked_again() {
        let (mut watch, now) = calm();
        watch.found(Sighting::Unsure, now);
        assert!(look(&mut watch, now + Duration::from_millis(300)));
        assert!(!look(&mut watch, now + CONFIRM_WITHIN));
    }
}
