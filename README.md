<div align="center">

<img src="src-tauri/icons/128x128.png" alt="" width="72">

# DBD Overlay

**Maps, perk timers, crosshairs, win streaks, a 1v1 timer and any web page over your Dead by Daylight match.**

<a href="https://github.com/DinarW/dbd-overlay/releases/latest"><img src="docs/download.webp" alt="Download for Windows" width="260"></a>

Free · Windows 10 and 11 · 6 languages

[Install](#install) · [Keys](#keys) · [Guide](docs/guide.md) · [OBS](docs/obs-guide.md) · [Help](docs/guide.md#if-something-doesnt-work) · [Is it safe?](#is-it-safe)

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/demo-still.webp">
  <img src="docs/demo.webp" alt="A match starts and its map opens at the top right. F2 starts two perk timers below the map. F3 shows where the hatchet of the Huntress lands, and the crosshair turns green when the throw is at full charge. F6 counts a won match, and the streak goes from 12 to 13, a new best.">
</picture>
</p>

<a href="docs/guide.md#maps"><img src="docs/card-maps.webp" width="410" alt="Callout maps: 45 maps. The right one opens by itself. Key: M"></a>
<a href="docs/guide.md#perk-timers"><img src="docs/card-timers.webp" width="410" alt="Perk timers: 15 ready to use, or make your own. Key: F2"></a>
<a href="docs/guide.md#crosshairs"><img src="docs/card-crosshairs.webp" width="410" alt="Killer crosshairs: for 16 killers. See where your hatchet will land. Key: F3"></a>
<a href="docs/guide.md#streaks"><img src="docs/card-streaks.webp" width="410" alt="Win streaks: seven animated looks. One key counts a win. Key: F6"></a>
<a href="docs/guide.md#1v1-timer"><img src="docs/card-duel.webp" width="410" alt="1v1 timer: two chases, and the longer one gets the point. Key: F4"></a>
<a href="docs/guide.md#reshade-presets"><img src="docs/card-reshade.webp" width="410" alt="ReShade presets: they change by themselves with the map."></a>
<a href="docs/guide.md#your-own-map-pictures"><img src="docs/card-pictures.webp" width="410" alt="Your own maps: paste the callouts of your team. Keys: Ctrl + V"></a>
<a href="docs/guide.md#web-pages"><img src="docs/card-pages.webp" width="410" alt="Any web page: your stats, your song, and everything else with a link."></a>

Click a picture to read more about it in the guide.

**Streaming?** Viewers can see the overlay in OBS, without the rest of your screen. The [OBS guide](docs/obs-guide.md) shows how.

</div>

## Install

1. Download `dbd-overlay-<version>-setup.exe` from the [releases page](https://github.com/DinarW/dbd-overlay/releases/latest) and run it. You need 64-bit Windows 10 or 11, but no administrator rights.
2. Windows may warn about an unknown publisher, because the installer isn't signed. Only continue if you downloaded it from this page: **More info** shows the button to run it. You can also [check your download](SECURITY.md#check-your-download).
3. In the game's graphics options, choose **Windowed Fullscreen**.

Start the overlay, and the map opens when your next match starts. It recognises maps if your game is in English, German, Russian, Brazilian Portuguese, Spanish or Polish.

<details>
<summary><b>Windows blocks the installer</b></summary>

On some Windows 11 PCs, [Smart App Control](https://support.microsoft.com/windows/smart-app-control-faq-285ea03d-fa88-4d56-882e-6698afdb7003) blocks unsigned apps that Windows doesn't know yet, and it allows no exceptions. The overlay can't be installed there for now. Please don't turn this protection off just for the overlay.

</details>

<details>
<summary><b>Update or remove the overlay</b></summary>

To look for a new version, open the **Settings** tab of the overlay and click **Check for updates**. If there is one, **Download new version** opens its page in your browser. The overlay never checks by itself. To hear about new versions, choose **Watch**, **Custom** and then **Releases** at the top of this page. You need a GitHub account for that.

To update:

1. Download the newer installer from that page and run it.
2. When it says that the overlay is already installed, choose **Do not uninstall**. The other choice is selected at first. Your settings stay.
3. If the overlay is still running, the installer offers to close it. Choose **OK**.

To remove the overlay, uninstall "DBD Overlay" in the Windows settings.

</details>

## Keys

| Default key | Action |
| --- | --- |
| <kbd>M</kbd> | Show or hide the map |
| <kbd>F2</kbd> | Start the timers for an unhooked survivor |
| <kbd>F3</kbd> | Show or hide the crosshair of your killer |
| <kbd>F6</kbd> / <kbd>F7</kbd> | Count a match as won / lost |
| <kbd>F4</kbd> | Start or stop a chase in a 1v1 |
| <kbd>Shift</kbd> + <kbd>F1</kbd> | Open or close the settings |

You can change every key in the settings. The maps and the timers work from the start. Choose your killer's crosshair, your streaks and the 1v1 timer in the settings first. The [guide](docs/guide.md) explains everything, also [what to do if something doesn't work](docs/guide.md#if-something-doesnt-work).

## Is it safe?

- **It stays out of the game.** The overlay doesn't read the game's memory or files, inject code or send key presses. It draws its own window on top. Only if you switch on ReShade presets does it change files, and those are ReShade's own.
- **Its pictures stay on your computer.** To find the names of the map and your killer, and the end of a match, it takes pictures of a few spots at the bottom of the screen about once a second while the game is active, checks them on your computer and discards them. You can turn this off.
- **It only goes online when you want it to.** That is for [web pages](docs/guide.md#web-pages) that you add, for [world records](docs/guide.md#world-records), and when you click **Check for updates**. It opens the pages as a browser would, and tells nobody anything about your matches or your settings.
- **Use it at your own risk.** No overlay can promise that you won't be banned.

<details>
<summary><b>What it does on your computer, in detail</b></summary>

- **Window.** About once a second it checks whether the game is the window you are using.
- **Screen.** The spots are the bottom left, the lower middle, the bottom right corner, and the place beside it that shows your killer's name in the lobby. The overlay only looks there if your streak or your crosshair switches to the killer you play.
- **Keyboard.** It watches the keyboard without holding keys back. The one exception is the settings key, which Windows reserves for the overlay while it runs.
- **Mouse.** It only watches the mouse buttons while you use a crosshair that follows your throws, and the game still gets every click.
- **ReShade.** If you switch on its presets, the overlay also reads and changes ReShade's own files in the folder of the game.
- **Streams.** If you switch on **Show the overlay in OBS**, the overlay opens a page that only programs on your own computer can load. While OBS shows it, the overlay also passes on what its own web pages play. The [OBS guide](docs/obs-guide.md) explains it.
- **Internet.** Without web pages and world records, the overlay connects to nothing, except to GitHub when you click **Check for updates**. A page that you add loads while you play or have the settings open. Its website sees what it would see of any visitor, such as your internet address, and can keep cookies. YouTube also learns that its player runs in this app, because it asks for that. If you sign in to it, you stay signed in until you press **Sign out** in the **Web** tab. It can't use the overlay, and it can only open a window for its own sign-in, when you click. If you load world records, the overlay opens `dbdstreaks.com` once a day in a window that you don't see, reads the numbers and closes it again.

</details>

## About

This is an unofficial fan project. It isn't made, approved or sponsored by Behaviour Interactive. Dead by Daylight and its names belong to their owners.

Found a bug or have an idea? [Open an issue](https://github.com/DinarW/dbd-overlay/issues). [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build the overlay, [CHANGELOG.md](CHANGELOG.md) lists what changed, and [RELEASING.md](RELEASING.md) describes how a release is made.

## Licence

The code is under the [MIT licence](LICENSE), which doesn't cover the map pictures or the pictures from the game in `ui/game-icons`. Those belong to Behaviour Interactive and its partners. The fonts [Alumni Sans](https://github.com/googlefonts/alumni), [Golos Text](https://github.com/googlefonts/golos-text) and [Onest](https://github.com/googlefonts/onest) are under the [SIL Open Font License](ui/fonts/OFL.txt). The letters that the overlay compares titles with are a changed part of the font [Roboto](https://github.com/googlefonts/roboto-2), which is under the [Apache License 2.0](crates/core/fonts/LICENSE-roboto.txt).
