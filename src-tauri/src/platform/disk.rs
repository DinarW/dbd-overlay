//! Finds the folder of the game, and does what ordinary file functions can't.

use overlay_core::reshade::{epic_game, steam_games, Disk};
use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{ERROR_SHARING_VIOLATION, ERROR_SUCCESS},
        System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ},
    },
};

/// Where Steam and Epic may have installed the game. They write that down in
/// files of their own, so nobody has to ask the running game.
pub fn game_folders() -> Vec<PathBuf> {
    let libraries = steam().join("steamapps").join("libraryfolders.vdf");
    let libraries = fs::read_to_string(libraries).unwrap_or_default();
    let mut games = steam_games(&libraries);
    let program_data = std::env::var_os("ProgramData").unwrap_or_default();
    let manifests = Path::new(&program_data).join("Epic/EpicGamesLauncher/Data/Manifests");
    let manifests = fs::read_dir(manifests).into_iter().flatten().flatten();
    let items = manifests.filter_map(|file| fs::read_to_string(file.path()).ok());
    games.extend(items.filter_map(|item| epic_game(&item)));
    games
}

fn steam() -> PathBuf {
    let mut path = [0u16; 512];
    let mut bytes = size_of_val(&path) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Valve\\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            null_mut(),
            path.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if result != ERROR_SUCCESS {
        return "C:\\Program Files (x86)\\Steam".into();
    }
    let path = path.split(|unit| *unit == 0).next().unwrap_or_default();
    String::from_utf16_lossy(path).into()
}

pub struct WindowsDisk;

impl Disk for WindowsDisk {
    fn is_busy(&self, file: &Path) -> bool {
        // Nothing is written. Windows only says whether that would be possible.
        let opened = OpenOptions::new().write(true).open(file);
        opened.is_err_and(|error| error.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32))
    }

    /// A junction. Unlike a symbolic link, everyone may make one.
    fn point(&self, folder: &Path, target: &Path) -> io::Result<()> {
        junction::create(target, folder)
    }

    fn unpoint(&self, folder: &Path) -> io::Result<()> {
        // Removes an empty folder or a junction, never what it leads to.
        fs::remove_dir(folder)
    }
}
