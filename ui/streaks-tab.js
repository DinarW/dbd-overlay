import { texts } from "./i18n.js";
import { plain } from "./picker.js";
import { isKiller, killers, OWN, portrait, SURVIVOR, streakName } from "./streak-names.js";
import { createWidgetCards } from "./widget-cards.js";

const $ = (selector) => document.querySelector(selector);

/** The articles that don't count in the alphabet. */
const ARTICLE = /^(the|der|die|das|o|a|os|el|la|lo|los) (?=.)/i;

/** The tab with the streaks and their widgets. `change` gets the new widgets of
    the settings, `correct` a change for the streaks as in streaks.rs. */
export function createStreaksTab({ change, correct }) {
  const kinds = ["streak", "score"];
  const cards = createWidgetCards(kinds, $("#widget-cards"), $("#widget-screen"), { change, correct });
  let streaks = null;
  let language = null;
  /** What the list was made for. */
  let made = null;
  let pictured = null;

  const picker = $("#streak-picker");
  const find = $("#find-streak");
  /** Whether a click on a killer leaves it out of the random choice. */
  const leaving = $("#leave-out");

  function openPicker(open) {
    picker.hidden = !open;
    $("#choose-streak").setAttribute("aria-expanded", open);
    if (!open) return;
    find.value = "";
    leaving.checked = false;
    search();
  }

  function play(id) {
    openPicker(false);
    correct({ play: id });
  }

  /** Or takes it in again. */
  function leaveOut(id) {
    const { without } = streaks;
    const isOut = without.includes(id);
    correct({ without: isOut ? without.filter((one) => one !== id) : [...without, id] });
  }

  function tile(id, t) {
    const name = streakName(id, language, t);
    const button = document.createElement("button");
    Object.assign(button, { type: "button", className: "streak-name" });
    button.dataset.streak = id;
    button.setAttribute("aria-pressed", id === streaks.playing);
    button.classList.toggle("left-out", streaks.without.includes(id));
    if (isKiller(id)) button.append(portrait(id, true));
    const label = document.createElement("span");
    const article = (isKiller(id) && name.match(ARTICLE)?.[0]) || "";
    // In English, it is the same in front of every killer.
    if (language !== "en") {
      label.append(Object.assign(document.createElement("i"), { textContent: article }));
    }
    label.append(name.slice(article.length));
    button.append(label);
    const { now } = streaks.streaks[id] ?? { now: 0 };
    if (now > 0) button.append(Object.assign(document.createElement("b"), { textContent: now }));
    button.addEventListener("click", () => (leaving.checked && isKiller(id) ? leaveOut(id) : play(id)));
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
    const names = document.createElement("div");
    names.className = "names";
    names.append(...ids.map((id) => tile(id, t)));
    return [heading, names];
  }

  function fillPicker(t) {
    const own = Object.keys(streaks.streaks).filter((id) => id.startsWith(OWN));
    const wanted = JSON.stringify([language, streaks.playing, streaks.streaks, streaks.without]);
    if (made === wanted) return;
    made = wanted;
    const bare = (id) => streakName(id, language, t).replace(ARTICLE, "");
    const ids = killers.map(({ id }) => id).sort((a, b) => bare(a).localeCompare(bare(b), language));
    const now = (id) => streaks.streaks[id]?.now ?? 0;
    const yours = ids.filter((id) => now(id) > 0).sort((a, b) => now(b) - now(a));
    $("#streak-choices").replaceChildren(
      ...group(t.yourStreaks, yours, t),
      ...group(t.survivorTimers, SURVIVOR, t),
      ...group(t.ownTimers, own, t),
      ...group(t.killerTimers, ids, t),
    );
    search();
  }

  /** Killers can be found by their name in every language. */
  function search() {
    const text = plain(find.value.trim());
    const found = new Set();
    // The last group has every killer. So one with a streak is only found there.
    for (const button of [...picker.querySelectorAll("[data-streak]")].reverse()) {
      const { streak } = button.dataset;
      const names = Object.values(killers.find(({ id }) => id === streak)?.name ?? {});
      const words = plain([button.textContent, ...names].join(" "));
      const isAgain = text && found.has(streak);
      (button.closest(".own-streak") ?? button).hidden = isAgain || !words.includes(text);
      found.add(streak);
    }
    for (const names of $("#streak-choices").querySelectorAll(".names")) {
      names.previousElementSibling.hidden = [...names.children].every((name) => name.hidden);
    }
  }

  function randomKiller() {
    const ids = killers.map(({ id }) => id);
    const from = ids.filter((id) => !streaks.without.includes(id) && id !== streaks.playing);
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
      $("#streaks-pane").classList.toggle("unused", !isShown);
      $("#playing").hidden = !isShown;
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
