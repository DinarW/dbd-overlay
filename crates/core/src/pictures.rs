//! The player's own pictures of maps, which replace the drawings of the app.
//! The settings screen draws every picture again before it comes here
//! (ui/own-picture.js), so the folder only holds PNG files of a limited size.
//! Files that someone put there by hand are checked for the same.

use crate::{files, maps};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{self, Read},
    path::PathBuf,
};

/// The longest side in pixels. The number is also in ui/own-picture.js.
pub const LONGEST_SIDE: u32 = 2048;
/// More than a PNG of that size can need.
const MOST_BYTES: u64 = 20 << 20;
/// The signature of a PNG file, and the start of its first part.
const START: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
/// The start, the width and the height.
const HEAD: usize = START.len() + 8;

/// The names are translated in ui/i18n.js.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureError {
    PictureUnusable,
    PictureNotChanged,
}

/// The folder with one `<map id>.png` for each map that has an own picture.
pub struct Pictures {
    folder: PathBuf,
}

impl Pictures {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Only ids from the map list are ever part of a path.
    fn file(&self, map: &str) -> Option<PathBuf> {
        maps::exists(map).then(|| self.folder.join(format!("{map}.png")))
    }

    /// The maps that have an own picture.
    pub fn maps(&self) -> Vec<String> {
        let maps = maps::realms().iter().flat_map(|realm| &realm.maps);
        let ids = maps.map(|map| map.id.clone());
        ids.filter(|id| self.open(id).is_some()).collect()
    }

    /// Opens a picture and reads its head, if it may be used.
    fn open(&self, map: &str) -> Option<(File, Vec<u8>)> {
        let mut file = File::open(self.file(map)?).ok()?;
        let mut head = vec![0; HEAD];
        file.read_exact(&mut head).ok()?;
        is_usable(&head, file.metadata().ok()?.len()).then_some((file, head))
    }

    pub fn read(&self, map: &str) -> Option<Vec<u8>> {
        let (file, mut picture) = self.open(map)?;
        file.take(MOST_BYTES).read_to_end(&mut picture).ok()?;
        Some(picture)
    }

    pub fn save(&self, map: &str, picture: &[u8]) -> Result<(), PictureError> {
        let file = self.file(map).ok_or(PictureError::PictureNotChanged)?;
        if !is_usable(picture, picture.len() as u64) {
            return Err(PictureError::PictureUnusable);
        }
        files::write(&file, picture).map_err(|_| PictureError::PictureNotChanged)
    }

    pub fn remove(&self, map: &str) -> Result<(), PictureError> {
        let file = self.file(map).ok_or(PictureError::PictureNotChanged)?;
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(PictureError::PictureNotChanged)
            }
            _ => Ok(()),
        }
    }
}

/// Whether this starts as a PNG file that isn't too large. A small file can
/// claim a size that would fill the memory once it is drawn.
fn is_usable(picture: &[u8], bytes: u64) -> bool {
    let side = |place: usize| {
        let number = picture.get(place..place + 4)?;
        Some(u32::from_be_bytes(number.try_into().ok()?))
    };
    let fits = |place| side(place).is_some_and(|side| (1..=LONGEST_SIDE).contains(&side));
    bytes <= MOST_BYTES && picture.starts_with(START) && fits(START.len()) && fits(START.len() + 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let sides = [width.to_be_bytes(), height.to_be_bytes()].concat();
        [START, &sides, b"the rest"].concat()
    }

    fn pictures() -> (TempDir, Pictures) {
        let dir = tempfile::tempdir().unwrap();
        let pictures = Pictures::new(dir.path().join("pictures"));
        (dir, pictures)
    }

    #[test]
    fn keeps_a_picture_until_it_is_removed() {
        let (_dir, pictures) = pictures();
        assert!(pictures.maps().is_empty());
        assert_eq!(pictures.read("coal-tower"), None);
        for picture in [png(10, 20), png(LONGEST_SIDE, 1)] {
            assert_eq!(pictures.save("coal-tower", &picture), Ok(()));
            assert_eq!(pictures.maps(), ["coal-tower"]);
            assert_eq!(pictures.read("coal-tower"), Some(picture));
        }
        for _ in 0..2 {
            assert_eq!(pictures.remove("coal-tower"), Ok(()));
            assert!(pictures.maps().is_empty());
        }
    }

    #[test]
    fn refuses_what_is_no_picture_or_too_large() {
        let (_dir, pictures) = pictures();
        let mut heavy = png(10, 10);
        heavy.resize(MOST_BYTES as usize + 1, 0);
        for bad in [
            vec![],
            START.to_vec(),
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
            png(0, 10),
            png(10, LONGEST_SIDE + 1),
            heavy,
        ] {
            let saved = pictures.save("coal-tower", &bad);
            assert_eq!(saved, Err(PictureError::PictureUnusable));
            // The same when someone put the file there by hand.
            fs::create_dir_all(&pictures.folder).unwrap();
            fs::write(pictures.folder.join("coal-tower.png"), &bad).unwrap();
            assert!(pictures.maps().is_empty());
            assert_eq!(pictures.read("coal-tower"), None);
        }
    }

    #[test]
    fn never_leaves_its_folder() {
        let (dir, pictures) = pictures();
        let secret = dir.path().join("secret.png");
        fs::write(&secret, png(10, 10)).unwrap();
        for map in [
            "../secret",
            "..\\secret",
            "secret",
            "",
            "coal-tower/../../secret",
        ] {
            assert_eq!(pictures.read(map), None);
            assert!(pictures.save(map, &png(10, 10)).is_err());
            assert!(pictures.remove(map).is_err());
        }
        assert!(secret.exists());
    }
}
