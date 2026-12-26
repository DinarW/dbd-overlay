# DBD Overlay

A free Windows overlay that shows a callout map of your current Dead by Daylight match over the game. It recognises the map when the match starts and shows it for a moment. M shows or hides it at any time.

![The settings: a list of realms and maps, keys, opacity, size and position](docs/settings.png)

## Install

You need Windows 10 or 11 (64-bit).

1. Download `dbd-overlay-<version>-setup.exe` from the [releases page](https://github.com/DinarW/dbd-overlay/releases) and run it. It installs for your user only and needs no administrator rights.
2. The installer isn't signed, so Windows may warn about an unknown publisher. Only continue if you downloaded it from this page. **More info** shows the button to run it.
3. In the game's graphics options, choose **Windowed Fullscreen**. Overlays can't appear over exclusive fullscreen.

### Update

The overlay doesn't look for updates itself.

1. Download the newer installer from the releases page and run it.
2. When it says that the overlay is already installed, choose **Do not uninstall**. The other choice is selected at first. Your settings stay.
3. If the overlay is still running, the installer offers to close it. Choose **OK**.

To remove the overlay, uninstall "DBD Overlay" in the Windows settings.

## Use

Start the overlay. The settings open, and the app stays next to the clock in the taskbar. When a match starts, the overlay reads the map's name at the bottom left of the screen and opens the map for 10 seconds. In the settings, you can keep it open until you press M, or see only its name. You can also choose the map there. The map goes away when the match is over.

| Default key | Action |
| --- | --- |
| M | Show or hide the map |
| Shift + F1 | Open or close the settings |

In the settings you can change both keys, the map's opacity, size and position, whether its name is shown, and the language. Choose the language your game uses: English, German or Russian.

### If something doesn't work

- **The map isn't recognised.** Open the match details with Tab for a moment. The overlay reads the name there too, if Windows can read text in your language. The settings tell you if it can't. Add the language in the Windows settings under Time & language then.
- **The map says "Last match?".** A new match may have started, but its map wasn't recognised, so this is still the one from before. Open the match details with Tab, or choose the map in the settings.
- **The map is at the bottom left of the screen.** Names appear there too, so a map you opened there has to be closed before the next match. One that opened by itself there closes after 10 seconds.
- **The map is at the bottom right of the screen.** The overlay looks for a button there to know that a match is over. It can't see the button under an open map, so close the map yourself.
- **The keys do nothing in the game.** Check whether the game runs as administrator. If it does, the overlay has to as well.
- **The map doesn't appear over the game.** Choose Windowed Fullscreen in the game's graphics options.

If that doesn't help, [report the problem](https://github.com/DinarW/dbd-overlay/issues).

## Is it safe?

**The game.** The overlay doesn't read the game's memory or files, inject code or send key presses. It draws its own window on top, and it watches the keyboard without holding keys back. The one exception is the settings key, which Windows reserves for the overlay while it runs. Still, no overlay can promise that you won't be banned, so use it at your own risk.

**Your privacy.** The overlay sends nothing to the internet. To find the map's name, and to notice when a match is over, it takes pictures of the bottom left, the lower middle and the bottom right corner of the screen about once a second while the game is active, checks them on your computer and discards them. You can turn this off in the settings.

## About

This is an unofficial fan project. It isn't made, approved or sponsored by Behaviour Interactive. Dead by Daylight and its names belong to their owners.

## Licence

The code is under the [MIT licence](LICENSE), which doesn't cover the map pictures. The font [Onest](https://github.com/googlefonts/onest) is under the [SIL Open Font License](ui/fonts/OFL.txt). The letters that the overlay compares titles with are a changed part of the font [Roboto](https://github.com/googlefonts/roboto-2), which is under the [Apache License 2.0](crates/core/fonts/LICENSE-roboto.txt).

## Development

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build and test the overlay, [CHANGELOG.md](CHANGELOG.md) lists what changed, and [RELEASING.md](RELEASING.md) describes how a release is made.
