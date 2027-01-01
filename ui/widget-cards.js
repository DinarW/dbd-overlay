import { texts } from "./i18n.js";
import { makeMovable, WHOLE } from "./movable.js";
import { showSlider } from "./slider.js";
import { killers, streakName } from "./streak-names.js";
import { createWidget } from "./widget.js";

/** The widgets in the order shown, and the numbers that the player can correct.
    Each belongs to a part of the streaks. */
const WIDGETS = {
  streak: ["now", "best", "goal"],
  score: ["won", "lost"],
  run: ["best"],
};
/** The largest number, as in streaks.rs. */
const MOST = 9999;
const NOTHING = { now: 0, best: 0, goal: 0 };
const LOOKS = ["card", "plain"];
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

/** The cards with the options and the numbers of each widget, and the small
    screen on which the player moves them. `change` gets the new widgets of the
    settings, `correct` a change for the streaks as in streaks.rs. */
export function createWidgetCards(cards, screen, { change, correct }) {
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
    return element("label", {}, text("span", name), input);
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

  /** The killers of the run. A click ticks one off, or leaves it out. */
  function runKillers() {
    const buttons = killers.map(({ id }) => {
      const button = element("button", { type: "button", className: "chip" });
      button.dataset.killer = id;
      button.addEventListener("click", () => {
        const { run } = streaks;
        const list = leaving.checked ? "without" : "done";
        const other = leaving.checked ? "done" : "without";
        const has = run[list].includes(id);
        correct({
          run: {
            ...run,
            [list]: has ? run[list].filter((one) => one !== id) : [...run[list], id],
            [other]: run[other].filter((one) => one !== id),
          },
        });
      });
      return button;
    });
    const leaving = element("input", { type: "checkbox" });
    leaving.setAttribute("role", "switch");
    const again = text("button", "startAgain", { type: "button", className: "small-button" });
    again.addEventListener("click", () => correct({ run: { ...streaks.run, done: [], lost: 0 } }));
    return element(
      "details",
      {},
      text("summary", "runKillers"),
      element("label", { className: "row" }, text("span", "leaveOut"), leaving),
      element("div", { className: "chips" }, ...buttons),
      again,
    );
  }

  function createCard(kind) {
    const shown = element("input", { type: "checkbox" });
    shown.setAttribute("role", "switch");
    shown.addEventListener("change", () => set(kind, { shown: shown.checked }));
    const heading = element("h4", {}, text("span", kind), text("small", `${kind}Note`));
    const numbers = element("div", { className: "numbers-row" });
    numbers.append(...WIDGETS[kind].map((name) => numberInput(kind, name)));
    if (kind === "score") {
      const again = text("button", "startAgain", { type: "button", className: "small-button" });
      again.addEventListener("click", () => correct({ score: { won: 0, lost: 0 } }));
      numbers.append(again);
    }
    const look = element(
      "details",
      { name: "widget-look" },
      text("summary", "timerLook"),
      element("div", { className: "sliders" }, slider(kind, "size"), slider(kind, "opacity")),
      element(
        "div",
        { className: "row" },
        choice(kind, "color", COLORS, "colors", (input, color) => {
          input.dataset.color = color;
          return input;
        }),
        choice(kind, "look", LOOKS, "choice", (input, name) =>
          element("label", {}, input, text("span", `${name}Look`)),
        ),
      ),
    );
    const parts = [numbers, ...(kind === "run" ? [runKillers()] : []), look];
    const options = element("div", { className: "options" }, ...parts);
    const node = element(
      "div",
      { className: "card" },
      element("label", { className: "row" }, heading, shown),
      options,
    );
    return { node, shown, options, look };
  }

  const kinds = Object.keys(WIDGETS);
  const made = new Map(kinds.map((kind) => [kind, createCard(kind)]));
  cards.append(...kinds.map((kind) => made.get(kind).node));

  // The real widgets, made small.
  const small = new Map(
    kinds.map((kind) => {
      const widget = createWidget(kind);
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
    for (const button of cards.querySelectorAll("[data-killer]")) {
      button.textContent = streakName(button.dataset.killer, language, t);
    }
  }

  function renderCard(kind, { node, shown, options }) {
    const widget = settings.widgets[kind];
    shown.checked = widget.shown;
    options.hidden = !widget.shown;
    for (const input of node.querySelectorAll("[data-number]")) {
      if (input !== document.activeElement) input.value = numbersOf(kind)[input.dataset.number] || "";
      input.placeholder = input.dataset.number === "goal" ? "–" : "0";
    }
    for (const input of node.querySelectorAll("[type=range]")) {
      showSlider(input, widget[input.dataset.value]);
    }
    for (const name of ["color", "look"]) {
      node.querySelector(`[name=${kind}-${name}][value=${widget[name]}]`).checked = true;
    }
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
    item.setAttribute("aria-label", `${t.move}: ${t[kind]}`);
    widget.show(values, streaks, settings.language);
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
      for (const button of cards.querySelectorAll("[data-killer]")) {
        const { done, without } = streaks.run;
        const { killer } = button.dataset;
        button.setAttribute("aria-pressed", done.includes(killer));
        button.classList.toggle("left-out", without.includes(killer));
      }
    },
  };
}
