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
- `src-tauri/src/app`: connects the parts. `mod.rs` tells `overlay.rs` what happened and carries out the actions that it returns, `commands.rs` is what the screens can ask for, `panes.rs` moves the map, the timers, the crosshair and the streaks, and `tray.rs` is the menu beside the clock.
- `src-tauri/src/platform`: everything specific to Windows, with stand-ins for other systems in `other.rs`.
- `ui`: the screens with the map, the timers, the crosshair, the streaks and the settings.
- `ui/maps.json`: the realms and maps in the order shown, with their names in each language. The names have to match the game, because the overlay looks for them on the screen. `es-419` is the Spanish of Latin America, only where it differs, and is never shown. They come from community sites and haven't all been compared with the game yet.
- `ui/maps`: the drawings of the maps. `maps.js` puts them on the screens and `maps.css` colors them.
- `ui/effects`: icons of timers, drawn for this project in one color.
- `ui/crosshair-shape.js`: draws the crosshairs. `crates/core/src/crosshair.rs` has the killers and the shape that each one starts with.
- `ui/game-icons`: pictures from the game: perks and killers for the timers, killers for the crosshairs. They are only in this folder, so they can be taken out at any time. Without them, the settings and the timers show short names such as DS from `ui/effects.js`.
- `crates/core/src/streaks.rs`: counts matches that were won and lost. `widgets.rs` decides where the panels that show them go, and `ui/widget.js` draws them, also in the settings.
- `ui/killers.json`: all killers with their names in the game, in each language. A new killer needs an entry here and a picture in `ui/game-icons/killers`.
- `tools`: prepares the fonts that titles and buttons are compared with, makes the pictures in the README and draws the icon.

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

Players can replace a map with a picture of their own. `ui/own-picture.js` draws the file again as a PNG, and `crates/core/src/pictures.rs` checks the result and keeps it beside the settings. Nothing else from the file gets into the app. SVG files are refused, because they can hold more than a picture.

To add a map, enter it in `ui/maps.json` and copy an existing drawing. Most numbers have the size 200, so keep to that scale.

Titles and the button after a match are found by their shape, so the overlay needs every letter of them. If a test says that one is missing, make the fonts again from Roboto Light and Bold:

```sh
pip install fonttools uharfbuzz
python tools/game_fonts.py <Roboto-Light.ttf> <Roboto-Bold.ttf>
```

## Languages

To add a language that the game has:

1. Enter the names of all realms and maps in `ui/maps.json` and add the language to `Names` in `crates/core/src/maps.rs`.
2. Add the word on the button that follows a match to `crates/core/fonts/continue.txt`.
3. Make the fonts again, as described above.
4. Add the language to `Language` in `crates/core/src/settings.rs`. The compiler and the tests then show what else needs a translation, such as the texts in `ui/i18n.js`.

Take the names of perks and maps from the game, not from a dictionary.

## README pictures

The pictures in `docs` show the app's own screens over a drawn scene, not the game. After a change to `ui`, make them again:

```sh
pip install playwright pillow
playwright install chromium
python tools/readme_pictures.py
```

## Icon

`tools/icon.py` draws the icon at every size that Windows uses. Change it there and run `python tools/icon.py`, which needs the same `playwright` as above.
