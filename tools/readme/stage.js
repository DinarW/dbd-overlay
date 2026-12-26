// Puts the app's own screens over a drawn scene and plays them step by step.
import { drawing, realms } from "/ui/maps.js";
import { drawScene } from "./scene.js";

const $ = (selector) => document.querySelector(selector);
const stage = $("#stage");
const SCREEN = { width: 1700, height: 956 };

const state = {
  settings: {
    map_key: { code: "KeyM", label: "M", ctrl: false, alt: false, shift: false },
    settings_key: { code: "F1", label: "F1", ctrl: false, alt: false, shift: true },
    opacity: 60,
    size: 40,
    position: "top-right",
    show_name: false,
    language: "en",
    only_in_game: true,
    read_screen: true,
    auto_open: "briefly",
  },
  settings_open: false,
  settings_key_taken: false,
  map: "mothers-dwelling",
  map_is_old: false,
  closing: null,
  cannot_read: false,
  show: "nothing",
  unit: 0.02,
  caption: 0,
};

/** Stands in for the app. pictures.py hands it to the screens. */
const listeners = [];
window.app = {
  core: {
    invoke: async (command, args) => {
      if (command === "get_state") return structuredClone(state);
      if (command === "save_settings") set({ settings: args.settings });
    },
  },
  event: { listen: async (_, listener) => listeners.push(listener) },
};

/** The map's window at the top right, as in place_map in layout.rs. */
function placeMap() {
  const margin = SCREEN.height * 0.02;
  const map = SCREEN.height * (state.settings.size / 100);
  const width = Math.max(map / 1.1, SCREEN.height * 0.36) + 2 * margin;
  const height = map + 2 * margin;
  state.unit = SCREEN.height / 100 / height;
  Object.assign(mapWindow.style, {
    width: `${width}px`,
    height: `${height}px`,
    left: `${SCREEN.width - width}px`,
    top: 0,
  });
}

function set(changes) {
  Object.assign(state, changes);
  placeMap();
  for (const listener of listeners) listener({ payload: structuredClone(state) });
}

function openWindow(page) {
  const frame = document.createElement("iframe");
  frame.src = `/ui/${page}.html`;
  $("#title").after(frame);
  return frame;
}

const mapWindow = openWindow("map");
const drawer = openWindow("settings");
Object.assign(drawer.style, { width: "500px", height: `${SCREEN.height}px`, left: 0, top: 0 });
placeMap();

drawScene($("canvas"));
for (const { id } of realms.flatMap((realm) => realm.maps)) $("#maps").append(await drawing(id));

/** Lets promises and events between the screens finish. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 60));

const seen = new Set();

/** Moves every running animation on by some milliseconds. Returns whether there
    was any, apart from the line that shows when the map closes. */
function step(time) {
  const pages = [document, ...[...document.querySelectorAll("iframe")].map((frame) => frame.contentDocument)];
  const running = pages.flatMap((page) => page.getAnimations()).filter((a) => a.playState !== "finished");
  for (const animation of running) {
    if (!seen.has(animation)) {
      seen.add(animation);
      animation.pause();
      animation.currentTime = 0;
    }
    const next = animation.currentTime + time;
    if (next >= animation.effect.getComputedTiming().endTime) animation.finish();
    else animation.currentTime = next;
  }
  return running.some((animation) => animation.effect.target.id !== "closing");
}

function caption(text, key = "") {
  $("#caption kbd").textContent = key;
  $("#caption span").textContent = text;
}

/** Moves a slider in the settings, as a player would. */
function slide(name, value) {
  const slider = drawer.contentDocument.getElementById(name);
  slider.value = value;
  slider.dispatchEvent(new Event("input"));
}

const openTab = (page, tab) => page.contentDocument.getElementById(tab).click();

/** One slider from one value to another, in pictures of 40 ms. */
const slider = (name, from, to, count) =>
  Array.from({ length: count }, (_, index) => ({
    run: () => slide(name, Math.round(from + ((to - from) * (index + 1)) / count)),
    hold: 40,
  }));

let rounds = 0;

const title = (shown) => stage.toggleAttribute("data-title", shown);

/** The animation: what happens, and how long it stays afterwards. With `every`,
    a new picture is taken in between, for the line that shows when the map closes. */
const story = [
  {
    run: () => {
      title(true);
      caption("The map opens by itself");
      rounds += 1;
      set({ show: "map", closing: { round: rounds, millis: 10000 } });
    },
    hold: 2400,
    every: 200,
  },
  {
    run: () => {
      title(false);
      caption("Hide the map", "M");
      set({ show: "nothing", closing: null });
    },
    hold: 1300,
  },
  {
    run: () => {
      caption("Show it again", "M");
      set({ show: "map" });
    },
    hold: 1500,
  },
  {
    run: () => {
      caption("Open the settings", "Shift + F1");
      set({ settings_open: true });
    },
    hold: 1500,
  },
  {
    run: () => {
      caption("Make it yours");
      openTab(drawer, "more-tab");
    },
    hold: 700,
  },
  ...slider("size", 40, 58, 18),
  { run: () => {}, hold: 400 },
  ...slider("opacity", 60, 95, 7),
  { run: () => {}, hold: 1600 },
  {
    run: () => {
      caption("");
      set({ settings_open: false, show: "nothing" });
    },
    hold: 300,
  },
  {
    run: () => {
      slide("size", 40);
      slide("opacity", 60);
      title(true);
      caption("A match starts");
    },
    hold: 1300,
  },
];

window.film = {
  length: story.length,
  play: async (index) => {
    story[index].run();
    await settle();
    step(0);
    return story[index];
  },
  step,
};

/** Both tabs of the settings beside each other. */
window.showSettings = async () => {
  stage.classList.add("tabs");
  mapWindow.remove();
  const second = openWindow("settings");
  await new Promise((resolve) => second.addEventListener("load", resolve));
  await settle();
  Object.assign(drawer.style, { left: "50px", top: "30px" });
  Object.assign(second.style, { width: "500px", height: `${SCREEN.height}px`, left: "580px", top: "30px" });
  set({ settings_open: true });
  await settle();
  openTab(second, "more-tab");
  await settle();
};

await document.fonts.ready;
await settle();
document.body.dataset.ready = "";
