//! Finds the map name in what the game shows. At the start of a match, that is
//! the map in large white letters at the bottom left, and the realm in gray
//! below it. During the match, the match details have a line with both.

use crate::{
    layout::Rect,
    maps::{self, Map, Names},
};
use std::{
    collections::VecDeque,
    sync::LazyLock,
    time::{Duration, Instant},
};

/// A part of the game's window where it shows which map this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The title at the start of a match.
    Title,
    /// The bottom of the match details, which the player opens with Tab.
    Details,
}

impl Spot {
    pub fn area(self, game: Rect) -> Rect {
        match self {
            Spot::Title => title_area(game),
            Spot::Details => details_area(game),
        }
    }

    /// Height that a picture of the area is brought to before reading, so
    /// letters are equally large on every screen.
    pub fn read_height(self) -> i32 {
        match self {
            Spot::Title => READ_HEIGHT,
            Spot::Details => 302,
        }
    }

    /// Width of the area at the reading height. Keeps its shape, so text isn't
    /// stretched on narrow screens.
    pub fn read_width(self, area: Rect) -> i32 {
        (area.width * self.read_height() / area.height.max(1)).max(1)
    }
}

/// Height the title area is brought to before reading.
const READ_HEIGHT: i32 = 378;
/// The longest titles, those of the police station in Russian, end at about
/// 1380. A 16:9 screen is 1920 wide at this size.
const WIDEST: i32 = 1536;

/// The part of the game window that holds the title. It is generous, because
/// the exact spot depends on the screen shape and the game's interface scale.
/// On screens wider than 16:9, the title may start at the edge or where a 16:9
/// picture in the middle would, so both fit.
fn title_area(game: Rect) -> Rect {
    let height = game.height * 35 / 100;
    let beside = (game.width - game.height * 16 / 9).max(0) / 2;
    let width = (height * WIDEST / READ_HEIGHT + beside).min(game.width);
    Rect {
        x: game.x,
        y: game.y + game.height - height,
        width,
        height,
    }
}

/// The part of the game window with the last lines of the match details. They
/// are in the middle, about a fifth of the height above the bottom.
fn details_area(game: Rect) -> Rect {
    let width = (game.height * 11 / 10).min(game.width);
    Rect {
        x: game.x + (game.width - width) / 2,
        y: game.y + game.height * 78 / 100,
        width,
        height: game.height * 14 / 100,
    }
}

/// Letters are thinner than this many pixels at the reading size.
const THICKEST_STROKE: usize = 11;

/// Contrast below this is texture such as grass, not text.
const FAINT: u8 = 25;

/// Turns a picture of BGRA pixels into dark text on white. Only thin, bright
/// and colorless shapes remain, so the text also stands out on snow or fog.
pub fn prepare(bgra: &[u8], width: usize) -> Vec<u8> {
    keep_letters(&whiteness(bgra), width)
}

/// The weakest color channel. It is high for white and gray, but not for colors.
fn whiteness(bgra: &[u8]) -> Vec<u8> {
    let (pixels, _) = bgra.as_chunks::<4>();
    pixels.iter().map(|[b, g, r, _]| *b.min(g).min(r)).collect()
}

fn keep_letters(light: &[u8], width: usize) -> Vec<u8> {
    // Shrinking bright shapes and growing them again removes the thin ones,
    // which leaves the background.
    let background = spread(&spread(light, width, u8::min), width, u8::max);
    let contrast = light
        .iter()
        .zip(&background)
        .map(|(l, b)| l.saturating_sub(*b));
    contrast
        .map(|c| 255 - c.saturating_sub(FAINT).saturating_mul(4))
        .collect()
}

/// Replaces each pixel by the smallest or largest one in a square around it.
/// Works on whole rows at a time, which the compiler turns into much faster
/// code than looking at one pixel after the other.
fn spread(image: &[u8], width: usize, pick: impl Fn(u8, u8) -> u8) -> Vec<u8> {
    let reach = THICKEST_STROKE / 2;
    let merge = |target: &mut [u8], other: &[u8]| {
        for (value, other) in target.iter_mut().zip(other) {
            *value = pick(*value, *other);
        }
    };
    let mut across = image.to_vec();
    for (target, row) in across
        .chunks_exact_mut(width)
        .zip(image.chunks_exact(width))
    {
        for shift in 1..=reach.min(width - 1) {
            merge(target, &row[shift..]);
            merge(&mut target[shift..], row);
        }
    }
    let mut result = across.clone();
    for shift in (1..=reach).map(|rows| rows * width) {
        if shift < image.len() {
            merge(&mut result, &across[shift..]);
            merge(&mut result[shift..], &across);
        }
    }
    result
}

/// The last few pictures of a scene, laid over each other so that only what is
/// bright in all of them stays bright. The title keeps its place while the camera
/// moves, so this frees it from snow and grass behind it.
#[derive(Default)]
pub struct Layers(VecDeque<Vec<u8>>);

impl Layers {
    /// More of them hide the scenery better. But the title is only there for 4
    /// to 5 seconds, and a picture without it would erase it.
    const COUNT: usize = 6;

    pub fn add(&mut self, bgra: &[u8]) {
        let light = whiteness(bgra);
        // The window has another size now.
        if self.0.back().is_some_and(|last| last.len() != light.len()) {
            self.clear();
        }
        if self.0.len() == Self::COUNT {
            self.0.pop_front();
        }
        self.0.push_back(light);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Does the same as `prepare` for all pictures together, once there are
    /// enough of them.
    pub fn prepare(&self, width: usize) -> Option<Vec<u8>> {
        if self.0.len() < Self::COUNT {
            return None;
        }
        let mut pictures = self.0.iter();
        let mut darkest = pictures.next()?.clone();
        for picture in pictures {
            for (value, other) in darkest.iter_mut().zip(picture) {
                *value = (*value).min(*other);
            }
        }
        Some(keep_letters(&darkest, width))
    }
}

/// A line of recognised text and where it is in the picture.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub area: Rect,
}

impl Line {
    /// Makes a line from the places of its words. Scenery taken for a word can
    /// be of any size, so the middle values count for the height.
    pub fn new(text: String, words: &[Rect]) -> Option<Self> {
        let middle = |value: fn(&Rect) -> i32| {
            let mut values: Vec<i32> = words.iter().map(value).collect();
            values.sort_unstable();
            values[(values.len() - 1) / 2]
        };
        let whole = words.iter().copied().reduce(Rect::around)?;
        let area = Rect {
            y: middle(|word| word.y),
            height: middle(|word| word.height),
            ..whole
        };
        Some(Self { text, area })
    }
}

/// Height of the letters in a title is 34 at the reading size. The game's
/// smallest interface scale shrinks that to about 24. Chat and menu text is
/// smaller still.
const SMALLEST_TITLE: i32 = 22;
/// Letters from this height on are only used for titles. Above the black bar that
/// the game shows with a title, smaller ones are enough.
const SURE_TITLE: i32 = 28;

/// The map whose title is in the picture, if there clearly is one. `bar` tells
/// whether the picture has the black bar of a match that starts.
///
/// A map name alone isn't enough, because it can also be in the chat or a menu.
/// It has to look like the title: large letters, with the right realm in
/// smaller letters directly below. The gray realm can't be read on snow or fog,
/// so a clearly read name in letters as large as a title's also counts.
pub fn find_map(lines: &[Line], bar: bool) -> Option<&'static str> {
    let sure_size = if bar { SMALLEST_TITLE } else { SURE_TITLE };
    // A long name may be split over two lines, or torn into two pieces.
    let pairs = lines
        .iter()
        .flat_map(|a| lines.iter().map(move |b| (a, b)))
        .filter(|(a, b)| continues(a.area, b.area))
        .map(|(a, b)| {
            let letters = a.area.height.min(b.area.height);
            let text = simplify(&format!("{}{}", a.text, b.text));
            (text, a.area.around(b.area), letters)
        });
    let texts: Vec<(String, Rect, i32)> = lines
        .iter()
        .map(|line| (simplify(&line.text), line.area, line.area.height))
        .chain(pairs)
        .filter(|(text, ..)| text.chars().count() >= 3)
        .collect();

    let mut best: Option<(f64, &str)> = None;
    let mut runner_up = 0.0;
    for realm in SIMPLE_REALMS.iter() {
        let realms: Vec<(f64, Rect)> = texts
            .iter()
            .map(|(text, area, _)| (score(text, &realm.names), *area))
            .filter(|(score, _)| *score >= 0.5)
            .collect();
        for (map, names) in &realm.maps {
            for (text, area, letters) in &texts {
                let name_score = score(text, names);
                // The better the name fits, the less the realm has to.
                let needed = if name_score >= 0.85 { 0.5 } else { 0.65 };
                let realm_score = realms
                    .iter()
                    .filter(|(score, below)| *score >= needed && is_title(*area, *letters, *below))
                    .map(|(score, _)| *score)
                    .fold(0.0, f64::max);
                // Short names such as "The Game" could be part of other text.
                let sure = name_score >= 0.85 && *letters >= sure_size && names[0].len() >= 9;
                if name_score < 0.7
                    || (realm_score == 0.0 && !sure)
                    || !realm.sets_apart(text, names)
                {
                    continue;
                }
                let total = name_score + realm_score / 10.0;
                match best {
                    Some((top, id)) if id == map.id => best = Some((total.max(top), id)),
                    Some((top, _)) if total <= top => runner_up = total.max(runner_up),
                    previous => {
                        runner_up = previous.map_or(runner_up, |(top, _)| top);
                        best = Some((total, &map.id));
                    }
                }
            }
        }
    }
    best.filter(|(score, _)| score - runner_up > 0.02)
        .map(|(_, id)| id)
        .or_else(|| bar.then(|| find_part(&texts)).flatten())
}

/// The only map with a name that one of the texts is a large part of. On snow,
/// the white letters are lost wherever the ground is white too.
fn find_part(texts: &[(String, Rect, i32)]) -> Option<&'static str> {
    // How many letters of the text are wrong, in percent, for the name it fits
    // best, and whether it is a large part of that name.
    let compare = |text: &str, names: &SimpleNames| {
        let part = text.chars().count();
        let fits = names.each_ref().map(|name| {
            let large = part * 100 >= name.chars().count() * 45;
            (distance_within(text, name) * 100 / part, !large)
        });
        fits.into_iter().min().unwrap()
    };
    texts
        .iter()
        .filter(|(text, _, letters)| *letters >= SMALLEST_TITLE && text.chars().count() >= 8)
        .find_map(|(text, ..)| {
            let maps = SIMPLE_REALMS.iter().flat_map(|realm| &realm.maps);
            let mut fits: Vec<_> = maps
                .map(|(map, names)| (compare(text, names), map.id.as_str()))
                .collect();
            fits.sort_unstable();
            let ((best, small), id) = fits[0];
            // Any other name has to be clearly worse.
            let clear = fits[1].0 .0 >= best + 20;
            (best <= 15 && !small && clear).then_some(id)
        })
}

/// The map in the match details, where a line has the realm and the map, such as
/// "MACMILLAN ESTATE - COAL TOWER".
pub fn find_in_details(lines: &[Line]) -> Option<&'static str> {
    // A long line may be wrapped, or torn into two pieces.
    let pairs = lines
        .iter()
        .flat_map(|a| lines.iter().map(move |b| format!("{}{}", a.text, b.text)));
    let texts: Vec<String> = lines
        .iter()
        .map(|line| line.text.clone())
        .chain(pairs)
        .map(|text| simplify(&text))
        .collect();
    let mut scores: Vec<(f64, &str)> = SIMPLE_REALMS
        .iter()
        .flat_map(|realm| {
            realm
                .maps
                .iter()
                .map(move |(map, names)| (realm, map, names))
        })
        .map(|(realm, map, names)| {
            let whole = [0, 1, 2].map(|i| format!("{}{}", realm.names[i], names[i]));
            let best = texts.iter().map(|text| score(text, &whole));
            (best.fold(0.0, f64::max), map.id.as_str())
        })
        .collect();
    scores.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (best, id) = scores[0];
    (best >= 0.85 && best - scores[1].0 > 0.02).then_some(id)
}

/// Whether `b` goes on with the text of `a`, to its right or on the next line.
fn continues(a: Rect, b: Rect) -> bool {
    let size = a.height.max(b.height);
    let similar = a.height.min(b.height) * 3 >= size * 2;
    let beside = (a.y - b.y).abs() * 2 < size && (0..size * 2).contains(&(b.x - a.x - a.width));
    let below = (a.x - b.x).abs() < size && (0..size).contains(&(b.y - a.y - a.height));
    similar && (beside || below)
}

/// Whether two texts are placed like a map name and its realm. `letters` is
/// the height of the letters in the name.
fn is_title(name: Rect, letters: i32, realm: Rect) -> bool {
    let gap = realm.y - (name.y + name.height);
    let below = -letters / 2 <= gap && gap <= letters * 3 / 2;
    let aligned = (name.x - realm.x).abs() <= letters;
    // The name is about 1.7 times as large. Accents make lines look taller.
    let larger = letters >= SMALLEST_TITLE && letters * 10 >= realm.height * 13;
    below && aligned && larger
}

/// Decides when a map that was read counts, so a single mistake can't change
/// the map.
#[derive(Default)]
pub struct Sightings {
    candidate: Option<(&'static str, Instant)>,
    accepted: Option<(&'static str, Instant)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sighting {
    /// Seen for the first time. It has to be seen again soon to count.
    Unsure,
    /// Seen twice, so this is the map now.
    New,
    /// Still the title that was accepted before.
    Known,
}

/// The second sighting must come within this time. The title may fade or be
/// missed in between.
pub const CONFIRM_WITHIN: Duration = Duration::from_secs(3);
/// The title stays on screen for a while. Seeing the same one again within this
/// time must not undo a correction the player just made.
const SAME_TITLE: Duration = Duration::from_secs(30);

impl Sightings {
    pub fn see(&mut self, map: &'static str, now: Instant) -> Sighting {
        let recent = |seen: Option<(&str, Instant)>, limit| {
            seen.is_some_and(|(last, time)| last == map && now.duration_since(time) < limit)
        };
        if recent(self.accepted, SAME_TITLE) {
            self.candidate = None;
            self.accepted = Some((map, now));
            Sighting::Known
        } else if recent(self.candidate, CONFIRM_WITHIN) {
            self.candidate = None;
            self.accepted = Some((map, now));
            Sighting::New
        } else {
            self.candidate = Some((map, now));
            Sighting::Unsure
        }
    }
}

/// A name in English, German and Russian, simplified for comparing.
type SimpleNames = [String; 3];

struct SimpleRealm {
    names: SimpleNames,
    maps: Vec<(&'static Map, SimpleNames)>,
}

impl SimpleRealm {
    /// Whether the part of a name was read that sets it apart from similar ones
    /// in the realm. The two wings of the police station share most letters, so
    /// a title without its first word fits both.
    fn sets_apart(&self, text: &str, names: &SimpleNames) -> bool {
        const SIMILAR: f64 = 0.7;
        (0..names.len()).any(|language| {
            let name = &names[language];
            similarity(text, name) >= SIMILAR
                && self
                    .maps
                    .iter()
                    .map(|(_, others)| &others[language])
                    .filter(|other| *other != name && similarity(name, other) >= SIMILAR)
                    .all(|other| {
                        let closer = distance(text, other) as i32 - distance(text, name) as i32;
                        closer * 2 > distance(name, other) as i32
                    })
        })
    }
}

/// Prepared once, because every text is compared with every name.
static SIMPLE_REALMS: LazyLock<Vec<SimpleRealm>> = LazyLock::new(|| {
    let simple = |names: &Names| [&names.en, &names.de, &names.ru].map(|name| simplify(name));
    maps::realms()
        .iter()
        .map(|realm| SimpleRealm {
            names: simple(&realm.name),
            maps: realm
                .maps
                .iter()
                .map(|map| (map, simple(&map.name)))
                .collect(),
        })
        .collect()
});

/// How well a simplified text fits a name in its best language.
fn score(text: &str, names: &SimpleNames) -> f64 {
    names
        .iter()
        .map(|name| similarity(text, name))
        .fold(0.0, f64::max)
}

/// Drops everything text recognition often gets wrong: case, spaces, marks,
/// accents, and Cyrillic letters that look like Latin ones.
fn simplify(text: &str) -> String {
    let mut simple = String::new();
    for c in text
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
    {
        simple.push(match c {
            'а' | 'ä' | 'á' | 'à' => 'a',
            'в' => 'b',
            'е' | 'ё' | 'é' | 'è' | 'ê' => 'e',
            'к' => 'k',
            'м' => 'm',
            'н' => 'h',
            'о' | 'ö' | 'ó' | '0' => 'o',
            'р' => 'p',
            'с' => 'c',
            'т' => 't',
            'у' => 'y',
            'х' => 'x',
            'й' => 'и',
            'ü' | 'ú' => 'u',
            'ß' => 's',
            '1' | 'l' | '|' => 'i',
            other => other,
        });
    }
    simple
}

/// 1 for equal texts, 0 for entirely different ones.
fn similarity(a: &str, b: &str) -> f64 {
    let longest = a.chars().count().max(b.chars().count());
    if longest == 0 {
        return 0.0;
    }
    1.0 - distance(a, b) as f64 / longest as f64
}

/// How many letters have to be added, removed or replaced to get from one text
/// to the other.
fn distance(a: &str, b: &str) -> usize {
    let start = (0..=b.chars().count()).collect();
    *last_distances(a, b, start).last().unwrap()
}

/// The same for the part of `b` that is closest to `a`.
fn distance_within(a: &str, b: &str) -> usize {
    let start = vec![0; b.chars().count() + 1];
    *last_distances(a, b, start).iter().min().unwrap()
}

/// The distances from `a` to every beginning of `b`. `row` has those from an
/// empty text.
fn last_distances(a: &str, b: &str, mut row: Vec<usize>) -> Vec<usize> {
    let b: Vec<char> = b.chars().collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map found in the middle of a match, without a black bar.
    fn seen(lines: &[Line]) -> Option<&'static str> {
        find_map(lines, false)
    }

    fn line(text: &str, x: i32, y: i32, height: i32) -> Line {
        let width = text.chars().count() as i32 * height * 6 / 10;
        let area = Rect {
            x,
            y,
            width,
            height,
        };
        Line {
            text: text.into(),
            area,
        }
    }

    /// A title as the game shows it, measured in a picture of a real match.
    fn title(name: &str, realm: &str) -> Vec<Line> {
        vec![line(name, 90, 184, 34), line(realm, 90, 238, 19)]
    }

    const TREATMENT: Option<&str> = Some("treatment-theatre");

    #[test]
    fn layers_free_the_title_from_a_moving_scene() {
        const WIDTH: usize = 120;
        const HEIGHT: usize = 40;
        // A bright letter stroke that stays, and a blade of grass that moves.
        let picture = |grass: usize| {
            let mut bgra = vec![60; WIDTH * HEIGHT * 4];
            for y in 0..HEIGHT {
                for x in [20, 21, grass, grass + 1] {
                    bgra[(y * WIDTH + x) * 4..][..4].fill(240);
                }
            }
            bgra
        };
        let dark = |prepared: &[u8]| -> Vec<usize> {
            (0..WIDTH)
                .filter(|x| prepared[20 * WIDTH + x] < 128)
                .collect()
        };
        assert_eq!(dark(&prepare(&picture(50), WIDTH)), [20, 21, 50, 51]);
        let mut layers = Layers::default();
        for step in 0..Layers::COUNT {
            assert_eq!(layers.prepare(WIDTH), None);
            layers.add(&picture(50 + step * 10));
        }
        assert_eq!(dark(&layers.prepare(WIDTH).unwrap()), [20, 21]);
        // Another size starts again.
        layers.add(&vec![0; 400]);
        assert_eq!(layers.prepare(WIDTH), None);
    }

    #[test]
    fn finds_every_map_in_every_language() {
        let pick: [fn(&Names) -> &str; 3] = [|n| &n.en, |n| &n.de, |n| &n.ru];
        for realm in maps::realms() {
            for map in &realm.maps {
                for name in pick {
                    let shown = title(
                        &name(&map.name).to_uppercase(),
                        &name(&realm.name).to_uppercase(),
                    );
                    assert_eq!(seen(&shown), Some(map.id.as_str()), "{shown:?}");
                }
            }
        }
    }

    #[test]
    fn copes_with_recognition_mistakes() {
        let shown = title("ЛЕЧЕБНЫИ ЗАЛ", "МЕМОРИАЛЬНЬIЙ ИНСТИТУТ ЛЗРИ");
        assert_eq!(seen(&shown), TREATMENT);
        let shown = title("C0AL T0WER", "MACMILLAN ESTAT");
        assert_eq!(seen(&shown), Some("coal-tower"));
        // Scenery that was taken for text.
        let mut shown = title("ЛЕЧЕБНЫЙ ЗАЛ", "МЕМОРИАЛЬНЫЙ ИНСТИТУТ ЛЭРИ");
        shown.insert(0, line("-- | l", 400, 30, 12));
        shown.push(line("ııl.", 700, 330, 25));
        assert_eq!(seen(&shown), TREATMENT);
    }

    #[test]
    fn small_interface_scale_works_with_the_realm() {
        let shown = [
            line("ИГРА", 90, 184, 24),
            line("МЯСОКОМБИНАТ ГИДЕОН", 90, 222, 13),
        ];
        assert_eq!(seen(&shown), Some("the-game"));
    }

    #[test]
    fn small_interface_scale_works_without_the_realm_above_a_black_bar() {
        let shown = [line("COAL TOWER", 90, 184, 24)];
        assert_eq!(find_map(&shown, true), Some("coal-tower"));
        assert_eq!(find_map(&shown, false), None);
        // Chat and menus are smaller, and short names could be anything.
        assert_eq!(find_map(&[line("COAL TOWER", 90, 184, 19)], true), None);
        assert_eq!(find_map(&[line("THE GAME", 90, 184, 24)], true), None);
    }

    #[test]
    fn a_large_part_of_a_name_is_enough_above_a_black_bar() {
        let resort = Some("mount-ormond-resort");
        for text in ["«ГОРА ОРМОНД»", "КУРОРТ «ГОРА ОР", "OUNT ORMOND RES"]
        {
            let shown = [line(text, 90, 184, 34)];
            assert_eq!(find_map(&shown, true), resort, "{text}");
            assert_eq!(find_map(&shown, false), None, "{text}");
        }
        // Too short, in several names, or too small.
        for (text, height) in [("ОРМОНД", 34), ("RACCOON CITY", 34), ("«ГОРА ОРМОНД»", 19)]
        {
            assert_eq!(
                find_map(&[line(text, 90, 184, height)], true),
                None,
                "{text}"
            );
        }
    }

    #[test]
    fn finds_every_map_in_the_match_details() {
        let pick: [fn(&Names) -> &str; 3] = [|n| &n.en, |n| &n.de, |n| &n.ru];
        for realm in maps::realms() {
            for map in &realm.maps {
                for name in pick {
                    let (realm, name) = (name(&realm.name), name(&map.name));
                    let whole = format!("{realm} - {name}").to_uppercase();
                    let shown = [line(&whole, 875, 72, 27), line("Some_Map", 1087, 115, 27)];
                    assert_eq!(find_in_details(&shown), Some(map.id.as_str()), "{whole}");
                    let torn = [line(realm, 875, 72, 27), line(name, 1100, 72, 27)];
                    assert_eq!(find_in_details(&torn), Some(map.id.as_str()), "{whole}");
                    // One of the two could be from anywhere.
                    assert_eq!(find_in_details(&shown[1..]), None);
                    assert_eq!(find_in_details(&torn[..1]), None, "{realm}");
                }
            }
        }
        assert_eq!(find_in_details(&[]), None);
    }

    #[test]
    fn details_area_is_the_bottom_middle() {
        let screen = Rect {
            x: 100,
            y: 0,
            width: 3840,
            height: 2160,
        };
        let area = Spot::Details.area(screen);
        let expected = Rect {
            x: 832,
            y: 1684,
            width: 2376,
            height: 302,
        };
        assert_eq!(area, expected);
        assert_eq!(Spot::Details.read_width(area), 2376);
    }

    #[test]
    fn noise_does_not_change_the_height_of_a_line() {
        let word = |x, y, height| Rect {
            x,
            y,
            width: 80,
            height,
        };
        let words = [word(90, 184, 34), word(200, 184, 34), word(300, 130, 120)];
        let line = Line::new("COAL TOWER l".into(), &words).unwrap();
        assert_eq!((line.area.y, line.area.height, line.area.x), (184, 34, 90));
        assert!(Line::new(String::new(), &[]).is_none());
    }

    #[test]
    fn joins_split_names() {
        let realm = line("RACCOON CITY", 90, 238, 19);
        let wrapped = [
            line("RACCOON CITY POLICE STATION", 90, 140, 34),
            line("WEST WING", 90, 184, 34),
            realm,
        ];
        assert_eq!(seen(&wrapped), Some("rpd-west-wing"));
        let torn = [
            line("COAL", 90, 184, 34),
            line("TOWER", 192, 184, 34),
            line("MACMILLAN ESTATE", 90, 238, 19),
        ];
        assert_eq!(seen(&torn), Some("coal-tower"));
    }

    /// The longest names are nearly the same, and the game draws a title letter
    /// by letter and lets it break up again.
    #[test]
    fn never_mixes_up_the_two_wings() {
        let station = maps::realms().iter().find(|r| r.id == "raccoon-city");
        let wings = &station.unwrap().maps;
        let shown = title(
            "ЗАПАДНОЕ КРЫЛО ПОЛИЦЕЙСКОГО УЧАСТКА РАККУН-СИ",
            "РАККУН-СИТИ",
        );
        assert_eq!(seen(&shown), Some("rpd-west-wing"));
        for wing in wings {
            for (name, realm) in [
                (&wing.name.en, "RACCOON CITY"),
                (&wing.name.de, "RACCOON CITY"),
                (&wing.name.ru, "РАККУН-СИТИ"),
            ] {
                let letters: Vec<char> = name.to_uppercase().chars().collect();
                for start in 0..letters.len() {
                    for end in (start..=letters.len()).rev().step_by(5) {
                        // Missing at the ends, and missing in the middle.
                        let ends: String = letters[start..end].iter().collect();
                        let middle: String =
                            letters[..start].iter().chain(&letters[end..]).collect();
                        for text in [ends, middle] {
                            let found = seen(&title(&text, realm));
                            assert!(found.is_none_or(|id| id == wing.id), "{text}: {found:?}");
                            let found = find_map(&title(&text, realm), true);
                            assert!(found.is_none_or(|id| id == wing.id), "{text}: {found:?}");
                            let found =
                                find_in_details(&[line(&format!("{realm} - {text}"), 0, 0, 27)]);
                            assert!(found.is_none_or(|id| id == wing.id), "{text}: {found:?}");
                        }
                    }
                }
                // Nearly complete is enough.
                let most: String = letters[..letters.len() * 9 / 10].iter().collect();
                assert_eq!(seen(&title(&most, realm)), Some(wing.id.as_str()));
            }
        }
    }

    #[test]
    fn ignores_names_outside_a_title() {
        let (name, realm) = ("ЛЕЧЕБНЫЙ ЗАЛ", "МЕМОРИАЛЬНЫЙ ИНСТИТУТ ЛЭРИ");
        assert_eq!(seen(&[]), None);
        // Only one of the two, unless the name is as large as in a title.
        assert_eq!(seen(&[line(name, 90, 184, 34)]), TREATMENT);
        assert_eq!(seen(&[line(name, 90, 184, 25)]), None);
        assert_eq!(seen(&[line("THE GAME", 90, 184, 34)]), None);
        assert_eq!(seen(&[line(realm, 90, 238, 19)]), None);
        // Chat lines are all the same size.
        let chat = [line(name, 90, 200, 19), line(realm, 90, 225, 19)];
        assert_eq!(seen(&chat), None);
        // Too far apart, side by side, or in the wrong order.
        let apart = [line(name, 90, 50, 25), line(realm, 90, 238, 19)];
        assert_eq!(seen(&apart), None);
        let beside = [line(name, 90, 184, 25), line(realm, 500, 190, 19)];
        assert_eq!(seen(&beside), None);
        let swapped = [line(realm, 90, 150, 19), line(name, 90, 184, 25)];
        assert_eq!(seen(&swapped), None);
        // A realm the map isn't in.
        let other = [line(name, 90, 184, 25), line("ФЕРМА КОЛДВИНД", 90, 222, 14)];
        assert_eq!(seen(&other), None);
        // The shared half of the two police station names.
        let half = title("RACCOON CITY POLICE STATION", "RACCOON CITY");
        assert_eq!(seen(&half), None);
        assert_eq!(seen(&title("ИГРАТЬ", "ИГРАТЬ: СОБЫТИЕ")), None);
    }

    #[test]
    fn a_map_counts_once_it_is_seen_twice() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut seen = Sightings::default();
        assert_eq!(seen.see("a", at(0)), Sighting::Unsure);
        // Something else in between doesn't count for either.
        assert_eq!(seen.see("b", at(300)), Sighting::Unsure);
        assert_eq!(seen.see("a", at(600)), Sighting::Unsure);
        assert_eq!(seen.see("a", at(900)), Sighting::New);
        assert_eq!(seen.see("a", at(1200)), Sighting::Known);
        // Two sightings far apart are two mistakes, not a title.
        assert_eq!(seen.see("b", at(5_000)), Sighting::Unsure);
        assert_eq!(seen.see("b", at(9_000)), Sighting::Unsure);
        // The same map in a later match counts again.
        assert_eq!(seen.see("a", at(60_000)), Sighting::Unsure);
        assert_eq!(seen.see("a", at(60_300)), Sighting::New);
    }

    #[test]
    fn title_area_is_the_bottom_left() {
        let screen = Rect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        };
        assert_eq!(
            title_area(screen),
            Rect {
                x: 0,
                y: 1404,
                width: 3072,
                height: 756
            }
        );
        let wide = Rect {
            x: 100,
            y: 50,
            width: 3440,
            height: 1440,
        };
        assert_eq!(
            title_area(wide),
            Rect {
                x: 100,
                y: 986,
                width: 2488,
                height: 504
            }
        );
        // Text keeps its shape, also where the game is narrower than the area.
        assert_eq!(Spot::Title.read_width(title_area(wide)), 1866);
        let narrow = Rect {
            width: 1024,
            height: 768,
            ..screen
        };
        let area = title_area(narrow);
        assert_eq!((area.width, area.height), (1024, 268));
        assert_eq!(Spot::Title.read_width(area), 1444);
    }

    #[test]
    fn keeps_thin_white_shapes_only() {
        const WIDTH: usize = 60;
        let mut picture = vec![[90u8, 90, 90, 255]; WIDTH * 40];
        for y in 5..35 {
            picture[y * WIDTH + 10] = [250, 250, 250, 255]; // a letter's stroke
            picture[y * WIDTH + 20] = [0, 0, 250, 255]; // something thin and red
            picture[y * WIDTH + 30..y * WIDTH + 55].fill([250, 250, 250, 255]); // a wall
        }
        let result = prepare(picture.as_flattened(), WIDTH);
        let at = |x: usize| result[20 * WIDTH + x];
        assert_eq!(at(10), 0);
        assert_eq!([at(3), at(20), at(42)], [255, 255, 255]);
    }
}
