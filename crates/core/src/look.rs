//! Looks at the game about once a second and tells the overlay what it shows.
//! Which pictures are taken and what follows from them is decided here. How a
//! picture is taken is up to the app, so recorded matches can be played too.

use crate::{
    ending::is_over,
    layout::Rect,
    reader::{find_in_details, find_map, prepare, Line, Sighting, Spot},
    title::Titles,
    watch::{has_dark_bar, has_lone_text, has_sign, Watch},
};
use std::time::{Duration, Instant};

/// The title is on screen for a few seconds, so this gives several tries.
pub const INTERVAL: Duration = Duration::from_secs(1);
/// The pause before looking again at something that was just seen for the first
/// time.
const SECOND_LOOK: Duration = Duration::from_millis(300);

/// Where the pictures come from.
pub trait Screen {
    /// Where the game's picture is, if the player is in the game.
    fn game(&self) -> Option<Rect>;
    /// A picture of this area as BGRA pixels, brought to the reading height of
    /// the spot, and its width.
    fn picture(&self, spot: Spot, area: Rect) -> Option<(Vec<u8>, usize)>;
    /// What each text recognition reads in a prepared picture.
    fn read(&self, prepared: &[u8], width: usize) -> Vec<Vec<Line>>;
}

/// Who wants to know what the game shows.
pub trait Observer {
    /// Called before each look, whether the game is there or not.
    fn looking(&self);
    /// Asked before each picture of an area is taken.
    fn wants(&self, spot: Spot, area: Rect) -> bool;
    /// This map was found. Returns how it was seen.
    fn found(&self, spot: Spot, map: &'static str) -> Sighting;
    /// A match may have started without its map being found.
    fn missed(&self);
    /// A match has ended.
    fn over(&self);
}

#[derive(Default)]
pub struct Looks {
    watch: Watch,
    titles: Titles,
}

impl Looks {
    /// Looks at the game once. Returns the pause until the next look.
    pub fn look(
        &mut self,
        screen: &impl Screen,
        observer: &impl Observer,
        now: Instant,
    ) -> Duration {
        observer.looking();
        let Some(game) = screen.game() else {
            self.watch.lose_sight();
            return INTERVAL;
        };
        let sighting = self
            .look_for_title(game, screen, observer, now)
            .or_else(|| look_for_details(game, screen, observer));
        if let Some(sighting) = sighting {
            self.watch.found(sighting, now);
        }
        let button = take(Spot::Button, game, screen, observer);
        let over = button.is_some_and(|(pixels, width)| is_over(&pixels, width, game.height));
        let end = self.watch.see_end(over);
        if end == Some(Sighting::New) {
            observer.over();
        }
        if [sighting, end].contains(&Some(Sighting::Unsure)) {
            SECOND_LOOK
        } else {
            INTERVAL
        }
    }

    fn look_for_title(
        &mut self,
        game: Rect,
        screen: &impl Screen,
        observer: &impl Observer,
        now: Instant,
    ) -> Option<Sighting> {
        let area = Spot::Title.area(game);
        let sign = observer
            .wants(Spot::Title, area)
            .then(|| screen.picture(Spot::Sign, Spot::Sign.area(game)))
            .flatten();
        let Some((sign, width)) = sign else {
            self.watch.lose_sight();
            return None;
        };
        let title = self
            .watch
            .should_look(has_sign(&sign, width), now)
            .then(|| screen.picture(Spot::Title, area))
            .flatten();
        let bar = title
            .as_ref()
            .is_some_and(|(picture, width)| has_dark_bar(picture, *width));
        if self.watch.see_bar(bar, now) {
            observer.missed();
        }
        let (picture, width) = title?;
        let pixels = prepare(&picture, width);
        let mut map = self.titles.find(&pixels, width, game.height, bar);
        if map.is_none() && self.watch.should_read(bar, now) {
            let texts = screen.read(&pixels, width);
            map = texts.iter().find_map(|lines| find_map(lines, bar));
        }
        map.map(|map| observer.found(Spot::Title, map))
    }
}

fn look_for_details(
    game: Rect,
    screen: &impl Screen,
    observer: &impl Observer,
) -> Option<Sighting> {
    let (pixels, width) = take(Spot::Details, game, screen, observer)
        .filter(|(pixels, width)| has_lone_text(pixels, *width))?;
    let texts = screen.read(&pixels, width);
    let map = texts.iter().find_map(|lines| find_in_details(lines))?;
    Some(observer.found(Spot::Details, map))
}

/// A prepared picture of this spot and its width, unless nobody wants it.
fn take(
    spot: Spot,
    game: Rect,
    screen: &impl Screen,
    observer: &impl Observer,
) -> Option<(Vec<u8>, usize)> {
    let area = spot.area(game);
    let wanted = observer.wants(spot, area);
    let (picture, width) = wanted.then(|| screen.picture(spot, area)).flatten()?;
    Some((prepare(&picture, width), width))
}
