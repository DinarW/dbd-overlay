# Contributing

## Build it

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm ci
npm run dev     # start the app
npm test        # run the tests
npm run build   # make the installer (on Windows)
```

The installer ends up in `target/release/bundle/nsis`.

The screens also open on macOS and Linux, but the keys and the map recognition only work on Windows. `npm run build:cross` makes the Windows installer on Linux or macOS with [cargo-xwin](https://github.com/rust-cross/cargo-xwin), NSIS and LLVM.

GitHub checks every pull request with the commands below, so run them first:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
npm test
npm run check:ui        # formatting and common mistakes in ui (npm run fix:ui repairs most)
bash tools/check_layers.sh
```

## Where things are

- `crates/core`: settings, key rules, layout, the map list and finding a map name in text. `overlay.rs` holds the state and decides what a key press, a map that was read or a click in the settings leads to. None of this depends on Windows, so its tests run anywhere.
- `src-tauri/src/app`: connects the parts. `mod.rs` tells `overlay.rs` what happened and carries out the actions that it returns, `commands.rs` is what the screens can ask for, `map_window.rs` moves the map, and `tray.rs` is the menu beside the clock.
- `src-tauri/src/platform`: everything specific to Windows, with stand-ins for other systems in `other.rs`.
- `ui`: the map and settings screens.
- `ui/maps.json`: the realms and maps in the order shown, with their names in each language. The names have to match the game, because the overlay looks for them on the screen. They come from community sites and haven't all been compared with the game yet.
- `tools`: prepares the map pictures and the font that titles are compared with.

The app may use the core and the platform, and the platform may use the core. The core uses neither. Some values are needed on both sides, such as slider limits and the names of errors. `crates/core/tests/ui.rs` checks that they agree.

## One rule

**Stay out of the game.** The overlay never reads the game's memory or files, hooks into it, or sends input to it.

## Map pictures

The map pictures are in `ui/maps`. The build stops if one is missing.

To add a map, enter it in `ui/maps.json` first. To make or replace its pictures, put the original in a folder as `<map id>.webp`, with the id from `ui/maps.json`, and run:

```sh
pip install pillow numpy opencv-python-headless
python tools/cut_maps.py <folder> ui/maps
```

This makes a ground layer, a layer with walls and numbers, and a small picture for the settings.

Titles and the button after a match are found by their shape, so the overlay needs every letter of them. If a test says that one is missing, make the fonts again from Roboto Light and Bold:

```sh
pip install fonttools uharfbuzz
python tools/game_fonts.py <Roboto-Light.ttf> <Roboto-Bold.ttf>
```
