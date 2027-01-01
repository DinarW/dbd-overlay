/** All killers with their names in the game, in the order in which they came. */
export const killers = await (await fetch("killers.json")).json();

/** As in streaks.rs, like the names of the streaks. */
export const OWN = "own:";
export const SURVIVOR = ["solo", "three_out", "four_out"];

const byId = new Map(killers.map((killer) => [killer.id, killer]));

export const isKiller = (id) => byId.has(id);

/** What a streak is called. */
export function streakName(id, language, t) {
  if (id.startsWith(OWN)) return id.slice(OWN.length);
  const killer = byId.get(id);
  return killer ? (killer.name[language] ?? killer.name.en) : t.survivorStreaks[id];
}

/** The game's picture of a killer. It takes itself away if there is none, because
    the overlay also works without the folder game-icons. A `lazy` one is only
    loaded once it can be seen. */
export function portrait(id, lazy = false) {
  const picture = new Image();
  picture.className = "portrait";
  picture.alt = "";
  picture.draggable = false;
  picture.addEventListener("error", () => picture.remove());
  if (lazy) picture.loading = "lazy";
  picture.src = `game-icons/killers/${id}.webp`;
  return picture;
}
