import { playerNames } from "./duel.js";
import { texts } from "./i18n.js";
import { createWidgetCards } from "./widget-cards.js";

const $ = (selector) => document.querySelector(selector);

/** These are also in duel.rs. */
const LONGEST_PLAYER = 14;
const MOST_POINTS = 99;
const KEYS = ["duel_clock_key", "duel_back_key", "duel_swap_key"];

/** The tab of the 1v1 timer. `change` gets new values for the settings, `correct` a
    change for the set as in duel.rs. */
export function createDuelTab({ change, correct }) {
  let settings = null;
  let duel = null;

  const numbers = $("#duel-numbers");
  const names = [...numbers.querySelectorAll("[type=text]")];
  const points = [...numbers.querySelectorAll("[data-points]")];
  const firstTo = $("#first-to");

  /** When the timer is switched on, a key that does something else by now is taken
      from it, because both would hear it. */
  function switchPanel(widgets) {
    if (!widgets.duel.shown || settings.widgets.duel.shown) return change({ widgets });
    const { timers, ...rest } = settings;
    const others = Object.entries(rest).filter(([name]) => name.endsWith("_key") && !KEYS.includes(name));
    const taken = [...others.map(([, key]) => key), ...timers.map(({ key }) => key)];
    const isTaken = (key) => taken.some((other) => other?.code === key?.code);
    const freed = KEYS.filter((name) => isTaken(settings[name])).map((name) => [name, null]);
    return change({ widgets, ...Object.fromEntries(freed) });
  }

  const cards = createWidgetCards(["duel"], $("#duel-card"), $("#duel-screen"), {
    change: switchPanel,
    numbers,
  });

  /** What the player typed, or 0 for nothing. */
  function numberOf(input) {
    const wanted = Math.round(input.valueAsNumber);
    return Number.isNaN(wanted) ? 0 : Math.max(0, Math.min(MOST_POINTS, wanted));
  }

  names.forEach((input, index) => {
    input.maxLength = LONGEST_PLAYER;
    input.addEventListener("input", () =>
      change({ duel: { ...settings.duel, names: settings.duel.names.with(index, input.value) } }),
    );
  });
  points.forEach((input, index) => {
    input.addEventListener("change", () => correct({ points: duel.points.with(index, numberOf(input)) }));
  });
  firstTo.addEventListener("change", () =>
    change({ duel: { ...settings.duel, first_to: numberOf(firstTo) } }),
  );
  for (const input of [...points, firstTo]) Object.assign(input, { min: 0, max: MOST_POINTS });
  $("#new-set").addEventListener("click", () => correct("new_set"));

  return {
    /** `state` is what the app told last. Its settings can be older. */
    render(newSettings, state) {
      settings = newSettings;
      ({ duel } = state);
      const t = texts(settings.language);
      const { shown } = settings.widgets.duel;
      $("#duel-pane").classList.toggle("unused", !shown);
      $("#duel-keys").hidden = !shown;
      const show = (input, value) => {
        if (input !== document.activeElement) input.value = value;
      };
      const defaults = playerNames(["", ""], t);
      names.forEach((input, index) => {
        show(input, settings.duel.names[index]);
        input.placeholder = defaults[index];
        input.setAttribute("aria-label", `${t.playerName} ${index + 1}`);
      });
      const called = playerNames(settings.duel.names, t);
      points.forEach((input, index) => {
        show(input, duel.points[index]);
        input.setAttribute("aria-label", `${t.points}: ${called[index]}`);
      });
      show(firstTo, settings.duel.first_to || "");
      cards.render(settings, state);
    },
  };
}
