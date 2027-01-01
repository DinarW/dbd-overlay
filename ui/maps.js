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

/** The maps with a picture of the player. See `View` in overlay.rs. */
let own = {};

export function takeOwnPictures(pictures) {
  own = pictures;
}

/** Differs whenever a map has to be drawn again. */
export const lookOf = (id) => `${id} ${own[id] ?? "built-in"}`;

async function ownPicture(id) {
  const image = new Image();
  image.className = "map own";
  image.alt = "";
  image.draggable = false;
  image.src = `${window.__TAURI__.core.convertFileSrc(id, "picture")}?${own[id]}`;
  await image.decode();
  image.style.setProperty("--ratio", image.naturalWidth / image.naturalHeight);
  return image;
}

/** The player's own picture of a map, or else a new copy of the drawing. The
    drawing's colors come from maps.css. */
export async function drawing(id) {
  if (id in own) {
    try {
      return await ownPicture(id);
    } catch {
      // The file is damaged or gone.
    }
  }
  if (!drawings.has(id)) drawings.set(id, load(id));
  return document.importNode(await drawings.get(id), true);
}

/** Puts the drawing of a map into a box, or empties the box without an id. */
export async function showDrawing(box, id) {
  const look = lookOf(id);
  if (box.dataset.shows === look) return;
  box.dataset.shows = look;
  const next = id ? [await drawing(id)] : [];
  // Another map may have been wanted while this one was loading.
  if (box.dataset.shows === look) box.replaceChildren(...next);
}
