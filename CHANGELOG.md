# Changelog

Versions follow [Semantic Versioning](https://semver.org).

## [0.0.4]

- Web pages: a new tab in the settings shows any web page over the game, exactly as it looks. Paste a link, such as your stats on NeatQueue or a page with the song that is playing, and choose its place, size and opacity. The code that websites offer for embedding, such as a music player, works too. Drag a frame to show only a part of the page. Clicks and keys still go to the game. You can sign in to a website for pages that need it, and sign out again. The overlay only goes online for pages that you add, for world records, and to check for updates.
- 1v1 timer: a new tab in the settings has a panel for two players who take turns at being chased. F4 starts and stops the clock, the longer chase gets the point, and the panel shows how far the second chase is from the first one. F5 takes a wrong press back, and F8 changes who is chased. Choose names, one of three looks, and how many points win. It is off until you switch it on.
- ReShade presets can change with the map. If you use ReShade in the game, switch on "Change ReShade's preset with the map" in the Settings tab and close the game once. The overlay finds the presets by their names, and you can choose another one for each map, for maps without a preset, and for the menus. The preset changes with your next click or step, because the overlay never presses keys for you.
- Crosshairs for the Huntress and Springtrap can follow your throws. They then show only while you hold the right mouse button: two marks close in, and the color changes when the throw is at full charge. Switch on "Show only during a throw" in the Crosshair tab. You can change the time to full charge there too, for add-ons that shorten it.
- The streak panels have seven looks that move: Edge, Plates, Strip, Ring, Scratches, Embers and Line. Give a panel your own heading, leave out the portrait, the best or the background, and show a goal or the world record. You choose whether a panel always moves, only after a match, or never.
- The world record of your killer can fill in by itself. Choose "World record" as the third number of the win streak and switch on "Load it from the internet". Once a day, the overlay then reads the records from [DBD streaks](https://dbdstreaks.com/). This is off at first. You can still type a record yourself.
- The panel "Every killer in a row" is gone, together with its numbers. All other streaks stay. The button for a random killer stays too, and you choose which killers it leaves out.
- More maps open by themselves. Some names were not recognised at the start of a match because the overlay expected their letters closer together than the game draws them, for example "Family Residence". Names on snow and grass are also recognised much more often now.
- The timers for Borrowed Time and wiggling show the icons that you see in the match: the one for Endurance with its arrow, and the survivor over the killer's shoulder.
- Check for updates: the Settings tab shows your version and has a button that looks for a newer one. If there is one, another button opens its page in your browser. The overlay never checks by itself.
- The tabs in the settings are icons now, with more space between them. The open tab shows its name, and so does any other one while the mouse is on it.

## [0.0.3]

- Perk timers: press a key when an effect starts, and its icon appears in a circle that runs down. F2 starts Off the Record and Decisive Strike for a survivor who was just unhooked.
- The settings have a new tab for the timers. There are 15 ready-made ones for survivors and killers, such as Borrowed Time and Corrupt Intervention, and you can make your own. Up to eight fit on the screen.
- Every timer has its own key, size, opacity and color. Drag it to another place on the small screen in the settings if you don't want it beside the map.
- Crosshairs for killers who throw, shoot or strike from afar, such as the Huntress, Springtrap, Art the Clown and the Artist. Choose your killer in the new Crosshair tab and press F3 in the match. Each killer keeps a crosshair with its own shape, size, color and place.
- Streaks: a new tab in the settings has three panels that can stay over the game. They show your win streak with your best and a goal, your wins and losses, and how many killers you have won with in a row. F6 counts a won match and F7 a lost one. Every killer has a streak of its own, there are three for survivors, and you can add your own. All panels are off until you switch them on.
- Your own map pictures: give any map your own picture, for example with the callouts of your team. Choose the map in the settings, then a PNG, JPEG or WebP file, or paste a picture with Ctrl + V. One click brings the built-in map back.
- The settings of the map are now in the Map tab, under "Map settings": its key, place, opacity and size, and how it opens by itself.
- New languages: Brazilian Portuguese, Spanish and Polish, for recognising maps and for the settings. The map names of the Spanish of Latin America are recognised too.
- The search for a map also works without accents, so "wieza" finds "Wieża Węglowa".
- New icon in the app's violet. It is also sharper beside the clock.
- The settings and the map keep their right size when Windows changes the resolution, as it does when you open the settings over a fullscreen game with a lower one.

## [0.0.2]

This version was first published without the new look. If your settings don't have two tabs, download it again. The installer then says that 0.0.2 is already installed: leave "Add/Reinstall components" selected and choose **Next**. Your settings stay.

New look:

- The maps are drawn anew and stay sharp at any size.
- Each realm has its own quiet color, on a dark ground that keeps the numbers readable over bright places.
- The settings have two tabs: one for the maps, with more room for the list, and one for everything else.
- A small screen in the settings shows where the map goes, how large it is and how much shows through.
- The language is chosen from a list.
- The message about a recognised map shows its picture and its realm.

During a match:

- Removes the map when the match is over, so the last one can't be mistaken for the next.
- A line below the map shows how long it stays open by itself.
- "Last match?" stands below the map and no longer covers a number. It also marks a map that you had chosen by hand in the match before, but not one that you choose between two matches.
- The hint that no map is chosen goes away by itself after 5 seconds.
- Does less work. It looks closely for a title when there is a sign of one, and otherwise only every 5 seconds.
- Writes Treatment Theater and the MacMillan Estate as the game does.

## [0.0.1]

The first release.

- Shows a callout map of the current match over the game. M shows or hides it.
- Recognises the map from its title when a match starts, also in front of snow and grass, with ReShade, and with any interface scale from 70% to 100%.
- Opens the map by itself when it is recognised: for 10 seconds, until you close it, or not at all.
- Recognises the map in the match details, which Tab opens, if the title was missed.
- Marks the map with "Last match?" when a new match may have started and its map wasn't recognised.
- Maps can also be chosen by hand, by realm, by picture or by search.
- Settings for the keys and for the map's opacity, size, position and name.
- On a computer with several screens, the map opens on the one with the game.
- Available in English, German and Russian.
