import { chordText, texts } from "./i18n.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => document.querySelectorAll(selector);
const realms = await (await fetch("maps.json")).json();

let { settings, settings_open, map, cannot_read, settings_key_taken } = await invoke("get_state");
let error = settings_key_taken ? "key_taken" : null;
/** The key setting waiting for a key press: "map_key", "settings_key" or null. */
let waiting = null;

for (const position of Object.keys(texts("en").positions)) {
  const input = document.createElement("input");
  Object.assign(input, { type: "radio", name: "position", value: position });
  $("#position").append(input);
}

const realmChoices = realms.map(({ id, name, maps }, index) => {
  const row = document.createElement("label");
  row.className = "realm";
  const input = document.createElement("input");
  Object.assign(input, { type: "radio", name: "realm", value: id });
  input.addEventListener("change", () => openRealm(index));
  const label = document.createElement("span");
  const count = document.createElement("small");
  count.textContent = maps.length > 1 ? maps.length : "";
  row.append(input, label, count);
  return { name, row, input, label };
});
$("#realms").append(...realmChoices.map(({ row }) => row));

const tiles = realms.flatMap((realm, realmIndex) =>
  realm.maps.map(({ id, name }) => {
    const button = document.createElement("button");
    Object.assign(button, { type: "button", className: "tile" });
    const image = new Image();
    Object.assign(image, { alt: "", draggable: false, loading: "lazy" });
    image.src = `maps/${id}-thumb.webp`;
    const label = document.createElement("span");
    button.append(image, label);
    // Choosing the current map again clears it.
    button.addEventListener("click", () => invoke("choose_map", { map: id === map ? null : id }));
    const words = [...Object.values(name), ...Object.values(realm.name)].join(" ").toLowerCase();
    return { id, name, realm, realmIndex, button, label, words };
  }),
);
$("#tiles").append(...tiles.map((tile) => tile.button));

/** The realm whose maps are shown while there is no search. */
let openedRealm = 0;

/** Shows the maps that match the search, or else those of the opened realm. */
function showTiles() {
  const text = $("#find").value.trim().toLowerCase();
  const shown = tiles.filter(({ words, realmIndex }) =>
    text ? words.includes(text) : realmIndex === openedRealm,
  );
  for (const tile of tiles) {
    const place = shown.indexOf(tile);
    tile.button.hidden = place < 0;
    tile.button.classList.toggle("alone", shown.length === 1);
    tile.button.style.setProperty("--n", Math.min(place, 8));
  }
  realmChoices.forEach(({ row, input }, index) => {
    // Without a checked realm, any of them can be clicked to leave the search.
    input.checked = !text && index === openedRealm;
    row.classList.toggle("no-match", !shown.some(({ realmIndex }) => realmIndex === index) && !!text);
  });
  $("#realms").classList.toggle("searching", !!text);
  $("#realms").style.setProperty("--realm", openedRealm);
  $("#none-found").hidden = shown.length > 0;
}

/** Opens a realm and ends the search. */
function openRealm(index) {
  $("#tiles").style.setProperty("--from", index < openedRealm ? "-18px" : "18px");
  openedRealm = index;
  $("#find").value = "";
  $("#tiles").scrollTop = 0;
  showTiles();
  realmChoices[index].row.scrollIntoView({ block: "nearest" });
}

/** Opens the realm of a map and scrolls to the map if it isn't in view. */
function reveal(id) {
  const tile = tiles.find((tile) => tile.id === id);
  if (!tile) return;
  if (tile.realmIndex !== openedRealm || $("#find").value) openRealm(tile.realmIndex);
  tile.button.scrollIntoView({ block: "nearest" });
}

let shownLanguage = null;

function render() {
  const t = texts(settings.language);
  if (shownLanguage !== settings.language) {
    shownLanguage = settings.language;
    document.documentElement.lang = settings.language;
    for (const node of $$("[data-text]")) node.textContent = t[node.dataset.text];
    for (const node of $$("[data-label]")) node.setAttribute("aria-label", t[node.dataset.label]);
    for (const node of $$("#position input")) {
      node.title = t.positions[node.value];
      node.setAttribute("aria-label", t.positions[node.value]);
    }
    for (const { name, label } of realmChoices) label.textContent = name[settings.language];
    for (const { name, realm, button, label } of tiles) {
      label.textContent = name[settings.language];
      button.title = realm.name[settings.language];
    }
    $("#find").placeholder = t.find;
    $("#find").setAttribute("aria-label", t.find);
  }
  for (const { id, button } of tiles) button.setAttribute("aria-pressed", id === map);
  const current = tiles.find((tile) => tile.id === map);
  realmChoices.forEach(({ row }, index) =>
    row.classList.toggle("current-map", index === current?.realmIndex),
  );
  $("#map-name").textContent = current?.name[settings.language] ?? t.noMap;
  $("#read-screen").checked = settings.read_screen;
  $("#map-note").textContent =
    settings.read_screen && cannot_read
      ? t.notes.cannotRead
      : (current?.realm.name[settings.language] ?? (settings.read_screen ? t.notes.waiting : t.notes.off));
  for (const button of $$(".key")) {
    const key = button.dataset.key;
    button.classList.toggle("waiting", key === waiting);
    button.textContent = key === waiting ? t.pressKey : chordText(settings[key], t);
    const label = key === "map_key" ? t.mapKey : t.settingsKey;
    button.setAttribute("aria-label", `${label}: ${button.textContent}`);
  }
  $("#only-in-game").checked = settings.only_in_game;
  $("#show-name").checked = settings.show_name;
  for (const name of ["opacity", "size"]) {
    const slider = $(`#${name}`);
    slider.value = settings[name];
    const done = (settings[name] - slider.min) / (slider.max - slider.min);
    // The middle of the handle stops 10px before each end.
    slider.style.setProperty("--value", `calc(10px + ${done} * (100% - 20px))`);
    $(`output[for=${name}]`).textContent = `${settings[name]} %`;
  }
  $(`#position input[value=${settings.position}]`).checked = true;
  $(`#language input[value=${settings.language}]`).checked = true;
  $(`#auto-open input[value=${settings.auto_open}]`).checked = true;
  for (const input of $$("#auto-open input")) input.disabled = !settings.read_screen;
  $("#error").hidden = !error;
  $("#error").textContent = error ? t.errors[error] : "";
}

/** Saves one change at a time, so quick slider moves can't arrive out of order. */
let saving = Promise.resolve();
let saved = settings;
let pending = 0;
function change(values) {
  settings = { ...settings, ...values };
  render();
  const wanted = settings;
  pending += 1;
  saving = saving.then(async () => {
    pending -= 1;
    // A newer change already includes this one.
    if (pending > 0) return;
    try {
      await invoke("save_settings", { settings: wanted });
      error = null;
      saved = wanted;
    } catch (reason) {
      error = reason;
      if (reason === "could_not_save") saved = wanted;
      else settings = saved;
    }
    render();
  });
  return saving;
}

async function waitForKey(key) {
  if (waiting === key) return;
  waiting = key;
  render();
  await invoke("choosing_key", { active: true });
}

async function stopWaiting() {
  if (!waiting) return;
  waiting = null;
  render();
  await invoke("choosing_key", { active: false });
}

/** What to print on the button. Russian letters fall back to the Latin key name. */
function labelFor(event) {
  if (/^[\x21-\x7e]$/.test(event.key) && !event.shiftKey) return event.key.toUpperCase();
  if (/^Key[A-Z]$/.test(event.code)) {
    return /^[a-z]$/i.test(event.key) ? event.key.toUpperCase() : event.code.slice(3);
  }
  return event.code
    .replace(/^Digit/, "")
    .replace(/^Numpad/, "Num ")
    .replace(/^Arrow/, "");
}

const MODIFIER = /^(Control|Shift|Alt|Meta)/;

window.addEventListener(
  "keydown",
  async (event) => {
    if (!waiting) {
      if (event.key !== "Escape") return;
      if ($("#find").value) {
        event.preventDefault();
        $("#find").value = "";
        showTiles();
      } else {
        invoke("close_settings");
      }
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return stopWaiting();
    if (event.repeat || MODIFIER.test(event.code)) return;
    const { ctrlKey: ctrl, altKey: alt, shiftKey: shift, code } = event;
    const key = waiting;
    waiting = null;
    await change({ [key]: { code, label: labelFor(event), ctrl, alt, shift } });
    await invoke("choosing_key", { active: false });
  },
  true,
);

// Leaving the window while it waits would leave the settings key switched off.
window.addEventListener("blur", stopWaiting);
document.addEventListener("contextmenu", (event) => event.preventDefault());

$$(".key").forEach((button) => {
  button.addEventListener("click", () => waitForKey(button.dataset.key));
  // Space and Enter press a focused button when released.
  button.addEventListener("keyup", (event) => event.preventDefault());
});
$("#find").addEventListener("input", () => {
  $("#tiles").style.removeProperty("--from");
  $("#tiles").scrollTop = 0;
  showTiles();
  const first = realmChoices.find(({ row }) => $("#find").value && !row.classList.contains("no-match"));
  first?.row.scrollIntoView({ block: "nearest" });
});
for (const name of ["opacity", "size"]) {
  $(`#${name}`).addEventListener("input", (event) => change({ [name]: Number(event.target.value) }));
}
$("#position").addEventListener("change", (event) => change({ position: event.target.value }));
$("#language").addEventListener("change", (event) => change({ language: event.target.value }));
$("#auto-open").addEventListener("change", (event) => change({ auto_open: event.target.value }));
$("#only-in-game").addEventListener("change", (event) => change({ only_in_game: event.target.checked }));
$("#show-name").addEventListener("change", (event) => change({ show_name: event.target.checked }));
$("#read-screen").addEventListener("change", (event) => change({ read_screen: event.target.checked }));
$("#close").addEventListener("click", () => invoke("close_settings"));
$("#quit").addEventListener("click", () => invoke("quit"));

/** Slides the drawer in or out. The app hides the window once it is out. */
function slide() {
  if (document.body.classList.contains("open") === settings_open) return;
  if (settings_open) {
    $("#find").value = "";
    showTiles();
    reveal(map);
    // Makes sure there is a closed drawer to start the animation from.
    $("main").getBoundingClientRect();
  }
  document.body.classList.toggle("open", settings_open);
}

await listen("state", ({ payload }) => {
  const before = map;
  ({ settings_open, map, cannot_read } = payload);
  render();
  slide();
  if (map !== before) reveal(map);
});
render();
slide();
