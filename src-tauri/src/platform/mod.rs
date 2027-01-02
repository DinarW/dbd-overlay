//! Everything that talks to the operating system directly: global keys, the
//! active window, the folders of games, and showing windows without disturbing the game.

#[cfg(windows)]
mod disk;
#[cfg(windows)]
mod reader;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::{disk::*, reader::start_reader, sound::listen_to_pages, windows::*};

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use self::other::*;
