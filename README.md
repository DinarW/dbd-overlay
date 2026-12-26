<div align="center">

# DBD Overlay

**Callout maps over your Dead by Daylight match.**<br>
The overlay recognises the map when the match starts and shows it by itself.

<a href="https://github.com/DinarW/dbd-overlay/releases/latest"><img src="docs/download.webp" alt="Download for Windows" width="260"></a>

Free · Windows 10 and 11 · English, German and Russian

[Install](#install) · [Use](#use) · [Help](#if-something-doesnt-work) · [Is it safe?](#is-it-safe)

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/demo-still.webp">
  <img src="docs/demo.webp" alt="A match starts and the map opens at the top right. M hides it and shows it again. The settings open with a list of maps, and in the second tab the map gets larger and less see-through.">
</picture>
</p>

</div>

- **Opens by itself.** The overlay reads the map's name from the screen when the match starts, and removes the map when the match is over.
- **One key.** <kbd>M</kbd> shows or hides the map at any time.
- **Easy on the eyes.** Each realm has its own quiet colour on a dark ground, so the numbers stay readable.
- **Made to fit.** Change the keys and the map's opacity, size and position.
- **Hands off the game.** It doesn't read the game's memory or files, and it sends nothing to the internet.

## 45 maps from 21 realms

![Small drawings of all 45 maps with their callout numbers, in the colours of their realms](docs/maps.webp)

## Install

You need Windows 10 or 11 (64-bit).

1. Download `dbd-overlay-<version>-setup.exe` from the [releases page](https://github.com/DinarW/dbd-overlay/releases/latest) and run it. It installs for your user only and needs no administrator rights.
2. The installer isn't signed, so Windows may warn about an unknown publisher. Only continue if you downloaded it from this page. **More info** shows the button to run it. [Check your download](SECURITY.md#check-your-download) explains how to make sure that the file is the right one.
3. In the game's graphics options, choose **Windowed Fullscreen**. Overlays can't appear over exclusive fullscreen.

On some Windows 11 PCs, [Smart App Control](https://support.microsoft.com/windows/smart-app-control-faq-285ea03d-fa88-4d56-882e-6698afdb7003) blocks unsigned apps that Windows doesn't know yet, and it allows no exceptions. The overlay can't be installed there for now. Please don't turn this protection off just for the overlay.

<details>
<summary><b>Update or remove the overlay</b></summary>

The overlay never goes online, so it doesn't look for updates itself. To hear about new versions, choose **Watch**, **Custom** and then **Releases** at the top of this page. You need a GitHub account for that.

To update:

1. Download the newer installer from the releases page and run it.
2. When it says that the overlay is already installed, choose **Do not uninstall**. The other choice is selected at first. Your settings stay.
3. If the overlay is still running, the installer offers to close it. Choose **OK**.

To remove the overlay, uninstall "DBD Overlay" in the Windows settings.

</details>

## Use

Start the overlay. The settings open, and the app stays next to the clock in the taskbar. When a match starts, the overlay reads the map's name at the bottom left of the screen and opens the map for 10 seconds. A line below the map shows how long it stays. The map goes away when the match is over.

| Default key | Action |
| --- | --- |
| <kbd>M</kbd> | Show or hide the map |
| <kbd>Shift</kbd> + <kbd>F1</kbd> | Open or close the settings |

### Settings

![The two tabs of the settings: the list of realms and maps, and the options](docs/settings.webp)

**Map** is for choosing the map yourself, by realm or by name.

**Settings** has everything else:

- **Map on the screen.** Click a dot on the small screen to move the map there. Change its opacity and size, and show its name below it.
- **Detection.** The map can open by itself for 10 seconds, until you press <kbd>M</kbd>, or not at all, which shows only its name.
- **Keys.** Click a key to change it.
- **Language.** Choose the one your game uses: English, German or Russian.

### If something doesn't work

<details>
<summary><b>The map isn't recognised</b></summary>

Open the match details with Tab for a moment. The overlay reads the name there too, if Windows can read text in your language. The settings tell you if it can't. Add the language in the Windows settings under Time & language then.

</details>

<details>
<summary><b>"Last match?" stands below the map</b></summary>

A new match may have started, but its map wasn't recognised, so this is still the one from before. Open the match details with Tab, or choose the map in the settings.

</details>

<details>
<summary><b>The map is at the bottom left of the screen</b></summary>

Names appear there too, so a map you opened there has to be closed before the next match. One that opened by itself there closes after 10 seconds.

</details>

<details>
<summary><b>The map is at the bottom right of the screen</b></summary>

The overlay looks for a button there to know that a match is over. It can't see the button under an open map, so close the map yourself.

</details>

<details>
<summary><b>The keys do nothing in the game</b></summary>

Check whether the game runs as administrator. If it does, the overlay has to as well.

</details>

<details>
<summary><b>The map doesn't appear over the game</b></summary>

Choose Windowed Fullscreen in the game's graphics options.

</details>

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
