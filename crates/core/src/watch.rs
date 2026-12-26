//! Decides which pictures of the screen are worth reading as text, and notices
//! when a match may have started. Recognising text is by far the most work the
//! overlay does during a match. It is only needed for titles that `title` can't
//! find by their shape.

use crate::{
    reader::{Sighting, CONFIRM_WITHIN},
    title::has_line,
};
use std::time::{Duration, Instant};

/// How long every picture is read once the overlay sees the game again.
const ALERT: Duration = Duration::from_secs(60);
/// The longest time without a look at the title's place and without reading, in
/// case a title goes unnoticed.
const FALLBACK: Duration = Duration::from_secs(5);
/// A black bar that stays this long belongs to a loading screen or to the scene
/// at the start of a match.
const SCENE: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Watch {
    /// Whether the last look at the game succeeded.
    watching: bool,
    alert_until: Option<Instant>,
    last_read: Option<Instant>,
    /// When the black bar appeared that is there now.
    bar_since: Option<Instant>,
    /// Whether the map was found since then.
    found: bool,
    /// Whether the last picture showed the end of a match.
    end_seen: bool,
    /// Whether the end of the last match was noticed already.
    over: bool,
}

impl Watch {
    /// The game can't be seen, so the start of a match may be missed.
    pub fn lose_sight(&mut self) {
        self.watching = false;
        self.bar_since = None;
        self.end_seen = false;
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
        let scene = since.is_some_and(|since| now.duration_since(since) >= SCENE);
        self.over &= !scene;
        !self.found && scene
    }

    /// Takes into account whether the picture shows the end of a match. That is
    /// new once for each match, when a second picture in a row shows it. A map
    /// that the player chooses after that is for the next match.
    pub fn see_end(&mut self, end: bool) -> Option<Sighting> {
        let again = std::mem::replace(&mut self.end_seen, end);
        if !end {
            return None;
        }
        if self.over {
            return Some(Sighting::Known);
        }
        self.over = again;
        Some(if again {
            Sighting::New
        } else {
            Sighting::Unsure
        })
    }

    /// Whether to take a picture of the place where titles are. `sign` tells
    /// whether there seems to be one. That is not always visible, so the overlay
    /// also looks without it at times.
    pub fn should_look(&self, sign: bool, now: Instant) -> bool {
        sign || !self.watching || self.is_alert(now) || self.is_overdue(now)
    }

    fn is_alert(&self, now: Instant) -> bool {
        self.alert_until.is_some_and(|until| now < until)
    }

    fn is_overdue(&self, now: Instant) -> bool {
        self.last_read
            .is_none_or(|last| now.duration_since(last) >= FALLBACK)
    }

    /// Whether to read this picture. `bar` tells whether it has a dark bar.
    pub fn should_read(&mut self, bar: bool, now: Instant) -> bool {
        if !self.watching {
            self.alert_until = Some(now + ALERT);
        }
        self.watching = true;
        let read = bar || self.is_alert(now) || self.is_overdue(now);
        if read {
            self.last_read = Some(now);
        }
        read
    }

    /// Takes into account what the reader found.
    pub fn found(&mut self, sighting: Sighting, now: Instant) {
        self.found |= sighting != Sighting::Unsure;
        self.over &= sighting == Sighting::Unsure;
        self.alert_until = match sighting {
            Sighting::Unsure => self.alert_until.max(Some(now + CONFIRM_WITHIN)),
            // The map is known until the next match.
            Sighting::New | Sighting::Known => None,
        };
    }
}

/// While the title is shown, the game has a black bar along the top and the
/// bottom of the screen, as in a film. Most loading screens are black there too.
/// Programs that change the game's colors can give the bar another dark one, but
/// it is still the same everywhere. `bgra` is the picture that the title is
/// looked for in.
pub fn has_dark_bar(bgra: &[u8], width: usize) -> bool {
    bar_share(bgra, width) >= 98
}

/// Whether a title may be on screen: there is the line below it, or something
/// like the dark bar. `bgra` shows `reader::Spot::Sign`. Taking other things for
/// a title only costs a closer look.
pub fn has_sign(bgra: &[u8], width: usize) -> bool {
    bar_share(bgra, width) >= 90 || has_line(bgra, width)
}

/// How much of the lowest rows has the same dark color, in percent.
fn bar_share(bgra: &[u8], width: usize) -> usize {
    /// The bar is about 50 rows high at the reading size. The lowest rows don't
    /// count, because another program may draw a line or a glow at the edge.
    const ROWS: usize = 34;
    const EDGE: usize = 6;
    const DARK: u8 = 80;
    const SAME: u8 = 6;
    let (pixels, _) = bgra.as_chunks::<4>();
    let end = pixels.len().saturating_sub(EDGE * width);
    let bottom = &pixels[end.saturating_sub(ROWS * width)..end];
    if bottom.is_empty() {
        return 0;
    }
    let usual = [0, 1, 2].map(|channel| {
        let mut values: Vec<u8> = bottom.iter().map(|pixel| pixel[channel]).collect();
        let middle = values.len() / 2;
        *values.select_nth_unstable(middle).1
    });
    let same = |pixel: &&[u8; 4]| (0..3).all(|c| pixel[c].abs_diff(usual[c]) <= SAME);
    if usual.iter().any(|value| *value > DARK) {
        return 0;
    }
    bottom.iter().filter(same).count() * 100 / bottom.len()
}

/// Whether this could be the bottom of the match details: a line of text and
/// hardly anything else. `prepared` has dark text on white.
pub fn has_lone_text(prepared: &[u8], width: usize) -> bool {
    /// A line has a realm and a map, so it crosses many strokes.
    const STROKES: usize = 12;
    /// Letters are about 27 rows high, or 19 with a small interface scale. Not
    /// every row of a letter crosses all of its strokes.
    const BLOCK: usize = 14;
    const ROWS: usize = 9;
    /// In percent. The two lines cover less than 2.
    const MOST_INK: usize = 5;
    let ink = prepared.iter().filter(|pixel| **pixel < 128).count();
    if ink * 100 > prepared.len() * MOST_INK {
        return false;
    }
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
        watch.should_read(false, now)
    }

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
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
    fn everything_is_read_above_a_dark_bar() {
        let (mut watch, now) = calm();
        let mut scene = picture(90);
        scene[15 * WIDTH * 4..].fill(0);
        assert!(has_dark_bar(&scene, WIDTH));
        let mut read = |s| watch.should_read(true, now + seconds(s));
        assert!((1..20).all(&mut read));
        // Purple, as with some color filters.
        for pixel in scene[15 * WIDTH * 4..].as_chunks_mut::<4>().0 {
            *pixel = [61, 0, 38, 255];
        }
        assert!(has_dark_bar(&scene, WIDTH));
        // Another program may draw a glow at the edge of the screen.
        scene[56 * WIDTH * 4..].fill(255);
        assert!(has_dark_bar(&scene, WIDTH));
        // A dark corner isn't a bar.
        scene[40 * WIDTH * 4..].fill(90);
        assert!(!has_dark_bar(&scene, WIDTH));
        assert!(!look(&mut watch, now + seconds(20)));
    }

    #[test]
    fn looks_closely_only_at_signs_of_a_title() {
        let (mut watch, now) = calm();
        assert!(!watch.should_look(false, now + seconds(1)));
        assert!(watch.should_look(true, now + seconds(1)));
        assert!(watch.should_look(false, now + FALLBACK), "to be sure");
        watch.lose_sight();
        assert!(watch.should_look(false, now + seconds(1)));
        assert!(Watch::default().should_look(false, now));

        assert!(!has_sign(&picture(90), WIDTH));
        // Part of the bar may be covered.
        let mut bar = picture(0);
        for row in bar.as_chunks_mut::<{ WIDTH * 4 }>().0 {
            row[..15 * 4].fill(200);
        }
        assert!(has_sign(&bar, WIDTH));
        assert!(!has_dark_bar(&bar, WIDTH));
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
    fn notices_a_match_without_a_map() {
        // The bar is there for some seconds, and then it is gone.
        let ends = |lasts: u64, sighting: Option<Sighting>| {
            let (mut watch, now) = calm();
            assert!(!watch.see_bar(false, now));
            for second in 0..=lasts {
                assert!(!watch.see_bar(true, now + seconds(second)));
            }
            if let Some(sighting) = sighting {
                watch.found(sighting, now + seconds(lasts));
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
    fn notices_the_end_of_each_match_once() {
        use Sighting::*;
        let (mut watch, now) = calm();
        let see = |watch: &mut Watch, ends: &[bool]| -> Vec<Option<Sighting>> {
            ends.iter().map(|end| watch.see_end(*end)).collect()
        };
        // One picture isn't enough.
        assert_eq!(see(&mut watch, &[true, false]), [Some(Unsure), None]);
        assert_eq!(see(&mut watch, &[true, true]), [Some(Unsure), Some(New)]);
        // The player may look at something else and come back.
        assert_eq!(see(&mut watch, &[false, true]), [None, Some(Known)]);
        // The next match starts, with or without its map being found.
        assert_eq!(see(&mut watch, &[false]), [None]);
        watch.see_bar(true, now);
        watch.see_bar(false, now + seconds(5));
        assert_eq!(see(&mut watch, &[true, true]), [Some(Unsure), Some(New)]);
        assert_eq!(see(&mut watch, &[false]), [None]);
        watch.found(New, now);
        assert_eq!(see(&mut watch, &[true, true]), [Some(Unsure), Some(New)]);
    }

    #[test]
    fn a_first_sighting_is_checked_again() {
        let (mut watch, now) = calm();
        watch.found(Sighting::Unsure, now);
        assert!(look(&mut watch, now + Duration::from_millis(300)));
        assert!(!look(&mut watch, now + CONFIRM_WITHIN));
    }
}
