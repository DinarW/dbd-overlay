import { effectArrow, effectFigure } from "./effects.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const list = document.querySelector("#timers");
const template = document.querySelector("template");

/** The last seconds have another color. */
const SOON = 5;
/** The circle moves ten times per second. That looks smooth, and nothing is
    drawn in between while a game is running. */
const STEP = 100;

/** The timers on the screen by their place in the settings and their picture. */
const onScreen = new Map();
const keyOf = ({ timer, effect }) => `${timer} ${effect}`;

/** Whether the settings were open when the timers were last drawn. */
let wasOpen = false;

/** 45, but 2:05, because nobody thinks in 125 seconds. */
const clock = (seconds) =>
  seconds < 100 ? String(seconds) : `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

function createTimer(effect) {
  const item = template.content.firstElementChild.cloneNode(true);
  const sweep = document.createElement("div");
  sweep.className = "sweep";
  sweep.append(effectFigure(effect));
  const dial = item.querySelector(".dial");
  dial.prepend(effectFigure(effect), sweep);
  dial.append(...effectArrow(effect));
  const [left, name] = ["b", ".name"].map((part) => item.querySelector(part));
  return { item, left, name, round: undefined, tick: 0 };
}

/** Shows how much of the time is left. */
function write(timer, millis, seconds) {
  const left = Math.ceil(millis / 1000);
  timer.left.textContent = clock(left);
  timer.item.style.setProperty("--used", 1 - millis / (seconds * 1000));
  return left;
}

/** Counts down from now on. */
function start(timer, millis, seconds) {
  const end = performance.now() + millis;
  const tick = () => {
    const rest = Math.max(0, end - performance.now());
    timer.item.classList.toggle("soon", write(timer, rest, seconds) <= SOON);
    if (rest > 0) timer.tick = setTimeout(tick, rest % STEP || STEP);
  };
  tick();
}

function show(timer, { seconds, millis, round, over }) {
  timer.item.classList.toggle("over", over);
  if (over) timer.item.classList.remove("soon");
  if (round === timer.round && round !== null) return;
  clearTimeout(timer.tick);
  timer.round = round;
  timer.item.classList.remove("soon");
  if (round === null) write(timer, millis, seconds);
  else start(timer, millis, seconds);
}

function place(timer, { x, y, unit, opacity, color, name }) {
  timer.name.textContent = name;
  timer.item.dataset.color = color;
  for (const [property, value] of [
    ["--x", x],
    ["--y", y],
    ["--unit", unit],
    ["--opacity", opacity / 100],
  ]) {
    timer.item.style.setProperty(property, value);
  }
}

function render({ settings, settings_open, timers }) {
  document.documentElement.lang = settings.language;
  document.body.classList.toggle("with-seconds", settings.timer_seconds);

  // The window is another one beside the settings, so all places in it change.
  const sameWindow = settings_open === wasOpen;
  wasOpen = settings_open;

  const wanted = timers.map(keyOf);
  for (const [key, timer] of onScreen) {
    if (wanted.includes(key)) continue;
    onScreen.delete(key);
    clearTimeout(timer.tick);
    timer.item.classList.add("gone");
    setTimeout(() => timer.item.remove(), 200);
  }
  for (const shown of timers) {
    const key = keyOf(shown);
    let timer = onScreen.get(key);
    timer?.item.classList.toggle("glides", sameWindow);
    if (!timer) {
      timer = createTimer(shown.effect);
      onScreen.set(key, timer);
      list.append(timer.item);
    }
    place(timer, shown);
    show(timer, shown);
  }
}

await listen("state", (event) => render(event.payload));
render(await invoke("get_state"));
