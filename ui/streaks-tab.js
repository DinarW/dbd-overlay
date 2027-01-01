import { texts } from "./i18n.js";
import { plain } from "./picker.js";
import { isKiller, killers, OWN, portrait, SURVIVOR, streakName } from "./streak-names.js";
import { createWidgetCards } from "./widget-cards.js";

const $ = (selector) => document.querySelector(selector);

/** The tab with the streaks and their widgets. `change` gets the new widgets of
    the settings, `correct` a change for the streaks as in streaks.rs. */
export function createStreaksTab({ change, correct }) {
  const cards = createWidgetCards($("#widget-cards"), $("#widget-screen"), { change, correct });
  let streaks = null;
  let language = null;
  /** What the list was made for. */
  let made = null;
  let pictured = null;

  const picker = $("#streak-picker");
  const find = $("#find-streak");

  function openPicker(open) {
    picker.hidden = !open;
    $("#choose-streak").setAttribute("aria-expanded", open);
    if (!open) return;
    find.value = "";
    search();
  }

  function play(id) {
    openPicker(false);
    correct({ play: id });
  }

  function tile(id, t) {
    const name = streakName(id, language, t);
    const button = document.createElement("button");
    Object.assign(button, { type: "button", className: "chip" });
    button.dataset.streak = id;
    button.setAttribute("aria-pressed", id === streaks.playing);
    if (isKiller(id)) button.append(portrait(id, true));
    const label = document.createElement("span");
    label.textContent = name;
    button.append(label);
    const { now } = streaks.streaks[id] ?? { now: 0 };
    if (now > 0) button.append(Object.assign(document.createElement("b"), { textContent: now }));
    button.addEventListener("click", () => play(id));
    if (!id.startsWith(OWN)) return button;
    const remove = document.createElement("button");
    Object.assign(remove, { type: "button", className: "remove", textContent: "×", title: t.remove });
    remove.setAttribute("aria-label", `${t.remove}: ${name}`);
    remove.addEventListener("click", () => correct({ remove: id }));
    const both = document.createElement("span");
    both.className = "own-streak";
    both.append(button, remove);
    return both;
  }

  function group(title, ids, t) {
    if (ids.length === 0) return [];
    const heading = Object.assign(document.createElement("h4"), { textContent: title });
    const chips = document.createElement("div");
    chips.className = "chips";
    chips.append(...ids.map((id) => tile(id, t)));
    return [heading, chips];
  }

  function fillPicker(t) {
    const own = Object.keys(streaks.streaks).filter((id) => id.startsWith(OWN));
    const wanted = JSON.stringify([language, streaks.playing, streaks.streaks]);
    if (made === wanted) return;
    made = wanted;
    const ids = killers.map(({ id }) => id);
    $("#streak-choices").replaceChildren(
      ...group(t.survivorTimers, SURVIVOR, t),
      ...group(t.ownTimers, own, t),
      ...group(t.killerTimers, ids, t),
    );
    search();
  }

  /** Killers can be found by their name in every language. */
  function search() {
    const text = plain(find.value.trim());
    for (const button of picker.querySelectorAll("[data-streak]")) {
      const { streak } = button.dataset;
      const names = Object.values(killers.find(({ id }) => id === streak)?.name ?? {});
      const words = plain([button.textContent, ...names].join(" "));
      (button.closest(".own-streak") ?? button).hidden = !words.includes(text);
    }
    for (const chips of $("#streak-choices").querySelectorAll(".chips")) {
      chips.previousElementSibling.hidden = [...chips.children].every((chip) => chip.hidden);
    }
  }

  function randomKiller() {
    const { done, without } = streaks.run;
    const here = killers.map(({ id }) => id).filter((id) => !without.includes(id));
    const left = here.filter((id) => !done.includes(id) && id !== streaks.playing);
    const from = left.length > 0 ? left : here;
    if (from.length > 0) play(from[Math.floor(Math.random() * from.length)]);
  }

  $("#choose-streak").addEventListener("click", () => {
    openPicker(picker.hidden);
    if (!picker.hidden) find.focus();
  });
  find.addEventListener("input", search);
  $("#random-killer").addEventListener("click", randomKiller);
  $("#add-streak").addEventListener("submit", (event) => {
    event.preventDefault();
    const input = $("#add-streak input");
    const name = input.value.trim();
    if (!name) return;
    input.value = "";
    openPicker(false);
    correct({ add: name });
  });
  $("#won").addEventListener("click", () => correct("won"));
  $("#lost").addEventListener("click", () => correct("lost"));
  $("#undo-match").addEventListener("click", () => correct("undo"));

  return {
    /** `state` is what the app told last. Its settings can be older. */
    render(settings, state) {
      ({ language } = settings);
      ({ streaks } = state);
      const t = texts(language);
      const { playing } = streaks;
      const isShown = Object.values(settings.widgets).some(({ shown }) => shown);
      for (const id of ["#playing", "#widgets-look"]) $(id).hidden = !isShown;
      $("#playing-name").textContent = streakName(playing, language, t);
      if (pictured !== playing) {
        pictured = playing;
        $("#playing-picture").replaceChildren(...(isKiller(playing) ? [portrait(playing)] : []));
      }
      $("#undo-match").disabled = !state.can_undo;
      find.placeholder = t.findStreak;
      find.setAttribute("aria-label", t.findStreak);
      const own = $("#add-streak input");
      own.placeholder = t.ownStreak;
      own.setAttribute("aria-label", t.ownStreak);
      fillPicker(t);
      cards.render(settings, state);
    },
    /** Closes the list. Returns whether it was open. */
    closePicker() {
      const wasOpen = !picker.hidden;
      openPicker(false);
      return wasOpen;
    },
  };
}
