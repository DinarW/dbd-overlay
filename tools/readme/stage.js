// Puts the app's own screens over a drawn scene and plays them step by step.
import { drawing, realms } from "/ui/maps.js";
import { drawCards } from "./cards.js";
import { drawScene } from "./scene.js";

const $ = (selector) => document.querySelector(selector);
const stage = $("#stage");
const SCREEN = { width: 1700, height: 812 };
/** Of the map in the story, which is square. */
const RATIO = 1;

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

const widget = (x, y, look) => ({
  ...{ shown: false, look, size: 100, opacity: 100, color: "violet", place: { x, y } },
  ...{ heading: "", portrait: true, best: true, third: "goal", ground: true, motion: "matches" },
});

/** The streak of the Huntress before and after the match. */
const streaks = (now) => ({
  playing: "huntress",
  streaks: { huntress: { now, best: Math.max(now, 12), goal: 20 } },
  score: { won: 14, lost: 3 },
  without: [],
});

const state = {
  settings: {
    map_key: { code: "KeyM", label: "M", ctrl: false, alt: false, shift: false },
    settings_key: { code: "F1", label: "F1", ctrl: false, alt: false, shift: true },
    crosshair_key: { code: "F3", label: "F3", ctrl: false, alt: false, shift: false },
    won_key: { code: "F6", label: "F6", ctrl: false, alt: false, shift: false },
    lost_key: { code: "F7", label: "F7", ctrl: false, alt: false, shift: false },
    duel_clock_key: { code: "F4", label: "F4", ctrl: false, alt: false, shift: false },
    duel_back_key: { code: "F5", label: "F5", ctrl: false, alt: false, shift: false },
    duel_swap_key: { code: "F8", label: "F8", ctrl: false, alt: false, shift: false },
    widgets: {
      streak: widget(345, 12, "ring"),
      score: widget(596, 12, "edge"),
      duel: widget(500, 12, "strip"),
    },
    duel: { names: ["", ""], first_to: 0 },
    pages: [],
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
    match_reminder: true,
    other_killers: true,
    streak_by_killer: true,
    crosshair_by_killer: true,
    killer: "huntress",
    crosshairs: {},
  },
  version: "1.0.0",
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
  streaks: streaks(12),
  can_undo: false,
  pages: [],
  duel: { runner: 0, clock: null, chases: [null, null], points: [0, 0], round: 1, winner: null },
};

/** The clock of the windows over the game, which `step` moves on. */
const clock = { now: 0, waiting: [], last: 0 };

function moveClock(time) {
  clock.now += time;
  const due = clock.waiting.filter((wait) => wait.end <= clock.now);
  clock.waiting = clock.waiting.filter((wait) => wait.end > clock.now);
  for (const { run } of due) run();
}

/** Prepares a screen before its code runs. readme_pictures.py calls this. */
window.enter = (page) => {
  const shown = window.standIns.get(page.location.href);
  page.__TAURI__ = shown ? standIn(shown) : window.app;
  if (shown) return;
  if (!/\/(timers|crosshair|widgets)\.html$/.test(page.location.pathname)) return;
  page.performance.now = () => clock.now;
  page.setTimeout = (run, time) => {
    clock.last -= 1;
    clock.waiting.push({ id: clock.last, run, end: clock.now + time });
    return clock.last;
  };
  page.clearTimeout = (id) => {
    clock.waiting = clock.waiting.filter((wait) => wait.id !== id);
  };
};

/** What the windows on the cards show, by their address. They never change. */
window.standIns = new Map();

const standIn = (state) => ({
  core: { invoke: async () => state },
  event: { listen: async () => {} },
});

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
  const width = SCREEN.height * 0.76;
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
  const below = margin + map / 1.1 / RATIO + percent;
  const [timerWidth, timerHeight] = [10.8, 10.8];
  const size = { width: 4 * timerWidth + 2, height: timerHeight + 2 };
  Object.assign(timersWindow.style, {
    width: `${size.width * percent}px`,
    height: `${size.height * percent}px`,
    left: `${SCREEN.width - (size.width + 1) * percent}px`,
    top: `${below - percent}px`,
  });
  const fromRight = (index) => (state.settings.timers.length - index) * timerWidth;
  for (const timer of state.timers) {
    timer.x = 1 - (1 + fromRight(timer.timer)) / size.width;
    timer.y = 1 / size.height;
    timer.unit = 1 / size.height;
  }
  state.timer_places = state.settings.timers.map((_, index) => ({
    x: ((SCREEN.width / percent - 2 - fromRight(index)) / (SCREEN.width / percent - timerWidth)) * 1000,
    y: (below / (SCREEN.height - timerHeight * percent)) * 1000,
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
const crosshairWindow = openWindow("crosshair");
const widgetsWindow = openWindow("widgets");
/** Larger than at first in the app, because the picture is shown smaller. The places
    where the hatchet lands stay true. */
const CROSSHAIR = { window: 320, size: 220, unit: (2.2 * SCREEN.height) / 100 };
Object.assign(crosshairWindow.style, {
  width: `${CROSSHAIR.window}px`,
  height: `${CROSSHAIR.window}px`,
  left: `${(SCREEN.width - CROSSHAIR.window) / 2}px`,
  top: `${(SCREEN.height - CROSSHAIR.window) / 2}px`,
});
Object.assign(widgetsWindow.style, { width: "100%", height: "100%", left: 0, top: 0 });
const settingsWindow = openWindow("settings");
settingsWindow.className = "settings";
placeMap();

drawScene($("#stage canvas"));
await drawCards($("#stage canvas"));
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

const openTab = (page, tab) => page.contentDocument.getElementById(tab).click();

let rounds = 0;

/** All timers of the settings, started now. */
const startTimers = () =>
  state.settings.timers.map((timer, index) => {
    rounds += 1;
    return { ...timer, timer: index, round: rounds, millis: timer.seconds * 1000, over: false };
  });

const title = (shown) => stage.toggleAttribute("data-title", shown);

/** The throw of the Huntress: `round` is another one for each throw. */
const crosshair = (round) => ({
  ...{ shape: "landing", color: "white", opacity: 100, unit: CROSSHAIR.unit / CROSSHAIR.window },
  ...{ size: CROSSHAIR.size, sides: true, fov: 103, charge: 1900 },
  ...{ follows: false, throw: round, waits: false },
});

/** The panel with the streak, at the top and left of the middle. */
const streakPanel = () => ({
  ...{ ...widget(300, 20, "ring"), kind: "streak", size: 120 },
  ...{ x: 0.3, y: 0.02, unit: 0.012 },
});

/** The animation: what happens, and how long it stays afterwards. With `every`,
    a new picture is taken in between, for what runs down. `first` is where the
    film begins. */
const story = [
  {
    run: () => {
      title(true);
      caption("Finds your map by itself");
      rounds += 1;
      set({ show: "map", closing: { round: rounds, millis: 10000 } });
    },
    hold: 2000,
    every: 200,
  },
  {
    run: () => {
      title(false);
      caption("Times perks after an unhook", "F2");
      set({ timers: startTimers() });
    },
    hold: 2000,
    every: 200,
  },
  {
    run: () => {
      caption("Shows where your hatchet lands", "F3");
      rounds += 1;
      set({ crosshair: crosshair(rounds), closing: null });
    },
    step: 80,
    hold: 3200,
    every: 80,
    first: true,
  },
  {
    run: () => {
      caption("");
      set({ crosshair: null, show: "nothing", timers: [] });
    },
    hold: 500,
  },
  {
    run: () => {
      caption("Counts your streak", "F6");
      set({ streaks: streaks(13) });
    },
    hold: 2400,
    every: 200,
  },
  {
    run: () => {
      title(true);
      caption("A match starts");
      // A new panel, because the old one would show a lost match.
      set({ widgets: [] });
      set({ streaks: streaks(12), widgets: [streakPanel()] });
    },
    hold: 1200,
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

/** Four tabs of the settings, two in a row. */
window.showSettings = async () => {
  stage.classList.add("tabs");
  // The small screens have the shape of a whole one.
  SCREEN.height = (SCREEN.width / 16) * 9;
  mapWindow.remove();
  for (const frame of [timersWindow, crosshairWindow, widgetsWindow]) frame.remove();
  // The screens read the settings when they open.
  const { widgets } = state.settings;
  state.streaks = streaks(7);
  for (const kind of ["streak", "score"]) widgets[kind].shown = true;
  const others = ["timers-tab", "crosshair-tab", "streaks-tab"];
  const windows = [settingsWindow, ...others.map(() => openWindow("settings"))];
  await Promise.all(
    windows.slice(1).map((frame) => new Promise((resolve) => frame.addEventListener("load", resolve))),
  );
  await settle();
  windows.forEach((frame, index) => {
    frame.className = "settings";
    Object.assign(frame.style, { left: `${(index % 2) * 1624}px`, top: `${Math.floor(index / 2) * 924}px` });
  });
  set({
    settings_open: true,
    widget_places: Object.fromEntries(Object.entries(widgets).map(([kind, { place }]) => [kind, place])),
    can_undo: true,
  });
  await settle();
  others.forEach((tab, index) => openTab(windows[index + 1], tab));
  await settle();
};

await document.fonts.ready;
await settle();
document.body.dataset.ready = "";
