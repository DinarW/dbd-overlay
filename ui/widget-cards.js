import { DUEL_SPACE } from "./duel.js";
import { texts } from "./i18n.js";
import { makeMovable, WHOLE } from "./movable.js";
import { createPanel } from "./panels.js";
import { showSlider } from "./slider.js";
import { streakName } from "./streak-names.js";
import { SPACE } from "./widget.js";

/** The widgets in the order shown, and the numbers that the player can correct.
    Each belongs to a part of the streaks. */
const WIDGETS = {
  streak: ["now", "best", "goal", "record"],
  score: ["won", "lost"],
  duel: [],
};
/** The largest number, as in streaks.rs. */
const MOST = 9999;
const NOTHING = { now: 0, best: 0, goal: 0, record: 0 };
/** The looks of each widget. Only those for the streak aren't also in widgets.rs. */
const LOOKS = {
  streak: Object.keys(SPACE),
  score: ["edge", "plates", "strip", "line"],
  duel: ["strip", "plates", "edge"],
};
/** What can be left out. */
const PARTS = {
  streak: ["portrait", "best", "ground"],
  score: ["ground"],
  duel: ["ground"],
};
/** These are also in widgets.rs. */
const THIRDS = ["goal", "record", "none"];
const MOTIONS = ["always", "matches", "off"];
const LONGEST_HEADING = 24;
const COLORS = ["violet", "blue", "green", "orange", "red", "white"];
/** The limits are also in widgets.rs. */
const SLIDERS = {
  size: { min: 50, max: 200, step: 5 },
  opacity: { min: 20, max: 100, step: 5 },
};

function element(tag, values, ...children) {
  const node = Object.assign(document.createElement(tag), values);
  node.append(...children);
  return node;
}

/** Text that changes with the language. `translate` sets it. */
function text(tag, name, values = {}) {
  const node = element(tag, values);
  node.dataset.widgetText = name;
  return node;
}

/** A 1v1 in the second chase of a round, to show the looks with. */
const EXAMPLE = { runner: 1, clock: null, chases: [412, 335], points: [2, 1], round: 4, winner: null };

/** Width and height of a widget. */
const spaceOf = (kind, look) => (kind === "duel" ? DUEL_SPACE : SPACE)[look];

/** The cards with the options of the widgets of these `kinds`, and the small screen
    on which the player moves them. `change` gets the new widgets of the settings,
    `correct` a change for the streaks as in streaks.rs. `numbers` stands in place of
    the numbers from the streaks. */
export function createWidgetCards(kinds, cards, screen, { change, correct, numbers: ownNumbers }) {
  let settings = null;
  let streaks = null;
  /** What the app told last. */
  let state = null;
  /** The kind of the widget that the player is dragging. */
  let dragged = null;

  const set = (kind, values) =>
    change({ ...settings.widgets, [kind]: { ...settings.widgets[kind], ...values } });

  /** The numbers of a widget as they are now. */
  const numbersOf = (kind) =>
    kind === "streak" ? (streaks.streaks[streaks.playing] ?? NOTHING) : streaks[kind];

  function numberInput(kind, name) {
    const input = element("input", { type: "number", min: 0, max: MOST });
    input.dataset.number = name;
    input.addEventListener("change", () => {
      const wanted = Math.round(input.valueAsNumber);
      const numbers = numbersOf(kind);
      // An empty field is also the way to take a goal away.
      const value = Number.isNaN(wanted) ? 0 : Math.max(0, Math.min(MOST, wanted));
      input.value = value || "";
      const next = { ...numbers, [name]: value };
      // A best below the streak would only be raised again.
      if (kind === "streak" && name === "best") next.now = Math.min(next.now, value);
      correct({ [kind]: next });
    });
    return element("label", {}, text("span", name === "record" ? "third_record" : name), input);
  }

  function slider(kind, name) {
    const input = element("input", { type: "range", ...SLIDERS[name] });
    input.dataset.value = name;
    input.addEventListener("input", () => set(kind, { [name]: Number(input.value) }));
    return element("label", {}, text("span", name), element("output"), input);
  }

  /** Radio buttons for `name`. `show` makes what stands for a value. */
  function choice(kind, name, values, className, show) {
    const inputs = values.map((value) => {
      const input = element("input", { type: "radio", name: `${kind}-${name}`, value });
      input.addEventListener("change", () => set(kind, { [name]: value }));
      return show(input, value);
    });
    const group = element("div", { className }, ...inputs);
    group.setAttribute("role", "radiogroup");
    group.dataset.widgetLabel = name;
    return group;
  }

  /** Words to choose from for `name`. */
  function words(kind, name, values) {
    const show = (input, value) => element("label", {}, input, text("span", `${name}_${value}`));
    return element(
      "div",
      { className: "row" },
      text("span", name),
      choice(kind, name, values, "choice", show),
    );
  }

  /** Whether the world record comes from the internet, and what that means. */
  function recordsSwitch(kind) {
    const input = element("input", { type: "checkbox" });
    input.dataset.switch = "load_records";
    input.setAttribute("role", "switch");
    input.addEventListener("change", () => set(kind, { load_records: input.checked }));
    const failed = text("p", "recordsFailed", { className: "note warning" });
    return element(
      "div",
      { className: "records" },
      element("label", { className: "row" }, text("span", "loadRecords"), input),
      text("p", "recordsNote", { className: "note" }),
      failed,
    );
  }

  function headingInput(kind) {
    const input = element("input", { type: "text", maxLength: LONGEST_HEADING, spellcheck: false });
    input.autocomplete = "off";
    input.dataset.heading = "";
    input.addEventListener("input", () => set(kind, { heading: input.value }));
    return input;
  }

  /** Buttons for what a widget shows. */
  function partButtons(kind) {
    const buttons = PARTS[kind].map((name) => {
      const button = text("button", name, { type: "button", className: "chip" });
      button.dataset.part = name;
      button.addEventListener("click", () => set(kind, { [name]: !settings.widgets[kind][name] }));
      return button;
    });
    return element("div", { className: "chips" }, ...buttons);
  }

  function createCard(kind) {
    const shown = element("input", { type: "checkbox" });
    shown.setAttribute("role", "switch");
    shown.addEventListener("change", () => set(kind, { shown: shown.checked }));
    const heading = element(
      "h4",
      {},
      text("span", kind),
      text("small", `${kind}Note`, { className: "hint" }),
    );
    const numbers = ownNumbers ?? element("div", { className: "numbers-row" });
    numbers.append(...WIDGETS[kind].map((name) => numberInput(kind, name)));
    if (kind === "score") {
      const again = text("button", "startAgain", { type: "button", className: "action" });
      again.addEventListener("click", () => correct({ score: { won: 0, lost: 0 } }));
      numbers.append(again);
    }
    const looks = new Map(LOOKS[kind].map((name) => [name, createPanel(kind)]));
    const look = element(
      "details",
      { name: "widget-look" },
      text("summary", "timerLook"),
      choice(kind, "look", LOOKS[kind], "looks", (input, name) =>
        element("label", {}, input, looks.get(name).node, text("span", `${name}Look`)),
      ),
      ...(kind === "duel"
        ? []
        : [element("label", { className: "row" }, text("span", "heading"), headingInput(kind))]),
      element("div", { className: "row" }, text("span", "parts"), partButtons(kind)),
      ...(kind === "streak" ? [words(kind, "third", THIRDS), recordsSwitch(kind)] : []),
      ...(kind === "duel" ? [] : [words(kind, "motion", MOTIONS)]),
      element(
        "div",
        { className: "row" },
        text("span", "color"),
        choice(kind, "color", COLORS, "colors", (input, color) => {
          input.dataset.color = color;
          return input;
        }),
      ),
      element("div", { className: "sliders" }, slider(kind, "size"), slider(kind, "opacity")),
    );
    // Nothing is drawn while nobody can see it.
    look.addEventListener("toggle", () => renderLooks(kind, looks, settings.widgets[kind]));
    const options = element("div", { className: "options" }, numbers, look);
    const node = element(
      "div",
      { className: "card" },
      element("label", { className: "row" }, heading, shown),
      options,
    );
    return { node, shown, options, look, looks };
  }

  const made = new Map(kinds.map((kind) => [kind, createCard(kind)]));
  cards.append(...kinds.map((kind) => made.get(kind).node));

  // The real widgets, made small.
  const small = new Map(
    kinds.map((kind) => {
      const widget = createPanel(kind);
      const item = element("button", { type: "button" }, widget.node);
      makeMovable(screen, item, {
        place: () => placeOf(kind),
        move: (place) => set(kind, { place }),
        choose() {
          const { node, look } = made.get(kind);
          look.open = true;
          node.scrollIntoView({ block: "nearest", behavior: "smooth" });
        },
      });
      item.addEventListener("pointerdown", () => {
        dragged = kind;
        item.classList.add("dragged");
      });
      item.addEventListener("lostpointercapture", () => {
        dragged = null;
        item.classList.remove("dragged");
        renderSmall(kind);
      });
      screen.append(item);
      return [kind, { widget, item }];
    }),
  );

  /** Where a widget is. The app moves one away that would hide what it reads. It
      tells so a moment later, so its answer may still be about older settings. */
  function placeOf(kind) {
    const { place, size } = settings.widgets[kind];
    const known = state.settings.widgets[kind];
    const isNew = known.place.x !== place.x || known.place.y !== place.y || known.size !== size;
    return dragged === kind || isNew ? place : (state.widget_places[kind] ?? place);
  }

  let language = null;

  function translate(t) {
    if (language === settings.language) return;
    language = settings.language;
    for (const node of cards.querySelectorAll("[data-widget-text]")) {
      node.textContent = t[node.dataset.widgetText];
    }
    for (const node of cards.querySelectorAll("[data-widget-label]")) {
      node.setAttribute("aria-label", t[node.dataset.widgetLabel]);
    }
    for (const input of cards.querySelectorAll(".colors input")) {
      input.title = t.colors[input.value];
      input.setAttribute("aria-label", t.colors[input.value]);
    }
  }

  /** The widgets that show the looks. They only move where the player chose one. */
  function renderLooks(kind, looks, values) {
    if (!state.settings_open || !values.shown || !made.get(kind).look.open) return;
    for (const [look, widget] of looks) {
      const motion = look === values.look ? values.motion : "off";
      const place = { x: WHOLE / 2, y: 0 };
      const shown = { ...values, look, motion, place, opacity: 100 };
      widget.show(shown, { ...state, settings, duel: EXAMPLE });
    }
  }

  function renderCard(kind, { node, shown, options, looks }) {
    const widget = settings.widgets[kind];
    shown.checked = widget.shown;
    options.hidden = !widget.shown;
    for (const input of node.querySelectorAll("[data-number]")) {
      if (input !== document.activeElement) input.value = numbersOf(kind)[input.dataset.number] || "";
      const { number } = input.dataset;
      input.placeholder = { goal: "–", record: state.world_record || "–" }[number] ?? "0";
      if (number === "goal") input.parentElement.hidden = widget.third === "record";
      if (number === "record") input.parentElement.hidden = widget.third !== "record";
    }
    for (const input of node.querySelectorAll("[type=range]")) {
      showSlider(input, widget[input.dataset.value]);
    }
    for (const input of node.querySelectorAll("[type=radio]")) {
      input.checked = widget[input.name.split("-")[1]] === input.value;
    }
    for (const button of node.querySelectorAll("[data-part]")) {
      button.setAttribute("aria-pressed", widget[button.dataset.part]);
    }
    renderLooks(kind, looks, widget);
    if (kind === "duel") return;
    const records = node.querySelector(".records");
    if (records) {
      records.hidden = widget.third !== "record";
      records.querySelector("input").checked = widget.load_records;
      records.querySelector(".warning").hidden = !state.records_failed;
    }
    const heading = node.querySelector("[data-heading]");
    if (heading !== document.activeElement) heading.value = widget.heading;
    const t = texts(settings.language);
    heading.placeholder = kind === "streak" ? streakName(streaks.playing, settings.language, t) : t[kind];
  }

  function renderSmall(kind) {
    const { widget, item } = small.get(kind);
    const t = texts(settings.language);
    const values = settings.widgets[kind];
    item.hidden = !values.shown;
    const { x, y } = placeOf(kind);
    item.style.setProperty("--x", x / WHOLE);
    item.style.setProperty("--y", y / WHOLE);
    item.style.setProperty("--p", `${values.size / 100}cqh`);
    const [width, height] = spaceOf(kind, values.look);
    item.style.setProperty("--w", width);
    item.style.setProperty("--h", height);
    item.setAttribute("aria-label", `${t.move}: ${t[kind]}`);
    if (item.hidden) return;
    // The page is only hidden when it is closed.
    const motion = state.settings_open || values.motion === "off" ? values.motion : "matches";
    widget.show({ ...values, motion }, { ...state, settings });
  }

  return {
    render(newSettings, newState) {
      settings = newSettings;
      state = newState;
      ({ streaks } = state);
      translate(texts(settings.language));
      for (const kind of kinds) {
        renderCard(kind, made.get(kind));
        renderSmall(kind);
      }
    },
  };
}
