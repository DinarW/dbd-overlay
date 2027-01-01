use serde::Deserialize;
use std::sync::LazyLock;

/// The map list is shared with the settings screen, which reads the same file.
static REALMS: LazyLock<Vec<Realm>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../ui/maps.json")).expect("ui/maps.json is valid")
});

#[derive(Deserialize)]
pub struct Realm {
    pub id: String,
    pub name: Names,
    pub maps: Vec<Map>,
}

#[derive(Deserialize)]
pub struct Map {
    pub id: String,
    pub name: Names,
}

/// What the game calls a map or a realm.
#[derive(Deserialize)]
pub struct Names {
    pub en: String,
    pub de: String,
    pub ru: String,
    pub pt: String,
    pub es: String,
    /// Only where it differs from the Spanish of Spain. The screens don't show it.
    #[serde(rename = "es-419")]
    pub latin_american: Option<String>,
    pub pl: String,
}

impl Names {
    /// In how many languages the overlay finds a name in the game.
    pub const LANGUAGES: usize = 7;

    pub fn all(&self) -> [&str; Self::LANGUAGES] {
        [
            &self.en,
            &self.de,
            &self.ru,
            &self.pt,
            &self.es,
            self.latin_american.as_ref().unwrap_or(&self.es),
            &self.pl,
        ]
    }
}

pub fn realms() -> &'static [Realm] {
    &REALMS
}

pub fn exists(id: &str) -> bool {
    REALMS.iter().flat_map(|r| &r.maps).any(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_and_names_are_unique_and_filled_in() {
        let maps: Vec<_> = realms().iter().flat_map(|r| &r.maps).collect();
        assert_eq!(maps.len(), 45);
        let ids: HashSet<_> = maps.iter().map(|map| &map.id).collect();
        assert_eq!(ids.len(), maps.len());
        for language in 0..Names::LANGUAGES {
            let names: HashSet<_> = maps.iter().map(|map| map.name.all()[language]).collect();
            assert_eq!(names.len(), maps.len());
            assert!(!names.contains(""));
        }
    }

    #[test]
    fn looks_up_ids() {
        assert!(exists("coal-tower"));
        assert!(!exists("nope"));
    }
}
