// Puts the app's own screens over a drawn scene and plays them step by step.
import { drawing, realms } from "/ui/maps.js";
import { drawScene } from "./scene.js";

const $ = (selector) => document.querySelector(selector);
const stage = $("#stage");
const SCREEN = { width: 1700, height: 956 };

const timer = (effect, seconds) => ({
  effect,
  name: "",
  seconds,
  size: 100,
  opacity: 100,
  color: "violet",
  place: null,
  key: { code: "F2", label: "F2", ctrl: false, alt: false, shift: false },
});

const widget = (x, y) => ({ shown: false, look: "card", size: 100, opacity: 100, color: "violet", place: { x, y } });

const state = {
  settings: {
    map_key: { code: "KeyM", label: "M", ctrl: false, alt: false, shift: false },
    settings_key: { code: "F1", label: "F1", ctrl: false, alt: false, shift: true },
    crosshair_key: { code: "F3", label: "F3", ctrl: false, alt: false, shift: false },
    won_key: { code: "F6", label: "F6", ctrl: false, alt: false, shift: false },
    lost_key: { code: "F7", label: "F7", ctrl: false, alt: false, shift: false },
    widgets: { streak: widget(328, 12), score: widget(328, 122), run: widget(596, 12) },
    opacity: 60,
    size: 40,
    position: "top-right",
    show_name: false,
    language: "en",
    only_in_game: true,
    read_screen: true,
    auto_open: "briefly",
    timers: [timer("off_the_record", 40), timer("decisive_strike", 60)],
    timer_seconds: false,
    killer: "huntress",
    crosshairs: {},
  },
  settings_open: false,
  settings_key_taken: false,
  map: "mothers-dwelling",
  map_is_old: false,
  pictures: {},
  closing: null,
  cannot_read: false,
  show: "nothing",
  unit: 0.02,
  caption: 0,
  timers: [],
  timer_places: [],
  crosshair: null,
  widgets: [],
  widget_places: {},
  streaks: {
    playing: "solo",
    streaks: {},
    score: { won: 0, lost: 0 },
    run: { done: [], without: [], best: 0, lost: 0 },
  },
  can_undo: false,
};

/** The clock of the window with the timers, which `step` moves on. */
const clock = { now: 0, waiting: [] };

function moveClock(time) {
  clock.now += time;
  const due = clock.waiting.filter((wait) => wait.end <= clock.now);
  clock.waiting = clock.waiting.filter((wait) => wait.end > clock.now);
  for (const { run } of due) run();
}

/** Prepares a screen before its code runs. readme_pictures.py calls this. */
window.enter = (page) => {
  page.__TAURI__ = window.app;
  if (!page.location.pathname.endsWith("/timers.html")) return;
  page.performance.now = () => clock.now;
  page.setTimeout = (run, time) => clock.waiting.push({ run, end: clock.now + time });
};

/** Stands in for the app. */
const listeners = [];
window.app = {
  core: {
    invoke: async (command, args) => {
      if (command === "get_state") return structuredClone(state);
      if (command === "save_settings") set({ settings: args.settings });
    },
  },
  event: { listen: async (name, listener) => name === "state" && listeners.push(listener) },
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
  // As in timers.rs, all in percent of the screen height.
  const percent = SCREEN.height / 100;
  const [timerWidth, timerHeight] = [10.8, 10.8];
  const size = { width: 4 * timerWidth + 2, height: timerHeight + 2 };
  Object.assign(timersWindow.style, {
    width: `${size.width * percent}px`,
    height: `${size.height * percent}px`,
    left: `${SCREEN.width - (size.width + 1) * percent}px`,
    top: `${height - percent}px`,
  });
  const fromRight = (index) => (state.settings.timers.length - index) * timerWidth;
  for (const timer of state.timers) {
    timer.x = 1 - (1 + fromRight(timer.timer)) / size.width;
    timer.y = 1 / size.height;
    timer.unit = 1 / size.height;
  }
  state.timer_places = state.settings.timers.map((_, index) => ({
    x: ((SCREEN.width / percent - 2 - fromRight(index)) / (SCREEN.width / percent - timerWidth)) * 1000,
    y: (height / (SCREEN.height - timerHeight * percent)) * 1000,
  }));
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
const timersWindow = openWindow("timers");
const drawer = openWindow("settings");
Object.assign(drawer.style, { width: "500px", height: `${SCREEN.height}px`, left: 0, top: 0 });
placeMap();

drawScene($("canvas"));
for (const { id } of realms.flatMap((realm) => realm.maps)) $("#maps").append(await drawing(id));

/** Lets promises and events between the screens finish. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 60));

const seen = new Set();

/** Moves every running animation on by some milliseconds. Returns whether there
    was any, apart from the line that shows how long the map stays. */
function step(time) {
  const pages = [document, ...[...document.querySelectorAll("iframe")].map((frame) => frame.contentDocument)];
  const running = pages.flatMap((page) => page.getAnimations()).filter((a) => a.playState !== "finished");
  // A very long step only finishes movements. For the timers it is a short one.
  moveClock(time > 1000 ? 20 : time);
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
  return running.some((animation) => !animation.effect.target.matches("#closing"));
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

/** All timers of the settings, started now. */
const startTimers = () =>
  state.settings.timers.map((timer, index) => {
    rounds += 1;
    return { ...timer, timer: index, round: rounds, millis: timer.seconds * 1000, over: false };
  });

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
      caption("Time perks after an unhook", "F2");
      set({ timers: startTimers() });
    },
    hold: 2600,
    every: 200,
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
      drawer.contentDocument.querySelector("#map-settings").open = true;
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
      set({ settings_open: false, show: "nothing", timers: [] });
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

/** Four tabs of the settings beside each other. */
window.showSettings = async () => {
  stage.classList.add("tabs");
  mapWindow.remove();
  timersWindow.remove();
  // The screens read the settings when they open.
  const { widgets } = state.settings;
  for (const widget of Object.values(widgets)) widget.shown = true;
  const others = ["timers-tab", "crosshair-tab", "streaks-tab"];
  const drawers = [drawer, ...others.map(() => openWindow("settings"))];
  await Promise.all(
    drawers.slice(1).map((frame) => new Promise((resolve) => frame.addEventListener("load", resolve))),
  );
  await settle();
  drawers.forEach((frame, index) => {
    const left = `${50 + index * 530}px`;
    Object.assign(frame.style, { width: "500px", height: `${SCREEN.height}px`, left, top: "30px" });
  });
  set({
    settings_open: true,
    streaks: {
      playing: "solo",
      streaks: { solo: { now: 7, best: 12, goal: 20 } },
      score: { won: 14, lost: 3 },
      run: { done: ["trapper", "nurse", "huntress"], without: [], best: 9, lost: 4 },
    },
    widget_places: Object.fromEntries(Object.entries(widgets).map(([kind, { place }]) => [kind, place])),
    can_undo: true,
  });
  await settle();
  others.forEach((tab, index) => openTab(drawers[index + 1], tab));
  await settle();
};

await document.fonts.ready;
await settle();
document.body.dataset.ready = "";
