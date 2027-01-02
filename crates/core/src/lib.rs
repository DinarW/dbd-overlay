//! The parts of the overlay that don't depend on Windows or Tauri.

pub mod countdowns;
pub mod crosshair;
pub mod duel;
pub mod ending;
mod files;
pub mod keys;
pub mod killers;
pub mod layout;
pub mod lobby;
pub mod look;
pub mod maps;
#[cfg(test)]
mod matches;
pub mod overlay;
pub mod pages;
pub mod pictures;
pub mod presets;
pub mod reader;
pub mod records;
pub mod reshade;
pub mod settings;
mod shape;
pub mod streaks;
pub mod stream;
pub mod timers;
pub mod title;
pub mod visible;
pub mod watch;
pub mod widgets;

/// Whether a window title belongs to the game. The real title has trailing
/// spaces, so spacing and case are ignored.
pub fn is_game_title(title: &str) -> bool {
    let compact: String = title.chars().filter(|c| !c.is_whitespace()).collect();
    compact.eq_ignore_ascii_case("deadbydaylight")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_only_the_game_window() {
        assert!(is_game_title("DeadByDaylight  "));
        assert!(is_game_title("Dead by Daylight"));
        assert!(!is_game_title("Dead by Daylight Wiki - Google Chrome"));
        assert!(!is_game_title(""));
    }
}
