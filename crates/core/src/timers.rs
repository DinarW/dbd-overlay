//! What the player can time, and where the timers go on the screen.

use crate::{
    keys::{check_other, Chord},
    layout::{Position, Rect, MARGIN},
};
use serde::{Deserialize, Serialize};
use std::{ops::RangeInclusive, time::Duration};

/// What a timer is for. The names are translated in ui/i18n.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Endurance and Haste, which every unhooked survivor gets.
    UnhookProtection,
    /// Makes that protection longer.
    BorrowedTime,
    OffTheRecord,
    /// Also called Will to Live.
    DecisiveStrike,
    MadeForThis,
    WereGonnaLiveForever,
    Exhausted,
    /// Until a carried survivor is free.
    Wiggle,
    Reassurance,
    CorruptIntervention,
    DeadMansSwitch,
    DragonsGrip,
    Bamboozle,
    /// The Oni's power.
    BloodFury,
    /// Until the Twin on a survivor's back goes away by himself.
    Victor,
    /// Whatever the player wants.
    Own,
}

impl Effect {
    pub const ALL: [Effect; 16] = {
        use Effect::*;
        [
            OffTheRecord,
            DecisiveStrike,
            BorrowedTime,
            UnhookProtection,
            MadeForThis,
            WereGonnaLiveForever,
            Exhausted,
            Wiggle,
            Reassurance,
            CorruptIntervention,
            DeadMansSwitch,
            DragonsGrip,
            Bamboozle,
            BloodFury,
            Victor,
            Own,
        ]
    };

    /// How long the effect lasts in the game, with the best version of a perk.
    /// As of game version 10.3.2. The settings offer the same numbers, in
    /// ui/timer-list.js.
    pub fn seconds(self) -> u16 {
        match self {
            Effect::UnhookProtection | Effect::MadeForThis | Effect::WereGonnaLiveForever => 10,
            Effect::Wiggle | Effect::Bamboozle => 16,
            Effect::BorrowedTime | Effect::Victor => 20,
            Effect::Reassurance | Effect::DragonsGrip | Effect::Own => 30,
            Effect::OffTheRecord | Effect::Exhausted | Effect::DeadMansSwitch => 40,
            Effect::BloodFury => 45,
            Effect::DecisiveStrike => 60,
            Effect::CorruptIntervention => 120,
        }
    }

    /// What pressing the key again takes away. The others start again.
    pub fn shortened_by(self) -> Option<Duration> {
        // The Oni loses this for every survivor he downs.
        (self == Effect::BloodFury).then_some(Duration::from_secs(7))
    }
}

/// The color of a circle. The values are in ui/look.css.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    #[default]
    Violet,
    Blue,
    Green,
    Orange,
    Red,
    White,
}

/// Where the player put a timer: how much of the free room is left of it and
/// above it, in thousandths. So it is on every screen, whatever its size is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreePlace {
    pub x: u16,
    pub y: u16,
}

const WHOLE: u16 = 1000;

impl FreePlace {
    pub(crate) fn repaired(self) -> Self {
        Self {
            x: self.x.min(WHOLE),
            y: self.y.min(WHOLE),
        }
    }

    /// Where something of this size is on a screen if the player put it here.
    pub(crate) fn on(self, screen: Rect, width: i32, height: i32) -> Rect {
        let part = |share: u16, whole: i32| {
            (f64::from(share) / f64::from(WHOLE) * f64::from(whole)).round() as i32
        };
        Rect {
            x: screen.x + part(self.x, screen.width - width),
            y: screen.y + part(self.y, screen.height - height),
            width,
            height,
        }
    }
}

/// A countdown that the player starts with a key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerkTimer {
    pub effect: Effect,
    /// Only the player's own timers have a name.
    #[serde(default)]
    pub name: String,
    pub seconds: u16,
    #[serde(default)]
    pub key: Option<Chord>,
    /// Percent.
    #[serde(default = "whole")]
    pub size: u8,
    /// Percent.
    #[serde(default = "whole")]
    pub opacity: u8,
    #[serde(default)]
    pub color: Color,
    /// `None` if it stands beside the map.
    #[serde(default)]
    pub place: Option<FreePlace>,
}

fn whole() -> u8 {
    100
}

/// How long a timer can run. The numbers are also in ui/timer-list.js, like all
/// of these.
pub const SECONDS: RangeInclusive<u16> = 1..=3600;
pub const TIMER_SIZE: RangeInclusive<u8> = 50..=200;
pub const TIMER_OPACITY: RangeInclusive<u8> = 20..=100;
pub const MOST_TIMERS: usize = 8;
/// Letters in the name of a timer. Longer ones are cut off on the screen.
pub const LONGEST_NAME: usize = 20;

impl PerkTimer {
    pub fn new(effect: Effect, key: Option<Chord>) -> Self {
        Self {
            effect,
            name: String::new(),
            seconds: effect.seconds(),
            key,
            size: whole(),
            opacity: whole(),
            color: Color::default(),
            place: None,
        }
    }

    pub fn time(&self) -> Duration {
        Duration::from_secs(self.seconds.into())
    }

    /// Whether this timer can go on with what the other one was counting.
    pub fn counts_like(&self, other: &Self) -> bool {
        (self.effect, self.seconds) == (other.effect, other.seconds)
    }

    /// Brings numbers into range and removes a key that can't work. `taken` has
    /// the keys it can't share.
    pub(crate) fn repair(&mut self, taken: &[Chord]) {
        self.seconds = self.seconds.clamp(*SECONDS.start(), *SECONDS.end());
        self.size = self.size.clamp(*TIMER_SIZE.start(), *TIMER_SIZE.end());
        self.opacity = (self.opacity).clamp(*TIMER_OPACITY.start(), *TIMER_OPACITY.end());
        self.name = self.name.chars().take(LONGEST_NAME).collect();
        self.place = self.place.map(FreePlace::repaired);
        // Can also happen when an older version of the overlay had no timers
        // and the player gave one of their keys to the map.
        self.key = (self.key.take()).filter(|key| check_other(key, taken).is_ok());
    }
}

/// Space for one timer of 100 %, in percent of the screen height, as in
/// ui/timers.css.
const WIDTH: f64 = 10.8;
const HEIGHT: f64 = 10.8;
/// More for the arrow of Borrowed Time, which lies on the right of its circle.
const ARROW: f64 = 0.8;
/// More for the seconds that are left.
const NUMBER: f64 = 3.0;
/// More for the name of the player's own ones.
const NAME: f64 = 3.2;
/// So many timers of 100 % stand in a row beside the map.
const IN_A_ROW: i32 = 4;
/// When there isn't enough room beside the map, its timers get smaller.
const SHRUNK: [f64; 5] = [1.0, 0.85, 0.7, 0.55, 0.4];

/// Where one timer goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimerPlace {
    /// Its place in the settings.
    pub timer: usize,
    pub drawn: Rect,
    /// One percent of its size on the screen, in pixels.
    pub unit: f64,
}

/// Where the timers go.
#[derive(Clone, Debug, PartialEq)]
pub struct TimersPlace {
    /// The window. It has room for all timers of the settings, so it stays where
    /// it is when one starts or ends.
    pub window: Rect,
    /// Only those that are on the screen now.
    pub timers: Vec<TimerPlace>,
}

/// The screen as the timers see it.
#[derive(Clone, Copy)]
pub struct Surroundings<'a> {
    pub screen: Rect,
    /// Where the map is, or would be if it were open.
    pub map: Rect,
    pub position: Position,
    /// The parts of the screen that are read. Timers beside the map keep away
    /// from them if they can.
    pub read: &'a [Rect],
    /// The width that the settings cover on the left.
    pub taken: i32,
    /// Whether the seconds stand below the timers.
    pub seconds: bool,
}

/// The end of their space where the timers in a row stand.
#[derive(Clone, Copy)]
enum Align {
    Start,
    Center,
    End,
}

/// The space for the timers beside the map.
struct Beside {
    space: Rect,
    align: Align,
    /// They stand at the lower end, because the map is below.
    at_bottom: bool,
    shrunk: f64,
}

struct Room<'a> {
    around: Surroundings<'a>,
    timers: &'a [PerkTimer],
    /// The part of the screen that timers can be on.
    usable: Rect,
}

impl Room<'_> {
    fn unit(&self, timer: usize) -> f64 {
        f64::from(self.around.screen.height) / 100.0 * f64::from(self.timers[timer].size) / 100.0
    }

    fn size(&self, timer: usize, shrunk: f64) -> (i32, i32) {
        let mut height = HEIGHT;
        if self.around.seconds {
            height += NUMBER;
        }
        if !self.timers[timer].name.is_empty() {
            height += NAME;
        }
        let arrow = if self.has_arrow(timer) { ARROW } else { 0.0 };
        let unit = self.unit(timer) * shrunk;
        let pixels = |units: f64| (units * unit).round() as i32;
        (pixels(WIDTH + arrow), pixels(height))
    }

    fn has_arrow(&self, timer: usize) -> bool {
        self.timers[timer].effect == Effect::BorrowedTime
    }

    fn beside_the_map(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.timers.len()).filter(|timer| self.timers[*timer].place.is_none())
    }

    /// Fills rows of this width.
    fn rows(
        &self,
        timers: impl Iterator<Item = usize>,
        width: i32,
        shrunk: f64,
    ) -> Vec<Vec<usize>> {
        let mut rows: Vec<Vec<usize>> = vec![];
        let mut left = 0;
        for timer in timers {
            let (needed, _) = self.size(timer, shrunk);
            match rows.last_mut().filter(|_| needed <= left) {
                Some(row) => row.push(timer),
                None => {
                    left = width;
                    rows.push(vec![timer]);
                }
            }
            left -= needed;
        }
        rows
    }

    fn row_size(&self, row: &[usize], shrunk: f64) -> (i32, i32) {
        let sizes = row.iter().map(|timer| self.size(*timer, shrunk));
        sizes.fold((0, 0), |(width, height), (w, h)| (width + w, height.max(h)))
    }

    /// Places for all timers beside the map, the best one first.
    fn spaces(&self, shrunk: f64) -> Vec<Beside> {
        use Position::*;
        let (map, usable) = (self.around.map, self.usable);
        let gap = (f64::from(self.around.screen.height) * MARGIN).round() as i32;
        let (right, bottom) = (map.x + map.width, map.y + map.height);
        let (usable_right, usable_bottom) = (usable.x + usable.width, usable.y + usable.height);

        let unit = f64::from(self.around.screen.height) / 100.0 * shrunk;
        let widest = self.beside_the_map().map(|t| self.size(t, shrunk).0).max();
        let arrows = self.beside_the_map().filter(|timer| self.has_arrow(*timer));
        let arrows: f64 = arrows.map(|timer| ARROW * self.unit(timer) * shrunk).sum();
        let row = IN_A_ROW * (WIDTH * unit).round() as i32 + arrows.ceil() as i32;
        let row = row.max(widest.unwrap_or(0));
        let space = |x: i32, y: i32, width: i32, align, at_bottom| {
            let rows = self.rows(self.beside_the_map(), width, shrunk);
            let height = rows.iter().map(|row| self.row_size(row, shrunk).1).sum();
            let y = if at_bottom { y - height } else { y };
            let space = Rect {
                x,
                y,
                width,
                height,
            };
            Beside {
                space,
                align,
                at_bottom,
                shrunk,
            }
        };
        let in_line = row.min(usable.width);
        let (x, align) = match self.around.position {
            TopLeft | Left | BottomLeft => (map.x, Align::Start),
            Top | Center | Bottom => (map.x + (map.width - in_line) / 2, Align::Center),
            TopRight | Right | BottomRight => (right - in_line, Align::End),
        };
        let x = x.clamp(usable.x, usable_right - in_line);
        let on_right = row.min(usable_right - right - gap);
        let on_left = row.min(map.x - gap - usable.x);
        let mut spaces = vec![
            space(x, bottom + gap, in_line, align, false),
            space(x, map.y - gap, in_line, align, true),
        ];
        // Beside it, there has to be room for at least one.
        let fits = |width: i32| widest.is_some_and(|widest| widest <= width);
        if fits(on_right) {
            spaces.push(space(right + gap, map.y, on_right, Align::Start, false));
        }
        if fits(on_left) {
            let x = map.x - gap - on_left;
            spaces.push(space(x, map.y, on_left, Align::End, false));
        }
        spaces.retain(|beside| {
            let end = beside.space.y + beside.space.height;
            usable.y <= beside.space.y && end <= usable_bottom
        });
        spaces
    }

    fn best_space(&self) -> Beside {
        let free = |beside: &Beside| {
            let mut read = self.around.read.iter();
            !read.any(|read| read.overlaps(beside.space))
        };
        let mut spaces = SHRUNK.iter().flat_map(|shrunk| self.spaces(*shrunk));
        let best = self.spaces(1.0).into_iter().find(free);
        best.or_else(|| spaces.next()).unwrap_or(Beside {
            // The map fills the screen, so they lie on it.
            space: self.usable,
            align: Align::Start,
            at_bottom: false,
            shrunk: SHRUNK[SHRUNK.len() - 1],
        })
    }

    /// Lines up those of the `shown` timers that stand beside the map.
    fn line_up(&self, beside: &Beside, shown: &[usize]) -> Vec<TimerPlace> {
        let Beside { space, shrunk, .. } = *beside;
        let here = self.beside_the_map().filter(|timer| shown.contains(timer));
        let mut places = vec![];
        let mut used = 0;
        for row in self.rows(here, space.width, shrunk) {
            let (width, height) = self.row_size(&row, shrunk);
            let mut x = space.x
                + match beside.align {
                    Align::Start => 0,
                    Align::Center => (space.width - width) / 2,
                    Align::End => space.width - width,
                };
            // The first row is the one next to the map.
            let y = if beside.at_bottom {
                space.y + space.height - used - height
            } else {
                space.y + used
            };
            used += height;
            for timer in row {
                let (width, height) = self.size(timer, shrunk);
                let drawn = Rect {
                    x,
                    y,
                    width,
                    height,
                };
                x += width;
                let unit = self.unit(timer) * shrunk;
                places.push(TimerPlace { timer, drawn, unit });
            }
        }
        places
    }

    /// The timers that the player put somewhere else.
    fn free(&self) -> impl Iterator<Item = TimerPlace> + '_ {
        let screen = self.around.screen;
        let timers = self.timers.iter().enumerate();
        timers.filter_map(move |(timer, settings)| {
            let place = settings.place?;
            let (width, height) = self.size(timer, 1.0);
            let mut drawn = place.on(screen, width, height);
            // Beside the settings, so the player sees it.
            drawn.x = drawn.x.max(screen.x + self.around.taken);
            let unit = self.unit(timer);
            Some(TimerPlace { timer, drawn, unit })
        })
    }
}

/// Where the timers of the settings go. `shown` are the ones on the screen now.
/// Returns `None` if there are no timers.
pub fn place_timers(
    around: Surroundings,
    timers: &[PerkTimer],
    shown: &[usize],
) -> Option<TimersPlace> {
    let margin = (f64::from(around.screen.height) * MARGIN).round() as i32;
    let room = Room {
        around,
        timers,
        usable: Rect {
            x: around.screen.x + around.taken,
            width: around.screen.width - around.taken,
            ..around.screen
        }
        .grown(-margin),
    };
    let beside = (room.beside_the_map().next()).map(|_| room.best_space());
    let mut places: Vec<_> = room.free().collect();
    let spaces = places.iter().map(|place| place.drawn);
    let space = spaces.chain(beside.as_ref().map(|beside| beside.space));
    let mut window = space.reduce(Rect::around)?.grown(margin / 2);
    if around.taken > 0 {
        // The player may be moving timers, and the window shouldn't change then.
        window = Rect {
            x: around.screen.x + around.taken,
            width: around.screen.width - around.taken,
            ..around.screen
        };
    }
    places.retain(|place| shown.contains(&place.timer));
    places.extend(beside.iter().flat_map(|b| room.line_up(b, shown)));
    places.sort_by_key(|place| place.timer);
    Some(TimersPlace {
        window: window.within(around.screen),
        timers: places,
    })
}

/// The place that the player would have to choose for a timer or a widget to be
/// here.
pub fn free_place(screen: Rect, timer: Rect) -> FreePlace {
    let share = |from: i32, whole: i32| {
        let share = f64::from(from) / f64::from(whole.max(1)) * f64::from(WHOLE);
        share.round().clamp(0.0, f64::from(WHOLE)) as u16
    };
    FreePlace {
        x: share(timer.x - screen.x, screen.width - timer.width),
        y: share(timer.y - screen.y, screen.height - timer.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout::place_map, reader::Spot};

    const HD: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    const TALL: Rect = Rect {
        x: -1080,
        y: 0,
        width: 1080,
        height: 1920,
    };

    fn right(r: Rect) -> i32 {
        r.x + r.width
    }

    fn bottom(r: Rect) -> i32 {
        r.y + r.height
    }

    fn some(count: usize) -> Vec<PerkTimer> {
        vec![PerkTimer::new(Effect::Wiggle, None); count]
    }

    /// Where all of these timers go beside a map of this size, and the map.
    fn place(
        screen: Rect,
        size: u8,
        position: Position,
        taken: i32,
        timers: &[PerkTimer],
    ) -> (TimersPlace, Rect) {
        let read = Spot::ALL.map(|spot| spot.area(screen));
        let map = place_map(screen, size, position, false, taken).drawn;
        let around = Surroundings {
            screen,
            map,
            position,
            read: &read,
            taken,
            seconds: true,
        };
        let all: Vec<_> = (0..timers.len()).collect();
        (place_timers(around, timers, &all).unwrap(), map)
    }

    /// Checks what is true for every place, and returns the space they take.
    fn check(place: &TimersPlace, screen: Rect, count: usize, what: &str) -> Rect {
        assert_eq!(place.timers.len(), count, "{what}");
        assert!(screen.holds(place.window), "{what}");
        for (index, timer) in place.timers.iter().enumerate() {
            assert!(place.window.holds(timer.drawn), "{what}");
            let mut others = place.timers[..index].iter();
            assert!(!others.any(|o| o.drawn.overlaps(timer.drawn)), "{what}");
        }
        let drawn = place.timers.iter().map(|timer| timer.drawn);
        drawn.reduce(Rect::around).unwrap()
    }

    #[test]
    fn timers_are_below_a_map_at_the_top_and_above_one_at_the_bottom() {
        let (below, map) = place(HD, 40, Position::TopRight, 0, &some(2));
        let drawn = check(&below, HD, 2, "below");
        assert_eq!((drawn.y, right(drawn)), (bottom(map) + 22, right(map)));
        assert!((below.timers[0].unit - 10.8).abs() < 1e-9);
        let (above, map) = place(HD, 40, Position::BottomLeft, 0, &some(2));
        let drawn = check(&above, HD, 2, "above");
        assert_eq!((bottom(drawn), drawn.x), (map.y - 22, map.x));
    }

    #[test]
    fn timers_are_beside_a_large_map() {
        let (timers, map) = place(HD, 90, Position::TopRight, 0, &some(2));
        let drawn = check(&timers, HD, 2, "left");
        assert_eq!((right(drawn), drawn.y), (map.x - 22, map.y));
        let (timers, map) = place(HD, 90, Position::BottomLeft, 0, &some(2));
        let drawn = check(&timers, HD, 2, "right");
        assert_eq!((drawn.x, drawn.y), (right(map) + 22, map.y));
    }

    #[test]
    fn timers_never_hide_the_map_or_what_is_read() {
        for screen in [HD, Rect { width: 2560, ..HD }, Rect { width: 1728, ..HD }] {
            let read = Spot::ALL.map(|spot| spot.area(screen));
            for (position, size) in
                (Position::ALL.iter()).flat_map(|p| [15, 40, 60, 95].map(|s| (*p, s)))
            {
                for count in [1, 4, MOST_TIMERS] {
                    let (timers, map) = place(screen, size, position, 0, &some(count));
                    let what = format!("{screen:?} {position:?} {size} {count} {timers:?}");
                    let drawn = check(&timers, screen, count, &what);
                    assert!(!drawn.overlaps(map), "{what}");
                    let hidden_by = |pane| read.iter().any(|read| read.overlaps(pane));
                    if count <= 4 {
                        assert!(!hidden_by(drawn) || hidden_by(map), "{what}");
                        // The end of a match can come while timers are running.
                        let button = Spot::Button.area(screen);
                        assert!(!button.overlaps(drawn), "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn timers_stay_on_screen_beside_the_settings_and_on_tall_screens() {
        let mut large = some(MOST_TIMERS);
        for timer in &mut large {
            timer.size = 200;
        }
        for (screen, taken) in [(HD, 500), (TALL, 0), (TALL, 500), (HD, 0)] {
            for (position, size) in
                (Position::ALL.iter()).flat_map(|p| [15, 40, 95].map(|s| (*p, s)))
            {
                for timers in [&some(MOST_TIMERS), &large] {
                    let (place, _) = place(screen, size, position, taken, timers);
                    let what = format!("{screen:?} {taken} {position:?} {size} {place:?}");
                    check(&place, screen, MOST_TIMERS, &what);
                    assert!(place.timers.iter().all(|t| t.drawn.x >= screen.x + taken));
                }
            }
        }
    }

    #[test]
    fn a_timer_goes_where_the_player_put_it() {
        let mut timers = some(3);
        timers[1].place = Some(FreePlace { x: 0, y: 1000 });
        timers[1].size = 200;
        let (place, _) = place(HD, 40, Position::TopRight, 0, &timers);
        check(&place, HD, 3, "corner");
        let corner = place.timers[1].drawn;
        assert_eq!((corner.x, bottom(corner)), (0, 1080));
        assert!((corner.width - 2 * place.timers[0].drawn.width).abs() <= 1);
        // The others close the gap.
        assert_eq!(right(place.timers[0].drawn), place.timers[2].drawn.x);
        for x in [0, 250, 1000] {
            let wanted = FreePlace { x, y: 333 };
            timers[1].place = Some(wanted);
            let (place, _) = self::place(HD, 40, Position::TopRight, 0, &timers);
            let found = free_place(HD, place.timers[1].drawn);
            assert!(found.x.abs_diff(x) <= 1 && found.y.abs_diff(333) <= 1);
        }
    }

    #[test]
    fn a_timer_needs_more_room_with_the_seconds_or_a_name() {
        let mut timers = some(2);
        timers[1].name = "Hatch".into();
        let map = place_map(HD, 40, Position::TopRight, false, 0).drawn;
        let heights = |seconds| {
            let around = Surroundings {
                screen: HD,
                map,
                position: Position::TopRight,
                read: &[],
                taken: 0,
                seconds,
            };
            let place = place_timers(around, &timers, &[0, 1]).unwrap();
            [0, 1].map(|timer: usize| place.timers[timer].drawn.height)
        };
        assert_eq!(heights(false), [117, 151]);
        assert_eq!(heights(true), [149, 184]);
    }

    #[test]
    fn the_arrow_of_borrowed_time_has_room() {
        let mut timers = some(4);
        timers[1].effect = Effect::BorrowedTime;
        let (place, _) = place(HD, 40, Position::TopRight, 0, &timers);
        check(&place, HD, 4, "arrow");
        let widths = [0, 1].map(|timer: usize| place.timers[timer].drawn.width);
        assert_eq!(widths, [117, 125]);
        let y = place.timers[0].drawn.y;
        assert!(place.timers.iter().all(|t| t.drawn.y == y), "in one row");
        // Two large ones have as much room as four others.
        timers.truncate(2);
        for timer in &mut timers {
            timer.size = 200;
        }
        let (place, _) = self::place(HD, 40, Position::TopRight, 0, &timers);
        assert_eq!(place.timers[0].drawn.y, place.timers[1].drawn.y);
    }

    #[test]
    fn the_window_stays_when_a_timer_starts() {
        let mut timers = some(3);
        timers[2].place = Some(FreePlace { x: 500, y: 500 });
        let map = place_map(HD, 40, Position::TopRight, false, 0).drawn;
        let around = Surroundings {
            screen: HD,
            map,
            position: Position::TopRight,
            read: &[],
            taken: 0,
            seconds: false,
        };
        let one = place_timers(around, &timers, &[1]).unwrap();
        let all = place_timers(around, &timers, &[0, 1, 2]).unwrap();
        assert_eq!(one.window, all.window);
        assert_eq!(one.timers.len(), 1);
        assert_eq!(right(one.timers[0].drawn), right(map));
        assert_eq!(place_timers(around, &[], &[]), None);

        // Beside the settings, it also stays when a timer is moved.
        let around = Surroundings {
            taken: 500,
            ..around
        };
        let before = place_timers(around, &timers, &[2]).unwrap();
        timers[2].place = Some(FreePlace { x: 900, y: 0 });
        let after = place_timers(around, &timers, &[2]).unwrap();
        assert_eq!(before.window, after.window);
        assert_ne!(before.timers, after.timers);
    }
}
