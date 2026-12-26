import { createDropdown } from "./dropdown.js";
import { texts } from "./i18n.js";
import { createKeyButtons } from "./keys.js";
import { realms, showDrawing } from "./maps.js";
import { createPicker } from "./picker.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => document.querySelectorAll(selector);

let { settings, settings_open, map, cannot_read, settings_key_taken } = await invoke("get_state");
let error = settings_key_taken ? "key_taken" : null;

// Choosing the current map again clears it.
const picker = createPicker(realms, (id) => invoke("choose_map", { map: id === map ? null : id }));
const keys = createKeyButtons($$(".key"), {
  save: (name, key) => change({ [name]: key }),
  pause: (active) => invoke("choosing_key", { active }),
});
const LANGUAGES = [
  ["en", "English"],
  ["de", "Deutsch"],
  ["ru", "Русский"],
];
const language = createDropdown($("#language"), "language-label", LANGUAGES, (value) =>
  change({ language: value }),
);

for (const position of Object.keys(texts("en").positions)) {
  const input = document.createElement("input");
  Object.assign(input, { type: "radio", name: "position", value: position });
  $("#position").append(input);
}

// The small screen has the shape of the real one.
$("#position").style.setProperty("--screen", window.screen.width / window.screen.height);

const tabs = [...$$("[role=tab]")];

/** Shows one tab. The other one can't be reached with the keyboard then. */
function openTab(opened) {
  language.close();
  for (const tab of tabs) {
    const open = tab === opened;
    tab.setAttribute("aria-selected", open);
    tab.tabIndex = open ? 0 : -1;
    $(`#${tab.getAttribute("aria-controls")}`).inert = !open;
  }
}

let shownLanguage = null;

function translate(t) {
  if (shownLanguage === settings.language) return;
  shownLanguage = settings.language;
  document.documentElement.lang = settings.language;
  for (const node of $$("[data-text]")) node.textContent = t[node.dataset.text];
  for (const node of $$("[data-label]")) node.setAttribute("aria-label", t[node.dataset.label]);
  for (const node of $$("#position input")) {
    node.title = t.positions[node.value];
    node.setAttribute("aria-label", t.positions[node.value]);
  }
  $("#find").placeholder = t.find;
  $("#find").setAttribute("aria-label", t.find);
  picker.translate(settings.language);
}

function renderMap(t) {
  const current = picker.find(map);
  picker.render(map);
  $("#map-name").textContent = current?.name[settings.language] ?? t.noMap;
  $("#map-note").textContent =
    settings.read_screen && cannot_read
      ? t.notes.cannotRead
      : (current?.realm.name[settings.language] ?? (settings.read_screen ? t.notes.waiting : t.notes.off));
  $("#map-picture").hidden = !current;
  for (const box of $$("#map-picture, #small-map")) showDrawing(box, current?.id ?? null);
}

function render() {
  const t = texts(settings.language);
  translate(t);
  renderMap(t);
  keys.render(settings, t);
  language.show(settings.language);
  $("#read-screen").checked = settings.read_screen;
  $("#only-in-game").checked = settings.only_in_game;
  $("#show-name").checked = settings.show_name;
  for (const name of ["opacity", "size"]) {
    const slider = $(`#${name}`);
    slider.value = settings[name];
    const done = (settings[name] - slider.min) / (slider.max - slider.min);
    // The middle of the handle stops 10px before each end.
    slider.style.setProperty("--value", `calc(10px + ${done} * (100% - 20px))`);
    $(`output[for=${name}]`).textContent = `${settings[name]} %`;
    $("#position").style.setProperty(`--${name}`, settings[name] / 100);
  }
  $("#position").dataset.place = settings.position;
  $(`#position input[value=${settings.position}]`).checked = true;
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

window.addEventListener(
  "keydown",
  (event) => {
    if (keys.press(event) || event.key !== "Escape" || language.isOpen()) return;
    event.preventDefault();
    const searching = !$("#map-pane").inert && picker.clearSearch();
    if (!searching) invoke("close_settings");
  },
  true,
);
document.addEventListener("contextmenu", (event) => event.preventDefault());

for (const tab of tabs) tab.addEventListener("click", () => openTab(tab));
$("#tabs").addEventListener("keydown", (event) => {
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  const next = tabs.find((tab) => tab !== event.target);
  openTab(next);
  next.focus();
});
for (const name of ["opacity", "size"]) {
  $(`#${name}`).addEventListener("input", (event) => change({ [name]: Number(event.target.value) }));
}
$("#position").addEventListener("change", (event) => change({ position: event.target.value }));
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
    openTab(tabs[0]);
    picker.clearSearch();
    picker.reveal(map);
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
  if (map !== before) picker.reveal(map);
});
openTab(tabs[0]);
render();
slide();
