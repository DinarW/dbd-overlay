import { createDropdown } from "./dropdown.js";
import { createDuelTab } from "./duel-tab.js";
import { texts, timerName } from "./i18n.js";
import { createKeyButtons } from "./keys.js";
import { createKillers } from "./killers.js";
import { realms, showDrawing, takeOwnPictures } from "./maps.js";
import { createOwnPicture } from "./own-picture.js";
import { createPagesTab } from "./pages-tab.js";
import { createPicker } from "./picker.js";
import { createPresets } from "./presets.js";
import { showSlider } from "./slider.js";
import { createStreaksTab } from "./streaks-tab.js";
import { createTimerList, timerKey } from "./timer-list.js";
import { createTimerScreen } from "./timer-screen.js";
import { createUpdates } from "./updates.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => document.querySelectorAll(selector);

/** What the app told last. */
let state = await invoke("get_state");
let { settings, settings_open, map, pictures, timer_places, cannot_read, settings_key_taken } = state;
let error = settings_key_taken ? "key_taken" : null;
/** Whether the drawer is only out of the way. Then it comes back with the same tab. */
let comesBack = false;

// Choosing the current map again clears it.
const picker = createPicker(realms, (id) => invoke("choose_map", { map: id === map ? null : id }));
const ownPicture = createOwnPicture((reason) => {
  error = reason;
  render();
});
const timers = createTimerList($("#timer-list"), $("#more-timers"), (timers) => change({ timers }));
const timerScreen = createTimerScreen(
  $("#timer-screen"),
  (index, place) => change({ timers: settings.timers.with(index, { ...settings.timers[index], place }) }),
  timers.open,
);
const killers = createKillers((values) => change(values));
const presets = createPresets(realms, (reshade) => change({ reshade }));
const streaksTab = createStreaksTab({
  change: (widgets) => change({ widgets }),
  async correct(wanted) {
    try {
      await invoke("change_streaks", { change: wanted });
      error = null;
    } catch (reason) {
      error = reason;
    }
    render();
  },
});
const duelTab = createDuelTab({
  change,
  correct: (wanted) => invoke("change_duel", { change: wanted }),
});
const pagesTab = createPagesTab({
  change: (pages) => change({ pages }),
  reload: (page) => invoke("reload_page", { page }),
  signIn: (page) => invoke("sign_in", { page }),
  signOut: () => invoke("sign_out"),
});
const updates = createUpdates(state.version, () => invoke("open_release"));
const keys = createKeyButtons({
  save: (name, key) => {
    const index = settings.timers.findIndex((_, place) => timerKey(place) === name);
    if (index < 0) return change({ [name]: key });
    return change({ timers: settings.timers.with(index, { ...settings.timers[index], key }) });
  },
  pause: (active) => invoke("choosing_key", { active }),
});
const LANGUAGES = [
  ["en", "English"],
  ["de", "Deutsch"],
  ["ru", "Русский"],
  ["pt", "Português (Brasil)"],
  ["es", "Español"],
  ["pl", "Polski"],
];
const language = createDropdown($("#language"), "language-label", LANGUAGES, (value) =>
  change({ language: value }),
);

for (const position of Object.keys(texts("en").positions)) {
  const input = document.createElement("input");
  Object.assign(input, { type: "radio", name: "position", value: position });
  $("#position").append(input);
}

// The small screens have the shape of the real one.
const screens = $$(".screen");
for (const screen of screens) {
  screen.style.setProperty("--screen", window.screen.width / window.screen.height);
}

const tabs = [...$$("[role=tab]")];

/** Shows one tab. The others can't be reached with the keyboard then. */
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
  takeOwnPictures(pictures);
  picker.render(map);
  ownPicture.render(map, map in pictures, t);
  $("#map-name").textContent = current?.name[settings.language] ?? t.noMap;
  $("#map-note").textContent =
    settings.read_screen && cannot_read
      ? t.notes.cannotRead
      : (current?.realm.name[settings.language] ?? (settings.read_screen ? t.notes.waiting : t.notes.off));
  $("#map-picture").hidden = !current;
  for (const box of $$("#map-picture, .small-map")) showDrawing(box, current?.id ?? null);
}

/** What each key button is for. */
function keyActions(t) {
  const actions = {
    map_key: { label: t.mapKey, chord: settings.map_key },
    settings_key: { label: t.settingsKey, chord: settings.settings_key },
    crosshair_key: { label: t.crosshairKey, chord: settings.crosshair_key },
    won_key: { label: t.won, chord: settings.won_key },
    lost_key: { label: t.lost, chord: settings.lost_key },
    duel_clock_key: { label: t.duelClock, chord: settings.duel_clock_key },
    duel_back_key: { label: t.duelBack, chord: settings.duel_back_key },
    duel_swap_key: { label: t.duelSwap, chord: settings.duel_swap_key },
  };
  settings.timers.forEach((timer, index) => {
    actions[timerKey(index)] = { label: timerName(timer, t), chord: timer.key };
  });
  return actions;
}

function render() {
  const t = texts(settings.language);
  translate(t);
  renderMap(t);
  timers.render(settings, t);
  timerScreen.render(settings, timer_places, t);
  $("#timers-look").hidden = settings.timers.length === 0;
  killers.render(settings, t);
  streaksTab.render(settings, state);
  duelTab.render(settings, state);
  pagesTab.render(settings, state);
  keys.render(keyActions(t), t);
  language.show(settings.language);
  presets.render(settings, state.reshade, t);
  updates.render(t);
  $("#read-screen").checked = settings.read_screen;
  $("#only-in-game").checked = settings.only_in_game;
  $("#show-name").checked = settings.show_name;
  $("#timer-seconds").checked = settings.timer_seconds;
  for (const name of ["opacity", "size"]) {
    showSlider($(`#${name}`), settings[name]);
    for (const screen of screens) screen.style.setProperty(`--${name}`, settings[name] / 100);
  }
  for (const screen of screens) screen.dataset.place = settings.position;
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
    if (keys.press(event) || event.key !== "Escape" || $(".dropdown.open")) return;
    event.preventDefault();
    const searching = !$("#map-pane").inert && picker.clearSearch();
    const choosing = !$("#streaks-pane").inert && streaksTab.closePicker();
    if (!searching && !choosing) invoke("close_settings");
  },
  true,
);
document.addEventListener("paste", (event) => {
  if ($("#map-pane").inert) return;
  if (ownPicture.paste(event.clipboardData.files)) event.preventDefault();
});
document.addEventListener("contextmenu", (event) => event.preventDefault());

for (const tab of tabs) tab.addEventListener("click", () => openTab(tab));
$("#tabs").addEventListener("keydown", (event) => {
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  const step = event.key === "ArrowLeft" ? -1 : 1;
  const next = tabs.at((tabs.indexOf(event.target) + step) % tabs.length);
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
$("#timer-seconds").addEventListener("change", (event) => change({ timer_seconds: event.target.checked }));
$("#read-screen").addEventListener("change", (event) => change({ read_screen: event.target.checked }));
$("#close").addEventListener("click", () => invoke("close_settings"));
$("#quit").addEventListener("click", () => invoke("quit"));

/** Slides the drawer in or out. The app hides the window once it is out. */
function slide() {
  if (document.body.classList.contains("open") === settings_open) return;
  if (settings_open && !comesBack) {
    openTab(tabs[0]);
    picker.clearSearch();
    picker.reveal(map);
  }
  // Makes sure there is a closed drawer to start the animation from.
  if (settings_open) $("main").getBoundingClientRect();
  document.body.classList.toggle("open", settings_open);
}

await listen("state", ({ payload }) => {
  const before = map;
  state = payload;
  ({ settings_open, map, pictures, timer_places, cannot_read } = payload);
  render();
  slide();
  comesBack = payload.signing_in;
  if (map !== before) picker.reveal(map);
});
openTab(tabs[0]);
render();
slide();
