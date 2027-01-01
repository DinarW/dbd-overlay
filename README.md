<div align="center">

# DBD Overlay

**Callout maps over your Dead by Daylight match.**<br>
The overlay recognises the map when the match starts and shows it by itself.

<a href="https://github.com/DinarW/dbd-overlay/releases/latest"><img src="docs/download.webp" alt="Download for Windows" width="260"></a>

Free · Windows 10 and 11 · English, German, Russian, Brazilian Portuguese, Spanish and Polish

[Install](#install) · [Use](#use) · [Help](#if-something-doesnt-work) · [Is it safe?](#is-it-safe)

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/demo-still.webp">
  <img src="docs/demo.webp" alt="A match starts and the map opens at the top right. M hides it and shows it again. F2 starts two perk timers below it. The settings open with a list of maps, and under Map settings the map gets larger and less see-through.">
</picture>
</p>

</div>

- **Opens by itself.** The overlay reads the map's name from the screen when the match starts, and removes the map when the match is over.
- **One key.** <kbd>M</kbd> shows or hides the map at any time.
- **Perk timers.** Press <kbd>F2</kbd> when a survivor is unhooked, and the overlay counts down Off the Record and Decisive Strike beside the map.
- **Crosshairs for killers.** Press <kbd>F3</kbd> for a crosshair that suits your killer, such as the Huntress, Springtrap or the Artist.
- **Streaks.** Show your win streak, your wins and losses, or how many killers you have won with in a row. One key counts a match.
- **Easy on the eyes.** Each realm has its own quiet colour on a dark ground, so the numbers stay readable.
- **Made to fit.** Change the keys and the map's opacity, size and position.
- **Hands off the game.** It doesn't read the game's memory or files, and it sends nothing to the internet.

## 45 maps from 21 realms

![Small drawings of all 45 maps with their callout numbers, in the colours of their realms](docs/maps.webp)

## Install

You need Windows 10 or 11 (64-bit).

1. Download `dbd-overlay-<version>-setup.exe` from the [releases page](https://github.com/DinarW/dbd-overlay/releases/latest) and run it. It installs for your user only and needs no administrator rights.
2. The installer isn't signed, so Windows may warn about an unknown publisher. Only continue if you downloaded it from this page. **More info** shows the button to run it. [Check your download](SECURITY.md#check-your-download) explains how to make sure that the file is the right one.
3. In the game's graphics options, choose **Windowed Fullscreen**. The overlay can also appear over **Fullscreen**, but if the game's resolution is lower than your screen's, Windows switches to the screen's own while the settings are open.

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
| <kbd>F2</kbd> | Start the timers for an unhooked survivor |
| <kbd>F3</kbd> | Show or hide the [crosshair](#crosshairs) of your killer |
| <kbd>F6</kbd> | Count a match as [won](#streaks), if a streak is shown |
| <kbd>F7</kbd> | Count a match as lost |
| <kbd>Shift</kbd> + <kbd>F1</kbd> | Open or close the settings |

### Settings

![Four tabs of the settings: the list of realms and maps, the timers, the crosshairs, and the streaks](docs/settings.webp)

**Map** is for choosing the map yourself, by realm or by name. You can also give a map [your own picture](#your-own-map-pictures) there. Click **Map settings** for the rest:

- **Key.** Click the key that shows or hides the map to change it.
- **Map on the screen.** Click a dot on the small screen to move the map there. Change its opacity and size, and show its name below it.
- **Detection.** The map can open by itself for 10 seconds, until you press <kbd>M</kbd>, or not at all, which shows only its name. You can also switch the reading off.

**Timers** is for the countdowns beside the map. See [Perk timers](#perk-timers).

**Crosshair** is for killers who throw, shoot or strike from afar. See [Crosshairs](#crosshairs).

**Streaks** is for the panels with your won matches. See [Streaks](#streaks).

**Settings** has everything else:

- **Keys.** Change the key that opens the settings. The other keys are in their own tabs, and they only work while the game is active unless you switch that off here.
- **Language.** Choose the one your game uses: English, German, Russian, Brazilian Portuguese, Spanish or Polish. Maps are recognised in all of them, whichever you choose, and also in the Spanish of Latin America.

### Perk timers

You start a timer yourself with its key, at the moment the effect starts. The overlay doesn't see what happens in the match.

- Each timer shows an icon in a circle, for most of them the one from the game. The circle gets shorter, and the used part of the icon turns gray.
- Press the key again to start over, for example for the next survivor. Press it twice quickly to stop the timer.
- The circle is yellow for the last 5 seconds. When the time is over, the timer lights up for 3 seconds.
- All timers stop when the match is over.

In the settings you choose up to eight timers. Each one has its own key, time, size, opacity and color. They stand beside the map, but you can drag each one to another place on the small screen there. If you prefer a number, switch on **Show the seconds**.

| Survivors | Seconds | Starts |
| --- | --- | --- |
| Off the Record | 40 | when a survivor is unhooked |
| Decisive Strike, also called Will to Live | 60 | when a survivor is unhooked |
| Borrowed Time | 20 | when its owner unhooks a survivor |
| Unhook protection, which every survivor has | 10 | when a survivor is unhooked |
| Made for This | 10 | when its owner has healed someone |
| We're Gonna Live Forever | 10 | when a dying survivor was healed |
| Exhausted | 40 | when a survivor uses a perk such as Sprint Burst |
| Wiggle | 16 | when a carried survivor starts to struggle |
| Reassurance | 30 | when it pauses the hook |

| Killers | Seconds | Starts |
| --- | --- | --- |
| Corrupt Intervention | 120 | when the match starts |
| Dead Man's Switch | 40 | when a survivor is hooked |
| Dragon's Grip | 30 | when the killer kicks a generator |
| Bamboozle | 16 | when the killer vaults a window |
| Blood Fury of the Oni | 45 | when he starts it. Each further press takes 7 seconds away, for a survivor he downed |
| Victor of the Twins | 20 | when he holds on to a survivor |

You can also make your own timers with a name and any time up to an hour.

Several timers can share a key. The times are those of the best version of each perk in version 10.3.2 of the game. When an update of the game changes one, enter the new time in the settings. The game pauses Exhausted while the survivor runs, so it can last longer than the timer.

### Crosshairs

1. Open the settings, choose the **Crosshair** tab and click your killer.
2. In the match, press <kbd>F3</kbd>. The crosshair stays until you press the key again or the match is over.

Every killer starts with the shape that suits the power, in the middle of the screen:

| Shape | Killers | Why |
| --- | --- | --- |
| Dot with marks below | Huntress, Springtrap, Clown, Plague, Unknown, Krasue | What they throw or spit falls on its way. The farther the survivor is, the lower the mark that you put on them. |
| Cross | Art the Clown, Trickster, Deathslinger, Jason, Singularity | Their shots and throws fly straight. For Art, that is his handgun. |
| Line | Artist, Pyramid Head, Nemesis, Xenomorph, Dracula | They hit along a line in front of them, so only the direction matters. |

You can choose another shape, size, opacity and color for each killer. **Another killer** is for everyone else.

The overlay doesn't know where a throw lands, and the marks don't stand for certain distances. To set up your crosshair, start a custom match, throw at a wall, open the settings and drag the crosshair on the small screen until the real one is on that spot. The arrow keys move it in tiny steps. For the marks, change the size until they fit the distances you throw at most.

The game itself has no crosshair for most killers, and some players find one unfair. The overlay only draws it on your screen. It doesn't aim, and the game doesn't get anything from it.

### Streaks

Three panels can stay over the game. They are all off at first. Switch on what you like in the **Streaks** tab:

- **Win streak.** The matches you won in a row, your best streak, and a goal if you enter one. Each killer has a streak of its own. As a survivor you can count solo escapes, matches in which 3 or 4 survivors escape, or only those in which all 4 do. You can also add streaks with your own names.
- **Wins and losses.** All matches since you last started again.
- **Every killer in a row.** How many killers you have won with since your last lost match as a killer. Leave out the killers you don't have. **Random killer** chooses one of those that are left.

Choose what your next match counts for. When the match is over, press <kbd>F6</kbd> if you won or <kbd>F7</kbd> if you lost. You decide what a win is, because the overlay doesn't see how a match went. If you pressed the wrong key, press the other one within 10 seconds. Later, you can take the last match back or correct the numbers in the settings.

Drag a panel to another place on the small screen there, and change its size, opacity and color, or show only the text. The lowest part of the screen stays free, because the overlay reads the map's name there. The panels go away while you use another program, and your numbers are still there the next time you start the overlay. They are only kept on your computer.

### Your own map pictures

If your team has its own callouts, the overlay can show your picture instead of the built-in map.

1. Open the settings and choose the map.
2. Click **Use your own picture** and choose a PNG, JPEG or WebP file. You can also copy a picture, for example from a chat, and press <kbd>Ctrl</kbd> + <kbd>V</kbd>.

The overlay keeps a copy of the picture on your computer, so you can move or delete the file afterwards. **Use built-in map** deletes that copy and brings the drawing back.

A picture with a transparent background covers less of the game. The opacity in the settings fades the whole picture, and not mostly the ground as with the built-in maps, so you may want to raise it.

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

**Your privacy.** The overlay sends nothing to the internet. About once a second it checks whether the game is the window you are using. To find the map's name, and to notice when a match is over, it takes pictures of the bottom left, the lower middle and the bottom right corner of the screen about once a second while the game is active, checks them on your computer and discards them. You can turn this off in the settings.

## About

This is an unofficial fan project. It isn't made, approved or sponsored by Behaviour Interactive. Dead by Daylight and its names belong to their owners.

## Licence

The code is under the [MIT licence](LICENSE), which doesn't cover the map pictures or the pictures from the game in `ui/game-icons`. Those belong to Behaviour Interactive and its partners. The fonts [Onest](https://github.com/googlefonts/onest) and [Tektur](https://github.com/hyvyys/Tektur) are under the [SIL Open Font License](ui/fonts/OFL.txt). The letters that the overlay compares titles with are a changed part of the font [Roboto](https://github.com/googlefonts/roboto-2), which is under the [Apache License 2.0](crates/core/fonts/LICENSE-roboto.txt).

## Development

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build and test the overlay, [CHANGELOG.md](CHANGELOG.md) lists what changed, and [RELEASING.md](RELEASING.md) describes how a release is made.
