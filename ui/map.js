import { chordText, texts } from "./i18n.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (selector) => document.querySelector(selector);
const realms = await (await fetch("maps.json")).json();
const maps = new Map(realms.flatMap((realm) => realm.maps).map((map) => [map.id, map]));

async function load(id, layer) {
  const image = new Image();
  image.alt = "";
  image.className = layer;
  image.src = `maps/${id}-${layer}.webp`;
  await image.decode();
  return image;
}

/** The map's two layers. */
async function layers(id) {
  const box = document.createElement("div");
  box.className = "layers";
  box.dataset.map = id;
  const images = await Promise.all([load(id, "floor"), load(id, "marks")]);
  box.style.setProperty("--ratio", images[0].naturalWidth / images[0].naturalHeight);
  box.append(...images);
  return box;
}

let wanted = null;

/** Crossfades to another map, or to nothing without an id. */
async function showPicture(id) {
  if (id === wanted) return;
  wanted = id;
  const next = id && (await layers(id));
  // The player may have chosen another map while this one was loading.
  if (id !== wanted) return;
  for (const old of $("#picture").children) {
    old.classList.add("gone");
    setTimeout(() => old.remove(), 200);
  }
  if (next) $("#picture").append(next);
  fitName();
}

/** Makes a long name smaller until it is no wider than the map. The smallest
    size is in the styles. */
function fitName() {
  const caption = $("figcaption");
  const map = $("#picture").lastElementChild;
  if (caption.hidden || !map) return;
  caption.style.setProperty("--fit", 1);
  const fit = map.clientWidth / caption.scrollWidth;
  if (fit < 1) caption.style.setProperty("--fit", fit * 0.99);
}
window.addEventListener("resize", fitName);

function render({ settings, map: id, map_is_old, show, unit, caption }) {
  const t = texts(settings.language);
  const map = maps.get(id);
  document.documentElement.lang = settings.language;
  const { body } = document;
  body.style.setProperty("--unit", unit);
  body.style.setProperty("--caption", caption);
  body.style.setProperty("--opacity", settings.opacity / 100);
  const parts = settings.position.split("-");
  body.dataset.x = parts.find((part) => part === "left" || part === "right") ?? "middle";
  body.dataset.y = parts.find((part) => part === "top" || part === "bottom") ?? "middle";

  showPicture(map?.id ?? null);
  // Nothing changes while it fades out, so the old text doesn't jump.
  if (show !== "nothing") {
    $("figcaption").hidden = !settings.show_name;
    $("figcaption").textContent = map?.name[settings.language] ?? "";
    fitName();
    $("#old").hidden = !(map && map_is_old);
    $("#old").textContent = t.oldMap;
    $("#notice-label").textContent = map ? t.recognised : t.noMap;
    $("#notice-text").textContent = map ? map.name[settings.language] : t.noMapHint;
    $("kbd").textContent = chordText(map ? settings.map_key : settings.settings_key, t);
  }
  // Without a map there is only the hint where to choose one.
  body.dataset.show = show === "map" && !map ? "notice" : show;
}

await listen("state", (event) => render(event.payload));
render(await invoke("get_state"));
