//! Everything that talks to the operating system directly: global keys, the
//! active window, and showing windows without disturbing the game.

#[cfg(windows)]
mod reader;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::{reader::start_reader, windows::*};

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use self::other::*;

/// The alphabets Windows can recognise on this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Readable {
    pub latin: bool,
    pub cyrillic: bool,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum KeyPress {
    Map,
    Settings,
}
