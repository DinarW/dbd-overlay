//! Which ReShade preset belongs to which map. The player can choose one for
//! every map. Without a choice, the names of the preset files tell.

use crate::maps::{self, Map, Realm};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The player's choices. Names of files from `ReShade::presets`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Presets {
    pub on: bool,
    /// For everything outside a match. Empty leaves the preset as it is.
    pub menu: Option<String>,
    /// For maps without a preset. Empty leaves the preset as it is.
    pub other: Option<String>,
    /// By the id of the map. Empty means the one for other maps.
    pub maps: BTreeMap<String, String>,
}

/// What fits the names of the files.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Guesses {
    pub menu: Option<String>,
    pub other: Option<String>,
    pub maps: BTreeMap<String, String>,
}

/// Short names that players give their presets, besides the names of the maps
/// and realms themselves.
const SHORT_NAMES: [(&str, &[&str]); 34] = [
    // Realms.
    ("autohaven-wreckers", &["autohaven"]),
    ("backwater-swamp", &["swamp", "backwater"]),
    ("coldwind-farm", &["coldwind"]),
    ("crotus-prenn-asylum", &["asylum", "crotus"]),
    ("decimated-borgo", &["borgo"]),
    ("dvarka-deepwood", &["dvarka"]),
    ("forsaken-boneyard", &["boneyard"]),
    ("gideon-meat-plant", &["gideon", "meatplant"]),
    ("grave-of-glenvale", &["glenvale"]),
    ("hawkins-national-laboratory", &["hawkins"]),
    ("lerys-memorial-institute", &["lerys"]),
    ("macmillan-estate", &["macmillan"]),
    ("raccoon-city", &["rpd", "raccoon"]),
    ("silent-hill", &["silenthill"]),
    ("the-subdivisions", &["subdivisions"]),
    ("yamaoka-estate", &["yamaoka"]),
    ("withered-isle", &["withered"]),
    // Maps.
    ("the-pale-rose", &["palerose"]),
    ("the-thompson-house", &["thompson"]),
    ("the-shattered-square", &["shattered"]),
    ("forgotten-ruins", &["forgotten"]),
    ("toba-landing", &["toba"]),
    ("nostromo-wreckage", &["nostromo"]),
    ("eyrie-of-crows", &["eyrie"]),
    ("dead-dawg-saloon", &["saloon", "deaddawg"]),
    ("mount-ormond-resort", &["mountormond", "ormondresort"]),
    (
        "ormond-lake-mine",
        &["ormondmine", "ormondlake", "lakemine"],
    ),
    ("midwich-elementary-school", &["midwich"]),
    ("tricksters-delusion", &["trickster"]),
    ("badham-preschool", &["badham"]),
    ("hartshorne-mall", &["hartshorne"]),
    ("garden-of-joy", &["garden"]),
    ("greenville-square", &["greenville"]),
    ("freddy-fazbears-pizza", &["freddy", "fazbear", "pizz"]),
];

/// Only letters and digits, so "22.Midwich_S.ini" and "Léry's" can be compared.
fn plain(text: &str) -> String {
    let letters = text.chars().filter(|letter| letter.is_alphanumeric());
    let lower = letters.flat_map(char::to_lowercase);
    lower.map(|c| if c == 'é' { 'e' } else { c }).collect()
}

/// The file name without its folder and its ending.
fn title(file: &str) -> &str {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(title, _)| title)
}

/// The last file that has one of these words in its name. Players number their
/// presets, and the newest ones come last.
fn last_with(files: &[String], words: &[String]) -> Option<String> {
    let fits = |file: &&String| {
        let title = plain(title(file));
        words.iter().any(|word| title.contains(word.as_str()))
    };
    files.iter().rev().find(fits).cloned()
}

/// The words that stand for a map or a realm.
fn words(id: &str, name: &str) -> Vec<String> {
    let short = SHORT_NAMES.iter().find(|(known, _)| *known == id);
    let short = short.into_iter().flat_map(|(_, names)| names.iter());
    let short = short.map(|name| (*name).to_owned());
    short.chain([plain(name), plain(id)]).collect()
}

fn guess_map(files: &[String], realm: &Realm, map: &Map) -> Option<String> {
    last_with(files, &words(&map.id, &map.name.en))
        .or_else(|| last_with(files, &words(&realm.id, &realm.name.en)))
}

impl Guesses {
    /// `files` are in the order in which the player sees them.
    pub fn new(files: &[String]) -> Self {
        let word = |word: &str| last_with(files, &[word.to_owned()]);
        let maps = maps::realms().iter().flat_map(|realm| {
            let guess = |map: &Map| Some((map.id.clone(), guess_map(files, realm, map)?));
            realm.maps.iter().filter_map(guess)
        });
        Self {
            menu: word("menu"),
            other: word("hens").or_else(|| word("default")),
            maps: maps.collect(),
        }
    }
}

impl Presets {
    /// The file for this map, or for the time outside a match. `None` leaves
    /// the preset as it is.
    pub fn file(&self, map: Option<&str>, files: &[String], guesses: &Guesses) -> Option<String> {
        // A file that the player has deleted is no choice any more.
        let choose = |chosen: Option<&String>, guess: Option<&String>| {
            let chosen = chosen.filter(|file| file.is_empty() || files.contains(file));
            let file = chosen.or(guess).filter(|file| !file.is_empty());
            file.cloned()
        };
        let Some(map) = map else {
            return choose(self.menu.as_ref(), guesses.menu.as_ref());
        };
        choose(self.maps.get(map), guesses.maps.get(map))
            .or_else(|| choose(self.other.as_ref(), guesses.other.as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As one player has them.
    const FILES: [&str; 36] = [
        "0.Menu.ini",
        "01.Hens Reshade.ini",
        "02.lexzzy mac.ini",
        "03.G 17 Lerys.ini",
        "04.WispyDeadDawg.ini",
        "05.Eyrie of Crows_S.ini",
        "06.lexzzy dds.ini",
        "07.Autohaven.ini",
        "08.Autohaven_S.ini",
        "09.Asylum_S.ini",
        "10.Badham_S.ini",
        "11.Borgo_S.ini",
        "12.Coldwind_S.ini",
        "13.Dead Sands_S.ini",
        "14.Fallen Refuge_S.ini",
        "15.Forgotten Ruins_S.ini",
        "16.Freddys Pizzaria_S.ini",
        "17.Garden_S.ini",
        "18.Greenville_S.ini",
        "19.Hawkins_S.ini",
        "20.Lerys_S.ini",
        "21.Macmillan Estate_S.ini",
        "22.Midwich_S.ini",
        "23.Mount Ormond_S.ini",
        "24.Nostromo_S.ini",
        "25.Ormond Mine_S.ini",
        "26.Redforest_S.ini",
        "27.RPD_S.ini",
        "28.Saloon_S.ini",
        "29.Shattered Square_S.ini",
        "30.Swamp_S.ini",
        "31.The Game_S.ini",
        "32.Toba_S.ini",
        "33.Tricksters Delusion.ini",
        "34.Yamaoka_S.ini",
        "35.yumiko).ini",
    ];

    fn files() -> Vec<String> {
        FILES.map(str::to_owned).into()
    }

    #[test]
    fn finds_the_presets_by_their_names() {
        let guesses = Guesses::new(&files());
        assert_eq!(guesses.menu.as_deref(), Some("0.Menu.ini"));
        assert_eq!(guesses.other.as_deref(), Some("01.Hens Reshade.ini"));
        let realms = maps::realms().iter();
        let found = realms.flat_map(|realm| &realm.maps).map(|map| {
            let file = guesses.maps.get(&map.id)?;
            file.split('.').next()?.parse::<u8>().ok()
        });
        #[rustfmt::skip]
        let expected = [
            8, 8, 8, 8, 8, // Autohaven
            30, 30, // Swamp
            12, 12, 12, 12, 12, // Coldwind
            9, 9, // Asylum
            29, 15, // Borgo
            32, 24, // Dvarka
            5, 13, // Boneyard
            31, 28, 19, 20,
            21, 21, 21, 21, 21, // MacMillan
            23, 25, // Ormond
            27, 27, // Raccoon City
            26, 26, // Red Forest
            22, 33, 10,
            0, // Hartshorne Mall has none.
            34, 34, // Yamaoka
            17, 18, 14, 16, // Withered Isle
        ];
        let found: Vec<_> = found.map(Option::unwrap_or_default).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn short_names_belong_to_maps_and_realms() {
        for (id, _) in SHORT_NAMES {
            assert!(
                maps::exists(id) || maps::realms().iter().any(|realm| realm.id == id),
                "{id}"
            );
        }
    }

    #[test]
    fn the_player_decides() {
        let (files, guesses) = (files(), Guesses::new(&files()));
        let mut presets = Presets::default();
        let file = |presets: &Presets, map| presets.file(map, &files, &guesses);
        let some = |file: &str| Some(file.to_owned());

        assert_eq!(file(&presets, None), some("0.Menu.ini"));
        let midwich = Some("midwich-elementary-school");
        assert_eq!(file(&presets, midwich), some("22.Midwich_S.ini"));
        let mall = Some("hartshorne-mall");
        assert_eq!(file(&presets, mall), some("01.Hens Reshade.ini"));

        let choose = |presets: &mut Presets, file: &str| {
            let map = "midwich-elementary-school".to_owned();
            presets.maps.insert(map, file.to_owned());
        };
        choose(&mut presets, "35.yumiko).ini");
        assert_eq!(file(&presets, midwich), some("35.yumiko).ini"));
        choose(&mut presets, "");
        assert_eq!(file(&presets, midwich), some("01.Hens Reshade.ini"));
        choose(&mut presets, "deleted.ini");
        assert_eq!(file(&presets, midwich), some("22.Midwich_S.ini"));

        presets.menu = some("");
        presets.other = some("");
        assert_eq!(file(&presets, None), None);
        assert_eq!(file(&presets, mall), None);
    }
}
