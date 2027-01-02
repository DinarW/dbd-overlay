use crate::streaks::Outcome;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A key with optional modifiers. `code` is the browser's name for the physical
/// key (`KeyboardEvent.code`), so a binding stays on the same key whatever
/// keyboard layout is active. `label` is only what the settings screen shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub code: String,
    pub label: String,
    #[serde(flatten)]
    pub mods: Mods,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Mods {
    pub fn any(self) -> bool {
        self.ctrl || self.alt || self.shift
    }

    fn covers(self, needed: Mods) -> bool {
        (self.ctrl || !needed.ctrl) && (self.alt || !needed.alt) && (self.shift || !needed.shift)
    }
}

impl Chord {
    pub fn new(code: &str, label: &str, mods: Mods) -> Self {
        Self {
            code: code.into(),
            label: label.into(),
            mods,
        }
    }

    pub fn scancode(&self) -> Option<u16> {
        scancode(&self.code)
    }

    /// Whether this key press is meant. Extra modifiers are allowed because
    /// players hold Shift to run and Ctrl to crouch.
    fn is_pressed(&self, scancode: u16, held: Mods) -> bool {
        self.scancode() == Some(scancode) && held.covers(self.mods)
    }

    pub fn is_function_key(&self) -> bool {
        self.code
            .strip_prefix('F')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=12).contains(&n))
    }
}

/// Scan code (set 1) of a physical key. Extended keys carry an 0xE0 prefix.
/// Escape and the modifiers are left out: Escape closes the settings.
pub fn scancode(code: &str) -> Option<u16> {
    const ROWS: [(u16, &str); 3] = [(0x10, "QWERTYUIOP"), (0x1E, "ASDFGHJKL"), (0x2C, "ZXCVBNM")];
    if let Some(letter) = code.strip_prefix("Key") {
        return ROWS.iter().find_map(|(start, row)| {
            (letter.len() == 1)
                .then(|| row.find(letter))
                .flatten()
                .map(|i| start + i as u16)
        });
    }
    Some(match code {
        "Digit1" => 0x02,
        "Digit2" => 0x03,
        "Digit3" => 0x04,
        "Digit4" => 0x05,
        "Digit5" => 0x06,
        "Digit6" => 0x07,
        "Digit7" => 0x08,
        "Digit8" => 0x09,
        "Digit9" => 0x0A,
        "Digit0" => 0x0B,
        "Minus" => 0x0C,
        "Equal" => 0x0D,
        "Backspace" => 0x0E,
        "Tab" => 0x0F,
        "BracketLeft" => 0x1A,
        "BracketRight" => 0x1B,
        "Enter" => 0x1C,
        "Semicolon" => 0x27,
        "Quote" => 0x28,
        "Backquote" => 0x29,
        "Backslash" => 0x2B,
        "Comma" => 0x33,
        "Period" => 0x34,
        "Slash" => 0x35,
        "NumpadMultiply" => 0x37,
        "Space" => 0x39,
        "CapsLock" => 0x3A,
        "F1" => 0x3B,
        "F2" => 0x3C,
        "F3" => 0x3D,
        "F4" => 0x3E,
        "F5" => 0x3F,
        "F6" => 0x40,
        "F7" => 0x41,
        "F8" => 0x42,
        "F9" => 0x43,
        "F10" => 0x44,
        "Numpad7" => 0x47,
        "Numpad8" => 0x48,
        "Numpad9" => 0x49,
        "NumpadSubtract" => 0x4A,
        "Numpad4" => 0x4B,
        "Numpad5" => 0x4C,
        "Numpad6" => 0x4D,
        "NumpadAdd" => 0x4E,
        "Numpad1" => 0x4F,
        "Numpad2" => 0x50,
        "Numpad3" => 0x51,
        "Numpad0" => 0x52,
        "NumpadDecimal" => 0x53,
        "IntlBackslash" => 0x56,
        "F11" => 0x57,
        "F12" => 0x58,
        "NumpadEnter" => 0xE01C,
        "NumpadDivide" => 0xE035,
        "Home" => 0xE047,
        "ArrowUp" => 0xE048,
        "PageUp" => 0xE049,
        "ArrowLeft" => 0xE04B,
        "ArrowRight" => 0xE04D,
        "End" => 0xE04F,
        "ArrowDown" => 0xE050,
        "PageDown" => 0xE051,
        "Insert" => 0xE052,
        "Delete" => 0xE053,
        _ => return None,
    })
}

/// Why a pair of bindings can't be used. The names are translated in ui/i18n.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyError {
    UnsupportedKey,
    /// Windows reserves the settings key for this app everywhere, so a plain
    /// letter would stop working in other programs.
    SettingsKeyTooPlain,
    /// Extra modifiers don't stop the map key from working, so two bindings on
    /// one key would both fire. Only timers may share a key.
    SameKey,
    /// Another program has already reserved the key.
    KeyTaken,
}

pub fn check_pair(map: &Chord, settings: &Chord) -> Result<(), KeyError> {
    if map.scancode().is_none() || settings.scancode().is_none() {
        return Err(KeyError::UnsupportedKey);
    }
    if map.code == settings.code {
        return Err(KeyError::SameKey);
    }
    if !settings.mods.ctrl && !settings.mods.alt && !settings.is_function_key() {
        return Err(KeyError::SettingsKeyTooPlain);
    }
    Ok(())
}

/// Checks the key of a timer, the streaks, the 1v1 timer or the crosshair. `taken` has the keys
/// it can't share.
pub fn check_other<'a>(
    key: &Chord,
    taken: impl IntoIterator<Item = &'a Chord>,
) -> Result<(), KeyError> {
    if key.scancode().is_none() {
        return Err(KeyError::UnsupportedKey);
    }
    if taken.into_iter().any(|taken| taken.code == key.code) {
        return Err(KeyError::SameKey);
    }
    Ok(())
}

/// What the keys of the 1v1 timer do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuelKey {
    /// Starts or stops the chase.
    Clock,
    /// Takes the last press back.
    Back,
    /// The other player is chased.
    Swap,
}

impl DuelKey {
    pub const ALL: [Self; 3] = [Self::Clock, Self::Back, Self::Swap];
}

/// What the player wants with a key press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPress {
    Map,
    Settings,
    Crosshair,
    /// Has the timer's place in the settings.
    Timer(usize),
    /// A match is over.
    Match(Outcome),
    Duel(DuelKey),
}

/// The mouse buttons that a killer throws with. They are the game's default keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrowButton {
    /// Right.
    Power,
    /// Left.
    Attack,
}

/// All keys that the overlay listens for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bindings {
    pub map: Chord,
    pub settings: Chord,
    /// They have no key if the player already used it for something else.
    pub crosshair: Option<Chord>,
    /// For a match that was won or lost.
    pub won: Option<Chord>,
    pub lost: Option<Chord>,
    /// In the order of `DuelKey::ALL`. None has a key while the 1v1 timer is off.
    pub duel: [Option<Chord>; 3],
    /// In the order of the settings. A timer may have no key yet.
    pub timers: Vec<Option<Chord>>,
}

impl Bindings {
    pub fn check(&self) -> Result<(), KeyError> {
        check_pair(&self.map, &self.settings)?;
        let mut taken = vec![&self.map, &self.settings];
        let matches = self.matches().map(|(key, _)| key);
        for key in matches.chain(self.duel.iter().flatten()) {
            check_other(key, taken.iter().copied())?;
            taken.push(key);
        }
        if let Some(key) = &self.crosshair {
            check_other(key, taken.iter().copied())?;
            taken.push(key);
        }
        let mut timers = self.timers.iter().flatten();
        timers.try_for_each(|key| check_other(key, taken.iter().copied()))
    }

    fn matches(&self) -> impl Iterator<Item = (&Chord, Outcome)> {
        let won = self.won.iter().map(|key| (key, Outcome::Won));
        let lost = self.lost.iter().map(|key| (key, Outcome::Lost));
        won.chain(lost)
    }

    /// What a key press leads to. The settings key is left out, because Windows
    /// reports that one separately. One key can start several timers.
    pub fn pressed(&self, scancode: u16, held: Mods) -> Vec<KeyPress> {
        let map = self.map.is_pressed(scancode, held);
        let timers = self.timers.iter().enumerate().filter_map(|(index, key)| {
            let pressed = key.as_ref()?.is_pressed(scancode, held);
            pressed.then_some(KeyPress::Timer(index))
        });
        let crosshair = self.crosshair.iter().filter_map(|key| {
            let pressed = key.is_pressed(scancode, held);
            pressed.then_some(KeyPress::Crosshair)
        });
        let matches = self.matches().filter_map(|(key, outcome)| {
            let pressed = key.is_pressed(scancode, held);
            pressed.then_some(KeyPress::Match(outcome))
        });
        let duel = self
            .duel
            .iter()
            .zip(DuelKey::ALL)
            .filter_map(|(key, what)| {
                let pressed = key.as_ref()?.is_pressed(scancode, held);
                pressed.then_some(KeyPress::Duel(what))
            });
        map.then_some(KeyPress::Map)
            .into_iter()
            .chain(crosshair)
            .chain(matches)
            .chain(duel)
            .chain(timers)
            .collect()
    }
}

/// Finds the presses in raw key events.
#[derive(Default)]
pub struct PressDetector {
    held: HashSet<u16>,
}

impl PressDetector {
    /// Returns true once per press, ignoring the repeats sent while a key is
    /// held.
    pub fn on_key(&mut self, scancode: u16, down: bool) -> bool {
        if !down {
            self.held.remove(&scancode);
            return false;
        }
        self.held.insert(scancode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods {
        ctrl: false,
        alt: false,
        shift: false,
    };
    const SHIFT: Mods = Mods {
        shift: true,
        ..NONE
    };
    const CTRL: Mods = Mods { ctrl: true, ..NONE };

    fn chord(code: &str, mods: Mods) -> Chord {
        Chord::new(code, code, mods)
    }

    #[test]
    fn scancodes_match_the_keyboard() {
        assert_eq!(scancode("KeyM"), Some(0x32));
        assert_eq!(scancode("KeyQ"), Some(0x10));
        assert_eq!(scancode("KeyA"), Some(0x1E));
        assert_eq!(scancode("ArrowUp"), Some(0xE048));
        for bad in ["Escape", "ShiftLeft", "Key", "KeyMN", "Keym", "KeyÄ", ""] {
            assert_eq!(scancode(bad), None, "{bad}");
        }
    }

    #[test]
    fn holding_a_key_counts_once() {
        let mut d = PressDetector::default();
        assert!(d.on_key(0x32, true));
        assert!(!d.on_key(0x32, true));
        assert!(!d.on_key(0x32, false));
        assert!(d.on_key(0x32, true));
    }

    #[test]
    fn plain_key_works_while_running_or_crouching() {
        let m = chord("KeyM", NONE);
        for held in [SHIFT, CTRL] {
            assert!(m.is_pressed(0x32, held));
        }
    }

    #[test]
    fn required_modifier_must_be_held() {
        let m = chord("KeyM", CTRL);
        assert!(!m.is_pressed(0x32, NONE));
        assert!(!m.is_pressed(0x32, SHIFT));
        assert!(m.is_pressed(0x32, CTRL));
    }

    fn bindings(timers: &[Option<&str>]) -> Bindings {
        Bindings {
            map: chord("KeyM", NONE),
            settings: chord("F1", SHIFT),
            crosshair: Some(chord("F4", NONE)),
            won: Some(chord("F6", NONE)),
            lost: Some(chord("F7", NONE)),
            duel: ["KeyJ", "KeyK", "KeyL"].map(|key| Some(chord(key, NONE))),
            timers: timers
                .iter()
                .map(|key| Some(chord((*key)?, NONE)))
                .collect(),
        }
    }

    #[test]
    fn one_key_can_start_several_timers() {
        let keys = bindings(&[Some("F2"), None, Some("F3"), Some("F2")]);
        assert_eq!(keys.check(), Ok(()));
        let pressed = |code| keys.pressed(scancode(code).unwrap(), SHIFT);
        assert_eq!(pressed("KeyM"), [KeyPress::Map]);
        assert_eq!(pressed("F2"), [KeyPress::Timer(0), KeyPress::Timer(3)]);
        assert_eq!(pressed("F3"), [KeyPress::Timer(2)]);
        assert_eq!(pressed("F1"), [], "Windows reports that one");
        assert_eq!(pressed("KeyN"), []);
    }

    #[test]
    fn timers_need_keys_of_their_own() {
        let check = |key| bindings(&[None, Some(key)]).check();
        assert_eq!(check("KeyM"), Err(KeyError::SameKey));
        assert_eq!(check("F1"), Err(KeyError::SameKey));
        assert_eq!(check("Escape"), Err(KeyError::UnsupportedKey));
        assert_eq!(check("KeyN"), Ok(()));
    }

    #[test]
    fn the_crosshair_needs_a_key_of_its_own() {
        let keys = bindings(&[]);
        let f4 = scancode("F4").unwrap();
        assert_eq!(keys.pressed(f4, SHIFT), [KeyPress::Crosshair]);
        assert_eq!(bindings(&[Some("F4")]).check(), Err(KeyError::SameKey));
        let crosshair = Some(chord("F6", NONE));
        let same = Bindings { crosshair, ..keys };
        assert_eq!(same.check(), Err(KeyError::SameKey));
    }

    #[test]
    fn the_1v1_timer_needs_keys_of_its_own() {
        let keys = bindings(&[]);
        for (key, what) in ["KeyJ", "KeyK", "KeyL"].into_iter().zip(DuelKey::ALL) {
            let pressed = keys.pressed(scancode(key).unwrap(), SHIFT);
            assert_eq!(pressed, [KeyPress::Duel(what)]);
            assert_eq!(bindings(&[Some(key)]).check(), Err(KeyError::SameKey));
        }
        let duel = [None, Some(chord("F7", NONE)), None];
        let same = Bindings { duel, ..keys };
        assert_eq!(same.check(), Err(KeyError::SameKey));
    }

    #[test]
    fn rejects_bad_pairs() {
        let m = chord("KeyM", NONE);
        assert_eq!(check_pair(&m, &chord("F1", SHIFT)), Ok(()));
        assert_eq!(check_pair(&m, &chord("F10", NONE)), Ok(()));
        assert_eq!(check_pair(&m, &chord("KeyN", CTRL)), Ok(()));
        assert_eq!(check_pair(&m, &chord("KeyM", CTRL)), Err(KeyError::SameKey));
        assert_eq!(
            check_pair(&m, &chord("KeyN", NONE)),
            Err(KeyError::SettingsKeyTooPlain)
        );
        // Shift+N is how a capital N is typed.
        assert_eq!(
            check_pair(&m, &chord("KeyN", SHIFT)),
            Err(KeyError::SettingsKeyTooPlain)
        );
        assert_eq!(
            check_pair(&m, &chord("Escape", CTRL)),
            Err(KeyError::UnsupportedKey)
        );
    }
}
