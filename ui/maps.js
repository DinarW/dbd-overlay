/** The realms and their maps in the order shown. */
export const realms = await (await fetch("maps.json")).json();

const realmOf = new Map(realms.flatMap(({ id, maps }) => maps.map((map) => [map.id, id])));
const drawings = new Map();

async function load(id) {
  const text = await (await fetch(`maps/${id}.svg`)).text();
  const svg = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
  // The screens show the name themselves, in the player's language.
  svg.querySelector("title")?.remove();
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("map");
  svg.dataset.map = id;
  svg.dataset.realm = realmOf.get(id);
  const { width, height } = svg.viewBox.baseVal;
  svg.style.setProperty("--ratio", width / height);
  return svg;
}

/** A new copy of a map's drawing. Its colors come from maps.css. */
export async function drawing(id) {
  if (!drawings.has(id)) drawings.set(id, load(id));
  return document.importNode(await drawings.get(id), true);
}

/** Puts the drawing of a map into a box, or empties the box without an id. */
export async function showDrawing(box, id) {
  if (box.dataset.shows === String(id)) return;
  box.dataset.shows = id;
  const next = id ? [await drawing(id)] : [];
  // Another map may have been wanted while this one was loading.
  if (box.dataset.shows === String(id)) box.replaceChildren(...next);
}
