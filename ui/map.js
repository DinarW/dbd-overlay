import { chordText, texts } from "./i18n.js";
import { drawing, lookOf, realms, showDrawing, takeOwnPictures } from "./maps.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (selector) => document.querySelector(selector);
const maps = new Map(realms.flatMap((realm) => realm.maps.map((map) => [map.id, { ...map, realm }])));

let wanted = null;

/** Crossfades to another map, or to nothing without an id. */
async function showPicture(id) {
  const look = lookOf(id);
  if (look === wanted) return;
  wanted = look;
  const next = id && (await drawing(id));
  // The player may have chosen another map while this one was loading.
  if (look !== wanted) return;
  for (const old of $("#picture").children) {
    old.classList.add("gone");
    setTimeout(() => old.remove(), 100);
  }
  if (next) {
    $("#picture").append(next);
    // The timers stand right beside it, and maps are not all equally high.
    invoke("map_drawn", { shape: Number(next.style.getPropertyValue("--ratio")) });
  }
  fitName();
}

/** Makes a long name smaller until it is no wider than the map. The smallest
    size is in the styles. */
function fitName() {
  const caption = $("figcaption");
  const map = $("#picture").lastElementChild;
  if (caption.hidden || !map) return;
  caption.style.setProperty("--fit", 1);
  const name = $("#name");
  const fit = map.clientWidth / (caption.offsetWidth + name.scrollWidth - name.clientWidth);
  if (fit < 1) caption.style.setProperty("--fit", fit * 0.99);
}
window.addEventListener("resize", fitName);

let closingRound = null;

/** Starts the line that gets shorter until the map closes by itself. */
function showClosing(closing) {
  const line = $("#closing");
  line.classList.toggle("on", !!closing);
  if (!closing || closing.round === closingRound) return;
  closingRound = closing.round;
  line.animate({ transform: ["scaleX(1)", "scaleX(0)"] }, { duration: closing.millis, fill: "forwards" });
}

function showNotice(map, settings, t) {
  const { language } = settings;
  $("#notice-picture").hidden = !map;
  showDrawing($("#notice-picture"), map?.id ?? null);
  $("#notice-label").textContent = map ? t.recognised : t.noMap;
  $("#notice-text").textContent = map ? map.name[language] : t.noMapHint;
  $("#notice-realm").textContent = map ? map.realm.name[language] : "";
  const key = chordText(map ? settings.map_key : settings.settings_key, t);
  $("kbd").textContent = key;
  $("kbd").classList.toggle("long", key.length > 3);
}

function render(state) {
  const { settings, settings_open, map: id, map_is_old, pictures, closing, show, unit, caption } = state;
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

  takeOwnPictures(pictures);
  showPicture(map?.id ?? null);
  // Nothing changes while it fades out, so the old text doesn't jump.
  if (show !== "nothing") {
    $("figcaption").hidden = !map || !(settings.show_name || map_is_old);
    $("#name").textContent = map?.name[settings.language] ?? "";
    $("#old").textContent = map_is_old ? t.oldMap : "";
    fitName();
    showClosing(closing);
    showNotice(map, settings, t);
  }
  // Without a map there is only the hint where to choose one. The settings say
  // it themselves, and there it would be between the timers.
  const instead = settings_open ? "nothing" : "notice";
  body.dataset.show = show === "map" && !map ? instead : show;
}

await listen("state", (event) => render(event.payload));
render(await invoke("get_state"));
