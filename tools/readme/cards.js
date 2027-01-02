// One card for each feature, with the app's own drawings on it.
import { drawCrosshair } from "/ui/crosshair-shape.js";
import { createDuelPanel } from "/ui/duel.js";
import { drawing } from "/ui/maps.js";
import { portrait } from "/ui/streak-names.js";
import { createWidget } from "/ui/widget.js";

const $ = (selector) => document.querySelector(selector);

const MAPS = [
  ...["gas-heaven", "dead-dawg-saloon", "the-pale-rose", "toba-landing"],
  ...["sanctum-of-wrath", "mothers-dwelling", "midwich-elementary-school", "treatment-theatre"],
  ...["ormond-lake-mine", "garden-of-joy", "hartshorne-mall", "coal-tower"],
];

/** Timers and how much of their time is over. */
const TIMERS = [
  ["decisive_strike", 0.18, "violet"],
  ["off_the_record", 0.3, "blue"],
  ["corrupt_intervention", 0.55, "orange"],
  ["exhausted", 0.72, "green"],
];

const KILLERS = [
  ["huntress", "landing", "white"],
  ["trickster", "cross", "violet"],
  ["artist", "line", "blue"],
];

/** The scene with three presets: how bright it is and its tone. */
const PRESETS = [
  ["brightness(1.5) contrast(1.05)", "#d08a35"],
  ["brightness(1.35) contrast(1.15)", "#1f9e8c"],
  ["brightness(1.25) contrast(1.2)", "#b03a62"],
];

const PANELS = [
  ["edge", { playing: "animatronic", now: 9, best: 14, goal: 25 }],
  ["ring", { playing: "huntress", now: 13, best: 13, goal: 20 }],
  ["scratches", { playing: "solo", now: 12, best: 18, goal: 0 }],
];

function copyOf(scene) {
  const copy = document.createElement("canvas");
  Object.assign(copy, { width: scene.width, height: scene.height });
  copy.getContext("2d").drawImage(scene, 0, 0);
  return copy;
}

function showTimer([effect, used, color], index) {
  const frame = document.createElement("iframe");
  frame.src = `/ui/timers.html?${index}`;
  // Each window shows one timer that stands still.
  const shown = { timer: 0, effect, seconds: 100, millis: 100000 * (1 - used), round: null, over: false };
  window.standIns.set(frame.src, {
    settings: { language: "en", timer_seconds: false },
    settings_open: false,
    timers: [{ ...shown, x: 0.04, y: 0.04, unit: 0.085, opacity: 100, color, name: "" }],
  });
  return frame;
}

function showKiller([killer, shape, color]) {
  const box = document.createElement("div");
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.classList.add("crosshair");
  svg.dataset.color = color;
  box.append(svg, portrait(killer));
  // The landing line is as at the start of a throw.
  const look = { shape, size: 280, sides: true, fov: 103, charge: 1900 };
  return [box, () => drawCrosshair(svg, look, 7, 0)];
}

function showPanel([look, { playing, ...numbers }]) {
  const widget = createWidget("streak");
  const settings = { look, size: 100, opacity: 100, color: "violet", place: { x: 0, y: 0 } };
  const shown = { heading: "", portrait: true, best: true, third: "goal", ground: true, motion: "off" };
  widget.show({ ...settings, ...shown }, { playing, streaks: { [playing]: numbers } }, "en");
  return widget.node;
}

/** The second chase has just become longer than the first one. */
const DUEL = { runner: 1, clock: null, chases: [624, 671], points: [1, 2], round: 3, winner: null };

function showDuel(look) {
  const panel = createDuelPanel();
  const settings = { look, opacity: 100, color: "violet", ground: true, place: { x: 0, y: 0 } };
  const names = ["Rival", "You"];
  panel.show(settings, { settings: { language: "en", duel: { names, first_to: 0 } }, duel: DUEL });
  return panel.node;
}

export async function drawCards(scene) {
  for (const id of MAPS) $("#card-maps .art").append(await drawing(id));
  $("#card-timers .art").append(...TIMERS.map(showTimer));
  $("#card-crosshairs").prepend(copyOf(scene));
  for (const killer of KILLERS) {
    const [box, draw] = showKiller(killer);
    $("#card-crosshairs .art").append(box);
    draw();
  }
  $("#card-streaks .art").append(...PANELS.map(showPanel));
  $("#card-duel .art").append(...["strip", "plates"].map(showDuel));
  for (const [filter, tone] of PRESETS) {
    const copy = copyOf(scene);
    copy.style.filter = filter;
    const slice = document.createElement("div");
    slice.style.setProperty("--tone", tone);
    slice.append(copy);
    $("#card-reshade .art").append(slice);
  }
  $("#card-pictures .built-in").append(await drawing("coal-tower"));
}
