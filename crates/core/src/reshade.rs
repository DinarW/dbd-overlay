//! Lets ReShade change its preset with the map.
//!
//! ReShade only changes it when the player presses one of its keys, and the
//! overlay never presses keys in the game. So keys that players press all the
//! time become ReShade's keys for a folder, `NOW`. ReShade takes the preset in
//! there. The folder is missing unless a change is waiting, and without it the
//! keys do nothing. So the player's next step or click changes the preset.
//!
//! `NOW` is only a pointer to another folder, which stays. ReShade saves changes
//! in the file that it has loaded, so that has to keep its place. It is a second
//! name of the player's preset (a hard link), so the changes end up there too.

use crate::{
    files,
    presets::{Guesses, Presets},
};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Our folder beside ReShade.ini.
const OURS: &str = "DBD Overlay";
const NOW: &str = "now";
/// The player's ReShade.ini from before the first change. ReShade doesn't take
/// a file with this ending for a preset.
const BACKUP: &str = "ReShade.ini.backup";
/// The left mouse button, Tab, Space, W, A, S and D, as Windows counts keys.
const KEYS: [u8; 7] = [1, 9, 32, 87, 65, 83, 68];
/// Ctrl, Shift and Alt. ReShade can be set to take a key only if exactly these
/// are held too, and survivors hold Shift to run and Ctrl to crouch.
const HELD: [&str; 4] = ["0,0,0", "0,1,0", "1,0,0", "1,1,0"];
/// ReShade writes down which preset it has loaded about a second after a change.
const WRITTEN_DOWN: Duration = Duration::from_secs(5);
/// Presets have about 30 KB.
const LARGEST: u64 = 1 << 20;

/// What only Windows can do.
pub trait Disk {
    /// Whether another program is using this file.
    fn is_busy(&self, file: &Path) -> bool;
    /// Makes `folder` lead to the folder `target`.
    fn point(&self, folder: &Path, target: &Path) -> io::Result<()>;
    /// Takes back what `point` did.
    fn unpoint(&self, folder: &Path) -> io::Result<()>;
}

/// How far the preparations are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    Ready,
    /// ReShade only reads its keys when the game starts, and would write over
    /// them while it runs.
    GameRuns,
    Failed,
}

/// What the overlay knows about the player's ReShade.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Known {
    pub presets: Vec<String>,
    pub guesses: Guesses,
    pub progress: Progress,
}

pub struct ReShade<D> {
    disk: D,
    /// The folder with ReShade.ini.
    folder: PathBuf,
    presets: Vec<String>,
    guesses: Guesses,
    /// ReShade.ini is as it has to be when the presets are switched on, or off.
    prepared_for: Option<bool>,
    progress: Progress,
    /// The preset that was wanted last, and whether ReShade has it yet.
    wanted: Option<String>,
    waiting: bool,
    /// Until then, ReShade.ini may not tell yet that the player has just loaded
    /// a preset that is no longer wanted.
    unsure_until: Instant,
}

impl<D: Disk> ReShade<D> {
    /// Looks for ReShade in the folders where the game may be installed.
    pub fn find(games: &[PathBuf], disk: D) -> Option<Self> {
        let folder = games.iter().find_map(|game| {
            let binaries = game.join("DeadByDaylight").join("Binaries");
            let mut folders = fs::read_dir(binaries).ok()?.flatten();
            folders.find_map(|entry| {
                let folder = entry.path();
                folder.join("ReShade.ini").is_file().then_some(folder)
            })
        })?;
        let presets = list_presets(&folder);
        let guesses = Guesses::new(&presets);
        let reshade = Self {
            disk,
            folder,
            presets,
            guesses,
            prepared_for: None,
            progress: Progress::Ready,
            wanted: None,
            waiting: false,
            unsure_until: Instant::now() + WRITTEN_DOWN,
        };
        // Could be left from a crash.
        let _ = reshade.forget_change();
        Some(reshade)
    }

    pub fn known(&self) -> Known {
        Known {
            presets: self.presets.clone(),
            guesses: self.guesses.clone(),
            progress: self.progress,
        }
    }

    /// Looks for new presets. Also checks ReShade.ini again.
    pub fn look_again(&mut self) {
        self.presets = list_presets(&self.folder);
        self.guesses = Guesses::new(&self.presets);
        self.prepared_for = None;
    }

    /// Call this about once a second, with the map of the current match.
    pub fn update(&mut self, choices: &Presets, map: Option<&str>, now: Instant) {
        self.prepare(choices.on);
        let wanted = choices
            .on
            .then(|| choices.file(map, &self.presets, &self.guesses))
            .flatten();
        if wanted != self.wanted {
            // The old change is out of date in any case.
            if self.waiting {
                if self.forget_change().is_err() {
                    return;
                }
                self.unsure_until = now + WRITTEN_DOWN;
            }
            self.waiting = wanted.is_some();
            self.wanted = wanted;
        }
        if let Some(preset) = self.wanted.clone().filter(|_| self.waiting) {
            // Anything that goes wrong is tried again with the next call.
            let failed = self.change_to(&preset, now).is_err();
            if self.prepared_for == Some(true) {
                self.progress = if failed {
                    Progress::Failed
                } else {
                    Progress::Ready
                };
            }
        }
    }

    /// Call this when the overlay closes. The keys would change to the same
    /// preset again and again otherwise.
    pub fn close(&mut self) {
        let _ = self.forget_change();
    }

    fn ini(&self) -> PathBuf {
        self.folder.join("ReShade.ini")
    }

    fn now(&self) -> PathBuf {
        self.folder.join(OURS).join(NOW)
    }

    fn forget_change(&self) -> io::Result<()> {
        match self.disk.unpoint(&self.now()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Puts our keys into ReShade.ini, or takes them out.
    fn prepare(&mut self, on: bool) {
        if self.prepared_for == Some(on) {
            return;
        }
        self.progress = match self.write_keys(on) {
            Ok(true) => {
                self.prepared_for = Some(on);
                Progress::Ready
            }
            Ok(false) => Progress::GameRuns,
            Err(_) => Progress::Failed,
        };
    }

    /// Returns false if that has to wait for the game to close.
    fn write_keys(&self, on: bool) -> io::Result<bool> {
        let old = fs::read_to_string(self.ini())?;
        let mut new = with_keys(&old, on).unwrap_or_else(|| old.clone());
        if !on {
            self.take_out_link(&mut new);
        }
        if new == old {
            return Ok(true);
        }
        let used = ["ReShade.log", "dxgi.dll"].map(|file| self.folder.join(file));
        if used.iter().any(|file| self.disk.is_busy(file)) {
            return Ok(false);
        }
        let backup = self.folder.join(OURS).join(BACKUP);
        if !backup.exists() {
            files::write(&backup, old.as_bytes())?;
        }
        files::write(&self.ini(), new.as_bytes())?;
        Ok(true)
    }

    /// Lets ReShade start with the player's own file, so that our folder can be
    /// deleted.
    fn take_out_link(&self, ini: &mut String) {
        let Some(loaded) = self.loaded_preset(ini) else {
            return;
        };
        let mut presets = self.presets.iter();
        if let Some(preset) = presets.find(|preset| is_same(&link_to(preset), &loaded)) {
            let path = preset.replace('/', "\\").replace(',', ",,");
            set(ini, "PresetPath", &format!(".\\{path}"));
        }
    }

    fn change_to(&mut self, preset: &str, now: Instant) -> io::Result<()> {
        let link = link_to(preset);
        let ini = fs::read_to_string(self.ini())?;
        let loaded = self.loaded_preset(&ini).ok_or(io::ErrorKind::InvalidData)?;
        let is_loaded = [preset, &link].iter().any(|file| is_same(file, &loaded));
        if is_loaded && now >= self.unsure_until {
            self.forget_change()?;
            self.waiting = false;
            return Ok(());
        }
        if self.now().exists() {
            return Ok(());
        }
        let link = self.folder.join(link);
        let folder = self.folder.join(OURS).join(folder_of(preset));
        fs::create_dir_all(&folder)?;
        // The player may have replaced the preset since the last time.
        match fs::remove_file(&link) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        fs::hard_link(self.folder.join(preset), link)?;
        self.disk.point(&self.now(), &folder)
    }

    /// The preset that ReShade is using, as it writes it down. Seen from its
    /// folder, if it is in there.
    fn loaded_preset(&self, ini: &str) -> Option<String> {
        let path =
            value(ini, "PresetPath").and_then(|(_, value)| split(value).into_iter().next())?;
        let path = path.replace('\\', "/");
        let folder = self.folder.to_string_lossy().replace('\\', "/") + "/";
        let start = path.get(..folder.len());
        let inside = start.is_some_and(|start| is_same(start, &folder));
        let path = if inside { &path[folder.len()..] } else { &path };
        Some(path.trim_start_matches("./").to_owned())
    }
}

/// Windows doesn't tell large from small letters in names.
fn is_same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// A folder name for this preset. It doesn't end like a preset.
fn folder_of(preset: &str) -> String {
    let (title, _) = preset.rsplit_once('.').unwrap_or((preset, ""));
    title.replace('/', "_") + "_"
}

/// The second name of this preset, in our folder.
fn link_to(preset: &str) -> String {
    let file = preset.rsplit('/').next().unwrap_or(preset);
    format!("{OURS}/{}/{file}", folder_of(preset))
}

/// The presets beside ReShade.ini and one folder deeper, with "/" between a
/// folder and a file.
fn list_presets(folder: &Path) -> Vec<String> {
    let names = |folder: PathBuf| {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
        names.collect::<Vec<_>>()
    };
    let mut presets = vec![];
    for name in names(folder.to_owned()) {
        let path = folder.join(&name);
        if path.is_file() {
            presets.push(name);
        } else if !["reshade-shaders", OURS].contains(&name.as_str()) {
            let inside = names(path).into_iter().map(|file| format!("{name}/{file}"));
            presets.extend(inside);
        }
    }
    // ReShade would replace what stands between two percent signs.
    presets.retain(|name| !name.contains('%') && is_preset(&folder.join(name)));
    presets.sort_by_cached_key(|name| (number_of(name), name.to_lowercase()));
    presets
}

/// Players number their presets, and 10 comes after 9.
fn number_of(name: &str) -> u32 {
    let digits = name.split(|c: char| !c.is_ascii_digit()).next();
    digits.and_then(|d| d.parse().ok()).unwrap_or(u32::MAX)
}

/// Presets have a list of effects before their first section. ReShade checks
/// the same.
fn is_preset(file: &Path) -> bool {
    let ending = file.extension().and_then(|ending| ending.to_str());
    let small = || fs::metadata(file).is_ok_and(|file| file.len() <= LARGEST);
    if !matches!(ending, Some("ini" | "txt")) || !small() {
        return false;
    }
    let content = fs::read(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&content);
    let mut head = text.lines().take_while(|line| !line.starts_with('['));
    head.any(|line| {
        line.trim_start_matches('\u{feff}')
            .starts_with("Techniques=")
    })
}

/// Finds a value in the section [GENERAL], and where it is in the text.
fn value<'a>(ini: &'a str, name: &str) -> Option<(usize, &'a str)> {
    let (_, start) = general(ini)?;
    let mut place = start;
    for line in ini[start..].split_inclusive('\n') {
        if line.starts_with('[') {
            return None;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim() == name {
                let value = value.trim_end_matches(['\r', '\n']);
                return Some((place + key.len() + 1, value));
            }
        }
        place += line.len();
    }
    None
}

/// Where the line [GENERAL] starts and ends.
fn general(ini: &str) -> Option<(usize, usize)> {
    let mut place = 0;
    for line in ini.split_inclusive('\n') {
        if line.trim_start_matches('\u{feff}').trim() == "[GENERAL]" {
            return Some((place, place + line.len()));
        }
        place += line.len();
    }
    None
}

/// ReShade's lists have commas, and two of them stand for one in the text.
fn split(value: &str) -> Vec<String> {
    let parts = value.replace(",,", "\0");
    let parts = parts.split(',').map(|part| part.replace('\0', ","));
    parts.filter(|part| !part.is_empty()).collect()
}

/// ReShade.ini with our keys, or without them. `None` if nothing has to change.
fn with_keys(ini: &str, on: bool) -> Option<String> {
    const NAMES: [&str; 2] = ["PresetShortcutKeys", "PresetShortcutPaths"];
    let [keys, paths] = NAMES.map(|name| value(ini, name).map_or(vec![], |(_, v)| split(v)));
    let old: Vec<_> = keys
        .as_chunks::<4>()
        .0
        .iter()
        .map(|key| key.join(","))
        .collect();
    let old: Vec<_> = old.into_iter().zip(paths).collect();
    let ours = format!(".\\{OURS}\\{NOW}");
    let mut new = old.clone();
    new.retain(|(_, path)| !is_same(path, &ours));
    if on {
        // After the player's own, because ReShade takes the first that fits.
        let keys = HELD
            .iter()
            .flat_map(|held| KEYS.map(|key| format!("{key},{held}")));
        new.extend(keys.map(|key| (key, ours.clone())));
    }
    if new == old {
        return None;
    }
    let (keys, paths): (Vec<_>, Vec<_>) = new.into_iter().unzip();
    let paths: Vec<_> = paths.iter().map(|path| path.replace(',', ",,")).collect();
    let mut ini = ini.to_owned();
    for (name, list) in NAMES.into_iter().zip([keys, paths]) {
        set(&mut ini, name, &list.join(","));
    }
    Some(ini)
}

/// Changes a value in the section [GENERAL].
fn set(ini: &mut String, name: &str, new: &str) {
    if let Some((place, old)) = value(ini, name) {
        ini.replace_range(place..place + old.len(), new);
        return;
    }
    let end = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    if let Some((_, place)) = general(ini) {
        ini.insert_str(place, &format!("{name}={new}{end}"));
    } else {
        *ini += &format!("{end}[GENERAL]{end}{name}={new}{end}");
    }
}

/// The folders with games, from Steam's libraryfolders.vdf.
pub fn steam_games(libraries: &str) -> Vec<PathBuf> {
    let paths = libraries.lines().filter_map(|line| {
        let mut parts = line.split('"');
        (parts.nth(1)? == "path").then(|| parts.nth(1))?
    });
    let paths = paths.map(|path| PathBuf::from(path.replace("\\\\", "\\")));
    paths
        .map(|path| path.join("steamapps/common/Dead by Daylight"))
        .collect()
}

/// The folder of a game, from one of Epic's .item files.
pub fn epic_game(item: &str) -> Option<PathBuf> {
    let item: serde_json::Value = serde_json::from_str(item).ok()?;
    item.get("InstallLocation")?.as_str().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};
    use tempfile::TempDir;

    #[derive(Clone)]
    struct TestDisk {
        game_runs: Rc<Cell<bool>>,
        time: Rc<Cell<Instant>>,
    }

    impl Default for TestDisk {
        fn default() -> Self {
            // ReShade was found a while ago.
            let time = Instant::now() + 2 * WRITTEN_DOWN;
            Self {
                game_runs: Rc::default(),
                time: Rc::new(Cell::new(time)),
            }
        }
    }

    impl ReShade<TestDisk> {
        /// The app does this about once a second.
        fn tick(&mut self, choices: &Presets, map: Option<&str>) {
            let now = self.disk.time.get() + Duration::from_secs(1);
            self.disk.time.set(now);
            self.update(choices, map, now);
        }
    }

    #[cfg(unix)]
    impl Disk for TestDisk {
        fn is_busy(&self, _file: &Path) -> bool {
            self.game_runs.get()
        }

        fn point(&self, folder: &Path, target: &Path) -> io::Result<()> {
            std::os::unix::fs::symlink(target, folder)
        }

        fn unpoint(&self, folder: &Path) -> io::Result<()> {
            fs::remove_file(folder)
        }
    }

    #[cfg(windows)]
    impl Disk for TestDisk {
        fn is_busy(&self, _file: &Path) -> bool {
            self.game_runs.get()
        }

        fn point(&self, folder: &Path, target: &Path) -> io::Result<()> {
            std::os::windows::fs::symlink_dir(target, folder)
        }

        fn unpoint(&self, folder: &Path) -> io::Result<()> {
            fs::remove_dir(folder)
        }
    }

    const INI: &str = "[ADDON]\r\nPresetPath=no\r\n\r\n[GENERAL]\r\nPresetPath=.\\0.Menu.ini\r\n\
        PresetShortcutKeys=\r\nPresetShortcutPaths=\r\nSkip=0\r\n\r\n[INPUT]\r\nKeyEffects=121,0,0,0\r\n";

    /// A game folder with ReShade, and what ReShade itself does.
    struct Game {
        dir: TempDir,
        disk: TestDisk,
    }

    impl Game {
        fn new() -> Self {
            let game = Self {
                dir: tempfile::tempdir().unwrap(),
                disk: TestDisk::default(),
            };
            fs::create_dir_all(game.path("more")).unwrap();
            fs::create_dir_all(game.path("reshade-shaders")).unwrap();
            fs::write(game.path("ReShade.ini"), INI).unwrap();
            fs::write(game.path("ReShadePreset.ini"), "").unwrap();
            for name in [
                "0.Menu.ini",
                "01.Hens Reshade.ini",
                "22.Midwich_S.ini",
                "3.Toba.ini",
                "more/Swamp.ini",
                "reshade-shaders/no.ini",
            ] {
                let preset = format!("Techniques={name}\r\n\r\n[A.fx]\r\nx=1\r\n");
                fs::write(game.path(name), preset).unwrap();
            }
            game
        }

        fn path(&self, file: &str) -> PathBuf {
            let folder = self.dir.path().join("DeadByDaylight/Binaries/Win64");
            folder.join(file)
        }

        fn read(&self, file: &str) -> String {
            fs::read_to_string(self.path(file)).unwrap()
        }

        fn reshade(&self) -> ReShade<TestDisk> {
            let games = [self.dir.path().join("no"), self.dir.path().to_owned()];
            ReShade::find(&games, self.disk.clone()).unwrap()
        }

        fn loaded(&self) -> String {
            let ini = self.read("ReShade.ini");
            value(&ini, "PresetPath").unwrap().1.to_owned()
        }

        /// What ReShade does when the player presses one of our keys.
        fn press(&self) {
            let ours = self.path(OURS);
            let Ok(folder) = fs::canonicalize(ours.join(NOW)) else {
                // It then looks for presets in the folder above.
                let mut files = fs::read_dir(ours).unwrap().flatten();
                assert!(files.all(|file| !is_preset(&file.path())));
                return;
            };
            let files: Vec<_> = fs::read_dir(&folder).unwrap().flatten().collect();
            assert_eq!(files.len(), 1);
            let base = fs::canonicalize(self.path("")).unwrap();
            let file = files[0].path();
            let file = file.strip_prefix(base).unwrap().to_str().unwrap();
            self.load(&format!(".\\{}", file.replace('/', "\\")));
        }

        fn load(&self, preset: &str) {
            let mut ini = self.read("ReShade.ini");
            set(&mut ini, "PresetPath", preset);
            fs::write(self.path("ReShade.ini"), ini).unwrap();
        }
    }

    fn on() -> Presets {
        Presets {
            on: true,
            ..Presets::default()
        }
    }

    const MIDWICH: Option<&str> = Some("midwich-elementary-school");
    const MALL: Option<&str> = Some("hartshorne-mall");
    const SWAMP: Option<&str> = Some("grim-pantry");

    #[test]
    fn finds_the_presets_in_their_order() {
        let known = Game::new().reshade().known();
        let expected = [
            "0.Menu.ini",
            "01.Hens Reshade.ini",
            "3.Toba.ini",
            "22.Midwich_S.ini",
            "more/Swamp.ini",
        ];
        assert_eq!(known.presets, expected);
        assert!(ReShade::find(&[], TestDisk::default()).is_none());
    }

    #[test]
    fn the_preset_follows_the_map() {
        let game = Game::new();
        let mut reshade = game.reshade();
        reshade.tick(&on(), None);
        assert_eq!(game.loaded(), ".\\0.Menu.ini");
        // Nothing to change yet, so the keys do nothing.
        assert!(!game.path("DBD Overlay/now").exists());
        game.press();

        for (map, file) in [
            (MIDWICH, "22.Midwich_S"),
            (None, "0.Menu"),
            (MALL, "01.Hens Reshade"),
            (SWAMP, "Swamp"),
            (MIDWICH, "22.Midwich_S"),
        ] {
            let before = game.loaded();
            reshade.tick(&on(), map);
            reshade.tick(&on(), map);
            assert_eq!(game.loaded(), before);
            game.press();
            let folder = if map == SWAMP { "more_" } else { "" };
            let loaded = format!(".\\DBD Overlay\\{folder}{file}_\\{file}.ini");
            assert_eq!(game.loaded(), loaded);
            reshade.tick(&on(), map);
            assert!(!game.path("DBD Overlay/now").exists());
            game.press();
            assert_eq!(game.loaded(), loaded);
        }
    }

    #[test]
    fn a_change_that_nobody_needs_is_forgotten() {
        let game = Game::new();
        let mut reshade = game.reshade();
        reshade.tick(&on(), MIDWICH);
        reshade.tick(&on(), MALL);
        game.press();
        assert!(game.loaded().contains("Hens"));
        reshade.tick(&on(), MALL);
        // Another match ended before the player pressed anything.
        reshade.tick(&on(), MIDWICH);
        // ReShade may have loaded it after all, without writing that down yet.
        for _ in 0..WRITTEN_DOWN.as_secs() {
            reshade.tick(&on(), MALL);
            assert!(game.path("DBD Overlay/now").exists());
        }
        reshade.tick(&on(), MALL);
        assert!(!game.path("DBD Overlay/now").exists());
        // The overlay closes, or finds what was left of a crash.
        for close in [true, false] {
            let mut reshade = game.reshade();
            reshade.tick(&on(), MIDWICH);
            assert!(game.path("DBD Overlay/now").exists());
            if close {
                reshade.close();
            } else {
                game.reshade();
            }
            assert!(!game.path("DBD Overlay/now").exists());
        }
    }

    #[test]
    fn a_preset_that_was_just_loaded_is_changed_back() {
        let game = Game::new();
        let mut reshade = game.reshade();
        reshade.tick(&on(), MALL);
        game.press();
        reshade.tick(&on(), MALL);
        let hens = game.loaded();
        reshade.tick(&on(), None);
        game.press();
        let menu = game.loaded();
        assert_ne!(menu, hens);
        // That isn't written down yet when the map is found again.
        game.load(&hens);
        reshade.tick(&on(), MALL);
        game.load(&menu);
        reshade.tick(&on(), MALL);
        game.press();
        assert_eq!(game.loaded(), hens);
        for _ in 0..WRITTEN_DOWN.as_secs() {
            reshade.tick(&on(), MALL);
        }
        assert!(!game.path("DBD Overlay/now").exists());
        assert_eq!(game.loaded(), hens);
    }

    #[test]
    fn our_folder_can_be_deleted_once_it_is_switched_off() {
        for (map, file) in [(MIDWICH, "22.Midwich_S.ini"), (SWAMP, "more\\Swamp.ini")] {
            let game = Game::new();
            let mut reshade = game.reshade();
            reshade.tick(&on(), map);
            game.press();
            game.disk.game_runs.set(true);
            reshade.tick(&Presets::default(), map);
            assert!(game.loaded().contains(OURS));
            game.disk.game_runs.set(false);
            reshade.tick(&Presets::default(), None);
            assert_eq!(game.loaded(), format!(".\\{file}"));
            assert!(!game.read("ReShade.ini").contains(OURS));
        }
    }

    #[test]
    fn the_player_can_load_another_preset() {
        let game = Game::new();
        let mut reshade = game.reshade();
        reshade.tick(&on(), None);
        game.load(".\\3.Toba.ini");
        for _ in 0..3 {
            reshade.tick(&on(), None);
            game.press();
        }
        assert_eq!(game.loaded(), ".\\3.Toba.ini");
    }

    #[test]
    fn changes_in_reshade_end_up_in_the_players_preset() {
        let game = Game::new();
        let mut reshade = game.reshade();
        reshade.tick(&on(), MIDWICH);
        game.press();
        let link = "DBD Overlay/22.Midwich_S_/22.Midwich_S.ini";
        fs::write(game.path(link), "Techniques=new").unwrap();
        assert_eq!(game.read("22.Midwich_S.ini"), "Techniques=new");
        reshade.tick(&on(), MIDWICH);
        reshade.tick(&on(), None);
        game.press();
        // The player replaces the file.
        fs::remove_file(game.path("22.Midwich_S.ini")).unwrap();
        fs::write(game.path("22.Midwich_S.ini"), "Techniques=newer").unwrap();
        reshade.tick(&on(), None);
        reshade.tick(&on(), MIDWICH);
        assert_eq!(game.read(link), "Techniques=newer");
    }

    #[test]
    fn the_keys_wait_until_the_game_is_closed() {
        let game = Game::new();
        let mut reshade = game.reshade();
        game.disk.game_runs.set(true);
        reshade.tick(&Presets::default(), None);
        assert_eq!(reshade.known().progress, Progress::Ready);
        reshade.tick(&on(), None);
        assert_eq!(reshade.known().progress, Progress::GameRuns);
        assert_eq!(game.read("ReShade.ini"), INI);
        game.disk.game_runs.set(false);
        reshade.tick(&on(), None);
        assert_eq!(reshade.known().progress, Progress::Ready);
        let ini = game.read("ReShade.ini");
        let keys =
            "PresetShortcutKeys=1,0,0,0,9,0,0,0,32,0,0,0,87,0,0,0,65,0,0,0,83,0,0,0,68,0,0,0,";
        assert!(ini.contains(keys));
        // W while the player runs or crouches.
        assert!(ini.contains(",87,0,1,0,") && ini.contains(",87,1,0,0,"));
        assert_eq!(game.read("DBD Overlay/ReShade.ini.backup"), INI);

        // Switched off, everything is as before.
        reshade.tick(&Presets::default(), None);
        assert_eq!(game.read("ReShade.ini"), INI);
        // The overlay can't write there.
        fs::remove_file(game.path("ReShade.ini")).unwrap();
        reshade.tick(&on(), None);
        assert_eq!(reshade.known().progress, Progress::Failed);
    }

    #[test]
    fn the_players_own_keys_stay() {
        let ini = "[GENERAL]\nPresetShortcutPaths=.\\a,,b.ini\nPresetShortcutKeys=116,0,1,0\n";
        let with = with_keys(ini, true).unwrap();
        assert!(with.contains("Paths=.\\a,,b.ini,.\\DBD Overlay\\now,."));
        assert!(with.contains("Keys=116,0,1,0,1,0,0,0,9"));
        assert_eq!(with_keys(&with, true), None);
        assert_eq!(with_keys(&with, false).as_deref(), Some(ini));
        assert_eq!(with_keys(ini, false), None);
        for short in ["", "[GENERAL]\nA=1\n", "[OTHER]\nPresetShortcutKeys=1\n"] {
            let with = with_keys(short, true).unwrap();
            let (_, keys) = value(&with, "PresetShortcutKeys").unwrap();
            assert_eq!(split(keys).len(), 4 * 4 * KEYS.len());
            assert_eq!(with_keys(&with, true), None);
        }
    }

    #[test]
    fn knows_where_reshade_wrote_its_preset_down() {
        let game = Game::new();
        let reshade = game.reshade();
        let full = game.path("22.MIDWICH_s.ini").display().to_string();
        for path in [full.as_str(), ".\\22.Midwich_S.ini", "22.Midwich_S.ini"] {
            game.load(path);
            let loaded = reshade.loaded_preset(&game.read("ReShade.ini")).unwrap();
            assert!(is_same(&loaded, "22.Midwich_S.ini"), "{loaded}");
        }
    }

    #[test]
    fn finds_the_folders_of_steam_and_epic() {
        let libraries = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Steam\"\n\
            \t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\"\n";
        let games = steam_games(libraries);
        assert_eq!(games.len(), 2);
        assert!(games[1].starts_with("D:\\Games"));
        let item = r#"{"DisplayName": "x", "InstallLocation": "C:\\Epic\\DBD"}"#;
        assert_eq!(epic_game(item), Some("C:\\Epic\\DBD".into()));
        assert_eq!(epic_game("{}"), None);
    }
}
