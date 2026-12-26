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
- `ui/maps`: the drawings of the maps. `maps.js` puts them on the screens and `maps.css` colors them.
- `tools`: prepares the fonts that titles and buttons are compared with, and the pictures in the README.

The app may use the core and the platform, and the platform may use the core. The core uses neither. Some values are needed on both sides, such as slider limits and the names of errors. `crates/core/tests/ui.rs` checks that they agree.

## One rule

**Stay out of the game.** The overlay never reads the game's memory or files, hooks into it, or sends input to it.

## Map pictures

Each map is one drawing, `ui/maps/<map id>.svg`, with the id from `ui/maps.json`. The build stops if one is missing.

You can edit the drawings in a text editor, or in Inkscape or Figma. Install the font [Onest](https://fonts.google.com/specimen/Onest) first, so that the text looks as it does in the app. Keep the groups and their classes, because the app finds the parts of a map by them:

| Class | What it holds |
| --- | --- |
| `ground` | the ground and its outline |
| `light`, `dim` | lighter and darker parts of the ground |
| `buildings`, `walls`, `stairs`, `steps` | what stands on the ground |
| `labels` | all text: `landmarks` (such as M), `areas` (such as MID), `small` and `numbers` |

Drawing programs can rename or drop classes when they save, so look at the file afterwards. Leave out `style` attributes and ids: the app doesn't allow the first, and one map can be on the screen more than once.

The colors in the files are only for drawing programs. The app takes them from `ui/maps.css`, where a realm can also get its own.

To add a map, enter it in `ui/maps.json` and copy an existing drawing. Most numbers have the size 200, so keep to that scale.

Titles and the button after a match are found by their shape, so the overlay needs every letter of them. If a test says that one is missing, make the fonts again from Roboto Light and Bold:

```sh
pip install fonttools uharfbuzz
python tools/game_fonts.py <Roboto-Light.ttf> <Roboto-Bold.ttf>
```

## README pictures

The pictures in `docs` show the app's own screens over a drawn scene, not the game. After a change to `ui`, make them again:

```sh
pip install playwright pillow
playwright install chromium
python tools/readme_pictures.py
```
