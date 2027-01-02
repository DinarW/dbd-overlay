use crate::maps::Names;
use serde::Deserialize;
use std::sync::LazyLock;

/// The settings read the same file. The names are those of the game.
static KILLERS: LazyLock<Vec<Killer>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../ui/killers.json"))
        .expect("ui/killers.json is valid")
});

#[derive(Deserialize)]
pub struct Killer {
    pub id: String,
    pub name: Names,
}

/// All of them, in the order in which they came to the game.
pub fn killers() -> &'static [Killer] {
    &KILLERS
}

pub fn exists(id: &str) -> bool {
    KILLERS.iter().any(|killer| killer.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_and_names_are_unique_and_filled_in() {
        let pick: [fn(&Killer) -> &str; 8] = [
            |k| &k.id,
            |k| &k.name.en,
            |k| &k.name.de,
            |k| &k.name.ru,
            |k| &k.name.pt,
            |k| &k.name.es,
            |k| k.name.latin_american.as_ref().unwrap_or(&k.name.es),
            |k| &k.name.pl,
        ];
        for field in pick {
            let values: HashSet<_> = killers().iter().map(field).collect();
            assert_eq!(values.len(), killers().len());
            assert!(!values.contains(""));
        }
        assert!(exists("huntress") && !exists("nope"));
    }
}
