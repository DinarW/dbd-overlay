# Changelog

Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

- The settings have two tabs: one for the maps, with more room for the list, and one for everything else.
- The language is chosen from a list.
- A small screen in the settings shows where the map goes, how large it is and how much shows through.
- Each realm has its own quiet color, on a dark ground that keeps the numbers readable over bright places.
- The maps are drawn anew and stay sharp at any size.
- A line below the map shows how long it stays open by itself.
- "Last match?" stands below the map and no longer covers a number.
- The message about a recognised map shows its picture and its realm.
- Does less work during a match. It only looks closely for a title when there is a sign of one: the thin line below it, or the black bar at the bottom.
- Marks the map with "Last match?" also when you had chosen it by hand in the match before.

## [0.0.2]

- Removes the map when the match is over, so the last one can't be mistaken for the next.
- A map that you choose between two matches isn't marked with "Last match?" any more.
- The hint that no map is chosen goes away by itself after 5 seconds.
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
