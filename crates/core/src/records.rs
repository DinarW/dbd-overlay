//! The longest win streaks that anyone had with each killer. They come from a
//! website, and only if the player asks for it. The app opens its page once in a
//! while, and what it finds there is read here.

use crate::{files, killers, killers::killers, streaks::MOST};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::Url;

/// The page with the list, which its owner lets the overlay read.
pub const PAGE: &str = "https://dbdstreaks.com/";

/// How old a list gets before it is loaded again.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);
/// How long to wait after it didn't work. Also in the texts of ui/i18n.js.
const PAUSE: Duration = Duration::from_secs(60 * 60);

/// Bytes. The real list has about a thousand.
const LARGEST: usize = 50_000;

/// Whether the window for the list may go to this address. Nothing else is read.
pub fn may_open(address: &Url) -> bool {
    Url::parse(PAGE).is_ok_and(|page| page.origin() == address.origin())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    /// When the list was loaded, in seconds since 1970. 0 is never.
    loaded: u64,
    killers: BTreeMap<String, u16>,
}

/// What src-tauri/src/app/records.js finds on the page. That can have killers that
/// are newer than this version of the overlay.
#[derive(Deserialize)]
struct Found {
    killers: BTreeMap<String, u32>,
}

/// Killers that have another name there.
fn our_name(id: String) -> String {
    match id.as_str() {
        "ghostface" => "ghost-face".into(),
        _ => id,
    }
}

impl Records {
    /// Reads what was found at this time. `None` if that isn't the list: the page
    /// is still loading, or it has changed.
    pub fn read(found: &str, now: SystemTime) -> Option<Self> {
        if found.len() > LARGEST {
            return None;
        }
        let found: Found = serde_json::from_str(found).ok()?;
        let known = found.killers.into_iter().filter_map(|(id, wins)| {
            let (id, wins) = (our_name(id), u16::try_from(wins).ok()?);
            (killers::exists(&id) && (1..=MOST).contains(&wins)).then_some((id, wins))
        });
        let killers: BTreeMap<_, _> = known.collect();
        // Some may not have a record, but not most of them.
        let is_list = killers.len() * 4 >= self::killers().len() * 3;
        is_list.then_some(Self {
            loaded: now.duration_since(UNIX_EPOCH).ok()?.as_secs(),
            killers,
        })
    }

    fn is_old(&self, now: SystemTime) -> bool {
        has_passed(OLD, UNIX_EPOCH + Duration::from_secs(self.loaded), now)
    }

    /// The record for a streak, if the list has one.
    pub fn get(&self, streak: &str) -> Option<u16> {
        self.killers.get(streak).copied()
    }

    /// Reads what was loaded last. It is loaded again if the file is gone.
    pub fn load(path: &Path) -> Self {
        let text = fs::read_to_string(path).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        files::write(path, serde_json::to_string_pretty(self)?.as_bytes())
    }
}

/// Also when the clock was put back.
fn has_passed(time: Duration, since: SystemTime, now: SystemTime) -> bool {
    now.duration_since(since)
        .map_or(true, |passed| passed >= time)
}

/// Decides when the page is opened.
#[derive(Default)]
pub struct Plan {
    /// When it didn't work.
    failed: Option<SystemTime>,
}

impl Plan {
    /// Whether it is time to load the list again.
    pub fn is_due(&self, known: &Records, now: SystemTime) -> bool {
        let paused = self.failed.is_some_and(|at| !has_passed(PAUSE, at, now));
        !paused && known.is_old(now)
    }

    pub fn finished(&mut self, worked: bool, now: SystemTime) {
        self.failed = (!worked).then_some(now);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// Some time in 2027, and seconds after it.
    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds)
    }

    /// What is found if every killer has 100 wins, except for these.
    fn found(others: &[(&str, i32)]) -> String {
        let all = killers().iter().map(|killer| (killer.id.as_str(), 100));
        let found: BTreeMap<_, _> = all.chain(others.iter().copied()).collect();
        json!({ "killers": found }).to_string()
    }

    pub fn records(others: &[(&str, i32)]) -> Records {
        Records::read(&found(others), at(0)).unwrap()
    }

    #[test]
    fn a_list_keeps_what_the_overlay_can_show() {
        let records = records(&[
            ("blight", 1992),
            ("pig", 0),
            ("nurse", 10_000),
            ("someone-new", 5),
            ("ghost-face", 0),
            ("ghostface", 45),
        ]);
        assert_eq!(records.get("blight"), Some(1992));
        assert_eq!(records.get("huntress"), Some(100));
        assert_eq!(records.get("ghost-face"), Some(45), "named in another way");
        for id in ["pig", "nurse", "someone-new", "ghostface", "solo"] {
            assert_eq!(records.get(id), None);
        }
    }

    #[test]
    fn other_answers_are_not_a_list() {
        let long = found(&[]) + &" ".repeat(LARGEST);
        let other = [
            "",
            "null",
            "{}",
            r#"{"killers":{}}"#,
            r#"{"killers":{"pig":170}}"#,
            &found(&[("pig", -1)]),
            &long,
        ];
        for text in other {
            assert_eq!(Records::read(text, at(0)), None, "{text:.40}");
        }
    }

    #[test]
    fn only_the_page_with_the_list_is_opened() {
        let may_open = |address: &str| may_open(&Url::parse(address).unwrap());
        assert!(may_open(PAGE) && may_open("https://dbdstreaks.com/?board=hatch"));
        for other in [
            "http://dbdstreaks.com/",
            "https://dbdstreaks.com.example.com/",
            "https://example.com/",
            "http://tauri.localhost/settings.html",
            "about:blank",
        ] {
            assert!(!may_open(other), "{other}");
        }
    }

    #[test]
    fn the_last_list_is_there_after_a_start() {
        let folder = std::env::temp_dir().join(format!("records-{}", std::process::id()));
        let path = folder.join("records.json");
        assert_eq!(Records::load(&path), Records::default());
        let records = records(&[]);
        records.save(&path).unwrap();
        assert_eq!(Records::load(&path), records);
        fs::write(&path, "broken").unwrap();
        assert_eq!(Records::load(&path), Records::default());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_page_is_opened_once_a_day() {
        const HOUR: u64 = 3600;
        let mut plan = Plan::default();
        assert!(plan.is_due(&Records::default(), at(0)));
        plan.finished(true, at(0));
        let known = records(&[]);
        assert!(!plan.is_due(&known, at(1)));
        assert!(!plan.is_due(&known, at(24 * HOUR - 1)));
        assert!(plan.is_due(&known, at(24 * HOUR)));
        plan.finished(false, at(24 * HOUR));
        assert!(!plan.is_due(&known, at(25 * HOUR - 1)));
        assert!(plan.is_due(&known, at(25 * HOUR)));
        // The clock was put back.
        assert!(plan.is_due(&known, UNIX_EPOCH + Duration::from_secs(1_700_000_000)));
        plan.finished(true, at(25 * HOUR));
        assert!(!plan.is_due(&known, at(2 * HOUR)));
    }
}
