# Guide to DBD Overlay

Everything the overlay can do, and how to set it up. To install it, see the [front page](../README.md#install).

- [In a match](#in-a-match), with all keys
- [Settings](#settings)
- [Maps](#maps) and [your own map pictures](#your-own-map-pictures)
- [Perk timers](#perk-timers)
- [Crosshairs](#crosshairs)
- [Streaks](#streaks)
- [1v1 timer](#1v1-timer)
- [Show the overlay on a stream](#show-the-overlay-on-a-stream)
- [Web pages](#web-pages)
- [ReShade presets](#reshade-presets)
- [If something doesn't work](#if-something-doesnt-work)

## In a match

Start the overlay. The settings open, and the app stays next to the clock in the taskbar. When a match starts, the overlay reads the map's name at the bottom left of the screen and opens the map for 10 seconds. A line below the map shows how long it stays. The map goes away when the match is over.

| Default key | Action |
| --- | --- |
| <kbd>M</kbd> | Show or hide the map |
| <kbd>F2</kbd> | Start the timers for an unhooked survivor |
| <kbd>F3</kbd> | Show or hide the [crosshair](#crosshairs) of your killer |
| <kbd>F6</kbd> | Count a match as [won](#streaks), if a streak is shown |
| <kbd>F7</kbd> | Count a match as lost |
| <kbd>F4</kbd> | Start or stop a chase, if the [1v1 timer](#1v1-timer) is on |
| <kbd>F5</kbd> | Take the last press in a 1v1 back |
| <kbd>F8</kbd> | Change who is chased in a 1v1 |
| <kbd>Shift</kbd> + <kbd>F1</kbd> | Open or close the settings |

## Settings

![Four tabs of the settings: the list of realms and maps, the timers, the crosshairs, and the streaks](settings.webp)

The settings cover the whole screen. What you can click is violet, and buttons have a dark violet ground. The large **on** or **off** beside a name, such as **Win streak**, switches the whole panel. The question mark at the top right shows a short explanation for everything, and another click hides them again.

While you drag a slider for size or opacity, or something on a small screen, the settings fade away. You then see the real map, timer or panel over the game, and the settings come back when you let go.

**Map** is for choosing the map yourself, by realm or by name. You can also give a map [your own picture](#your-own-map-pictures) there. Click **Map settings** for the rest:

- **Key.** Click the key that shows or hides the map to change it.
- **Map on the screen.** Click a dot on the small screen to move the map there. Change its opacity and size, and show its name below it.
- **Detection.** The map can open by itself for 10 seconds, until you press <kbd>M</kbd>, or not at all, which shows only its name. You can also switch the reading off.

**Timers** is for the countdowns beside the map. See [Perk timers](#perk-timers).

**Crosshair** is for killers who throw, shoot or strike from afar. See [Crosshairs](#crosshairs).

**Streaks** is for the panels with your won matches. See [Streaks](#streaks).

**1v1** is for the timer of a 1v1. See [1v1 timer](#1v1-timer).

**Web** is for showing web pages over the game. See [Web pages](#web-pages).

**Settings** has everything else. If you use ReShade, that includes its [presets](#reshade-presets).

- **Keys.** Change the key that opens the settings. The other keys are in their own tabs, and they only work while the game is active unless you switch that off here.
- **Language.** Choose the one your game uses: English, German, Russian, Brazilian Portuguese, Spanish or Polish. Maps are recognised in all of them, whichever you choose, and also in the Spanish of Latin America.
- **Check for updates.** Shows whether there is a newer version than yours. If there is, **Download new version** closes the settings and opens the page with the installer in your browser.

## Maps

The overlay has 45 maps from 21 realms. Each realm has its own quiet colour on a dark ground, so the numbers stay readable.

![Small drawings of all 45 maps with their callout numbers, in the colours of their realms](maps.webp)

## Your own map pictures

If your team has its own callouts, the overlay can show your picture instead of the built-in map.

1. Open the settings and choose the map.
2. Click **Use your own picture** and choose a PNG, JPEG or WebP file. You can also copy a picture, for example from a chat, and press <kbd>Ctrl</kbd> + <kbd>V</kbd>.

The overlay keeps a copy of the picture on your computer, so you can move or delete the file afterwards. **Use built-in map** deletes that copy and brings the drawing back.

A picture with a transparent background covers less of the game. The opacity in the settings fades the whole picture, and not mostly the ground as with the built-in maps, so you may want to raise it.

## Perk timers

You start a timer yourself with its key, at the moment the effect starts. The overlay doesn't see what happens in the match.

- Each timer shows an icon in a circle, for most of them the one from the game. The circle gets shorter, and the used part of the icon turns gray.
- Press the key again to start over, for example for the next survivor. Press it twice quickly to stop the timer.
- The circle is white. For the last 5 seconds it takes the color that you chose. When the time is over, the timer lights up for 3 seconds.
- All timers stop when the match is over.

In the settings you choose up to eight timers. Each one has its own key, time, size, opacity and color. They stand right beside the map, but you can drag each one to another place on the small screen there. If you prefer a number, switch on **Show the seconds**.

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

## Crosshairs

1. Open the settings, choose the **Crosshair** tab and click your killer.
2. In the match, press <kbd>F3</kbd>. The crosshair stays until you press the key again or the match is over.

Every killer starts with the shape that suits the power, in the middle of the screen:

| Shape | Killers | Why |
| --- | --- | --- |
| Landing line | Huntress | It shows where the hatchet lands, see below. |
| Dot with marks below | Springtrap, Clown, Plague, Unknown, Krasue | What they throw or spit falls on its way. The farther the survivor is, the lower the mark that you put on them. |
| Cross | Art the Clown, Trickster, Deathslinger, Jason, Singularity | Their shots and throws fly straight. For Art, that is his handgun. |
| Line | Artist, Pyramid Head, Nemesis, Xenomorph, Dracula | They hit along a line in front of them, so only the direction matters. |

You can choose another shape, size, opacity and color for each killer. **Another killer** is for everyone else.

Once you have chosen a crosshair, the overlay changes it to the one of the killer you play. It reads the name while you search for a match, as for the [streaks](#streaks). You can switch that off above the list of killers. In custom matches, choose the killer yourself.

### Where the hatchet of the Huntress lands

The line stands for hatchets that fly 8 to 24 metres. The wide mark is near, the narrow one far. A weak throw drops a lot on its way, so the line is long. While you hold the right mouse button, it gets shorter, and at full charge it turns green and is almost one point. That point is a little below the middle of the screen, and it is right for nearly every distance.

The two marks beside the line are for a survivor who runs straight across. Put the outer mark on them, and the line is as far ahead of them as the hatchet needs, at every distance. Aim less far ahead if they run towards you or away from you. You can switch these marks off.

- **Field of view:** choose the same number as in the game's settings. Otherwise the line is too high or too low.
- **Time to full charge:** change it if your add-ons shorten the wind-up.
- These places were measured in version 10.3.2 of the game, without add-ons. Hatchets that fly faster land a little higher. The overlay also doesn't know if the survivor stands higher or lower than you.

### All other crosshairs

The overlay doesn't know where these throws land, and the marks don't stand for certain distances. To set up your crosshair, start a custom match, throw at a wall, open the settings and drag the crosshair on the small screen until the real one is on that spot. The arrow keys move it in tiny steps. For the marks, change the size until they fit the distances you throw at most.

For the Huntress and Springtrap, **Show only during a throw** makes the crosshair follow the right mouse button. After <kbd>F3</kbd> it shows briefly and then waits. While you hold the button, two marks close in on it (the landing line has its own), and it changes color when the throw is at full charge. That takes 1.9 seconds for the Huntress and 1 second for Springtrap. Some add-ons and updates of the game change it, so you can set the time yourself. The overlay only sees the button, not the game: the crosshair also shows when you have no hatchet left, and it doesn't work with a controller or if you chose another button in the game.

The game itself has no crosshair for most killers, and some players find one unfair. The overlay only draws it on your screen. It doesn't aim, and the game doesn't get anything from it.

## Streaks

Two panels can stay over the game. Both are off at first. Switch on what you like in the **Streaks** tab:

- **Win streak.** The matches you won in a row, your best streak, and a goal if you enter one. Each killer has a streak of its own. As a survivor you can count solo escapes, matches in which 3 or 4 survivors escape, or only those in which all 4 do. You can also add streaks with your own names.
- **Wins and losses.** All matches since you last started again.

Choose what your next match counts for. As a killer you don't have to: while you search for a match, the game shows your killer's name below the **Cancel** button, and the overlay switches to the streak of that killer. Streaks with your own names stay, because they can be for any killer. In custom matches and as a survivor there is no such name, so choose the streak yourself when you change from killer to survivor. To switch this off, click **Switch to the killer I play**.

When the match is over, press <kbd>F6</kbd> if you won or <kbd>F7</kbd> if you lost. You decide what a win is, because the overlay doesn't see how a match went. After a match, the two keys show next to the panel for 10 seconds, unless you already pressed one, or the match was canceled while it loaded. You can switch that off. If you pressed the wrong key, press the other one within 10 seconds. If you already chose the next killer, the match still counts for the last one, and the panel changes 10 seconds later. Later, you can take the last match back or correct the numbers in the settings.

Between matches, a list below your win streak shows the streaks and best streaks of your other killers, the longest streak first. Killers without a win aren't listed. Three show at once, and the list moves on to the next ones until a new match starts. You can switch that off too.

Not sure which killer to play? Click **Change**, then **Random killer**. Switch on the choice above the list to leave out killers, for example those you don't have.

Under **Look**, each panel has its own settings:

| Look | What it shows |
| --- | --- |
| Edge | The killer beside a large number, and a bar that fills up below |
| Plates | The killer beside three rows with the numbers |
| Strip | One low line with everything |
| Ring | A circle around the killer that fills up to your goal, or to your best if you have none |
| Scratches | A mark for every win, up to 25 |
| Embers | A glowing number. The closer you are to your best, the more sparks rise. |
| Line | Only the words and the numbers |

Wins and losses can have Edge, Plates, Strip or Line. Write your own heading, leave out the portrait, the best or the background, and show a goal, the [world record](#world-records) or neither. The panels always move a little. You can also let them move only after a match, or not at all.

Drag a panel to another place on the small screen in the **Streaks** tab, and change its size, opacity and color. The lowest part of the screen stays free, because the overlay reads the map's name there. The panels go away while you use another program, and your numbers are still there the next time you start the overlay. They are only kept on your computer.

### World records

Under **Look**, choose **World record** as the **Third number** of the win streak. Then type the record, or switch on **Load it from the internet**. That is off at first.

The records come from [DBD streaks](https://dbdstreaks.com/), with the permission of its owner. They are the longest streaks with each killer that the site lists, for matches with 4 kills, or 3 kills and the hatch. Players report them, so they aren't official, and there are none for survivor streaks or your own.

Once a day, after you start the overlay or between two matches, it opens that page where you can't see it, reads the numbers and closes it again. That takes a few seconds. The website sees what it would see of any visitor, but nothing about your streaks. If the page can't be reached, you keep the last numbers. A number that you typed yourself always stays. Empty the field to see the loaded one again.

## 1v1 timer

In a 1v1, two players take turns. Each of them is chased once per round, and the longer chase gets the point. The timer shows both chases, the points and the time to beat. It is off at first: switch it on in the **1v1** tab and enter both names.

1. Press <kbd>F4</kbd> when the first chase starts, and again when the survivor goes down.
2. Do the same for the second chase. The panel now shows how far it is from the first one, for example −12.3. It turns yellow for the last 10 seconds, and green once the second chase is longer.
3. The longer chase gets the point, and the next <kbd>F4</kbd> starts the next round. Two chases that show the same time are a draw.

You agree on when a chase starts and ends, because the overlay doesn't see it.

- **Pressed too early or by accident?** <kbd>F5</kbd> takes the last press back. A clock that you stopped goes on as if it had never stopped. Press it twice to repeat the whole chase.
- **The wrong name lights up?** <kbd>F8</kbd> changes who is chased. Times that were already taken in this round change sides too.
- **Points that win the set.** When a player has that many, the set is won, and the next <kbd>F4</kbd> starts a new one. Leave it empty to play on without an end.

There are three looks: **Strip**, a low line, **Plates**, which is higher and has larger numbers, and **Edge** for a corner. Change the color, size, opacity and background there as well, and drag the panel to another place. You can correct the points in the same tab. They are gone when you close the overlay, but the names stay.

The keys only belong to the timer while it is switched on.

## Show the overlay on a stream

Viewers can see the overlay over your game, without the rest of your screen. In the **Settings** tab, switch on **Show the overlay in OBS**, and add the link there as a **Browser** source above your **Game Capture**. The [OBS guide](obs-guide.md) shows every step, also for the sound and for web pages.

## Web pages

The overlay can keep any web page over the game, exactly as the page looks: your stats, the song that is playing, the chat of a stream. Copy the link of the page, open the **Web** tab and paste it there. You can add up to four.

Some websites offer code instead, to embed a part of them such as a music player. It starts with `<iframe`. Paste all of it, and the overlay takes the address and the size from it.

- **Place and size.** Drag the page on the small screen. Width and height decide how much of it you see, and the size makes all of it larger or smaller.
- **Only a part of it.** Open **Look** and drag the edges or corners of the frame, for example to keep a player and lose its track list. Drag the frame itself to show another part of the same size, or type how much to cut from each side. The page beside it changes while you drag.
- **Background.** Switch it off if you only want the writing. This works with simple pages, and some keep their background anyway.
- **Load again.** Many pages stay up to date by themselves. For the others, choose every 1, 5 or 15 minutes.
- **Mouse.** In a match, clicks and keys go to the game and never to the page. In the **Web** tab, your pages stand beside their settings. There you can click and scroll in them, for example to close a message about cookies. The overlay remembers how far you scrolled.

### Sign in to a website

Most pages don't need this. Some show more when you are signed in: a music service, for example, may play only the start of each song to guests.

1. Open the **Web** tab and click the sign-in link in the page itself. If it has none, or nothing happens, open **Look** and press **Sign in** at the end. The website opens in an ordinary window.
2. Sign in as in a browser. The top of the window tells whose page it is, so check that before you type a password.
3. Close the window. The settings come back, and the page loads again.

You stay signed in inside the overlay, also after a restart. The overlay doesn't see your password, and your own browser isn't affected. To sign out of all websites at once, press **Sign out** at the bottom of the **Web** tab, which is there once you opened such a window. That also deletes everything else that they saved here. Removing a page doesn't sign you out.

Some websites, such as Google, may refuse to sign you in from inside another program. Choose another way to sign in if there is one.

### YouTube

Paste the link of a video, a short, a live stream or a playlist, as you copy it from YouTube. The overlay shows the player alone, without the rest of the page, and starts where the link says. The code from **Share** > **Embed** works too.

- **Start the video in the Web tab of the settings.** In a match, the clicks go to the game. The sound, the subtitles and the quality are in the player as well.
- **It pauses while you can't see it,** for example when you leave the game, and goes on when you are back. YouTube doesn't allow its player to play in the background.
- **The player stays as YouTube made it,** with its ads and its buttons. So you can choose its place and size, but you can't fade it or cut it.
- **Some videos don't play here.** Their owners only allow them on YouTube itself, and the player says so.

### Examples

- **Ranked matches on NeatQueue.** Paste the link of your stats page, which has `neatqueue.com/stats/` in it. NeatQueue also has a small panel with your MMR, rank and today's matches, made for streams. One click in the tab shows that one instead. It stays up to date by itself and has no ads, while the stats page can show some.
- **The song that is playing.** Spotify has no page of its own for this, but there are services and programs that make one for streams. They give you a link for a "browser source" in OBS. Paste that link here.

### Good to know

- The pages belong to their websites. The overlay doesn't change what they show, and it can't make a website work that is down. A page that doesn't load stays hidden, and the overlay tries again.
- Only add pages that you trust. The link is saved with your settings, so don't share that file if a link is only meant for you.
- Each page needs about as much memory as a tab in a browser. Switch off the ones that you don't need.
- A page can go right into the bottom right corner if it is at most about a quarter of the screen wide. The rest of the lowest part stays free, because the overlay reads the map's name there. A page in that corner covers the button that continues after a match, but a click still gets to it. The overlay notices the end of the match anyway. Your killer's name in the lobby starts left of the corner, and its start is enough for the overlay if the page is at most 400 of 1920 pixels wide, like NeatQueue's panel, and the game's menu scale is 100 %. A wider page there can hide the name, and then your streak and crosshair don't switch by themselves.

## ReShade presets

If you use [ReShade](https://reshade.me) in the game, the overlay can change its preset with the map.

1. Put your presets beside `ReShade.ini`, or one folder deeper. Presets with the name of a map or a realm, such as `Midwich.ini`, are found by themselves.
2. Open the settings, choose the **Settings** tab and switch on **Change ReShade's preset with the map**. This card only shows if the overlay finds ReShade in the folder of the game.
3. Close the game once. ReShade only reads its keys when the game starts, so the overlay adds them while the game is closed.

There is a preset for each map, one for maps without their own, and one for the menus, which also comes back when a match is over. You can change all of them.

The preset changes with your next click or step after the map was recognised: <kbd>W</kbd>, <kbd>A</kbd>, <kbd>S</kbd>, <kbd>D</kbd>, <kbd>Space</kbd>, <kbd>Tab</kbd> or the left mouse button. ReShade only changes it when a key is pressed, and the overlay never presses keys for you. With a controller, press one of these keys yourself.

The overlay makes a folder `DBD Overlay` beside `ReShade.ini`, which also holds a copy of `ReShade.ini` from before. What you change in ReShade is still saved in your own presets. Before you remove the overlay, switch this off and close the game, so that the overlay can take its keys out of ReShade again.

## If something doesn't work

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

Choose **Windowed Fullscreen** in the game's graphics options. The overlay can also appear over **Fullscreen**, but if the game's resolution is lower than your screen's, Windows switches to the screen's own while the settings are open.

</details>

If that doesn't help, [report the problem](https://github.com/DinarW/dbd-overlay/issues).
