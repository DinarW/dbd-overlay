import { effectIcon } from "./effects.js";
import { timerName } from "./i18n.js";
import { showSlider } from "./slider.js";

/** The timers to choose from and how long they last. `timers.rs` has the same
    numbers. */
const EFFECTS = {
  off_the_record: 40,
  decisive_strike: 60,
  borrowed_time: 20,
  unhook_protection: 10,
  made_for_this: 10,
  were_gonna_live_forever: 10,
  exhausted: 40,
  wiggle: 16,
  reassurance: 30,
  corrupt_intervention: 120,
  dead_mans_switch: 40,
  dragons_grip: 30,
  bamboozle: 16,
  blood_fury: 45,
  victor: 20,
  own: 30,
};
/** The last ones of the survivors and of the killers. */
const GROUPS = [
  ["survivorTimers", "off_the_record", "reassurance"],
  ["killerTimers", "corrupt_intervention", "victor"],
  ["ownTimers", "own", "own"],
];
/** These start at the same moment, so they share a key. */
const AFTER_UNHOOK = ["off_the_record", "decisive_strike", "borrowed_time", "unhook_protection"];
/** As in `timers.rs`. */
const MOST_TIMERS = 8;
const COLORS = ["violet", "blue", "green", "orange", "red", "white"];
const SLIDERS = {
  size: { min: 50, max: 200, step: 5 },
  opacity: { min: 20, max: 100, step: 5 },
};

/** What the key button of a timer is called in keys.js. */
export const timerKey = (index) => `timer-${index}`;

function element(tag, values, ...children) {
  const node = Object.assign(document.createElement(tag), values);
  node.append(...children);
  return node;
}

/** The player's timers in `list`, and what else there is in `more`.
    `change` gets the new timers. */
export function createTimerList(list, more, change) {
  let timers = [];
  /** What the cards were made for, because cards with the same timers stay. */
  let made = null;

  const set = (index, values) =>
    change(timers.map((timer, place) => (place === index ? { ...timer, ...values } : timer)));

  function add(effect) {
    const sharing = timers.find((timer) => timer.key && AFTER_UNHOOK.includes(timer.effect));
    const key = AFTER_UNHOOK.includes(effect) ? (sharing?.key ?? null) : null;
    const look = { size: 70, opacity: 100, color: "violet", place: null };
    change([...timers, { effect, name: "", seconds: EFFECTS[effect], key, ...look }]);
  }

  function slider(name, index, t) {
    const input = element("input", { type: "range", ...SLIDERS[name] });
    input.dataset.value = name;
    input.addEventListener("input", () => set(index, { [name]: Number(input.value) }));
    return element("label", {}, element("span", { textContent: t[name] }), element("output"), input);
  }

  function colors(index, t) {
    const inputs = COLORS.map((color) => {
      const input = element("input", { type: "radio", name: `color-${index}`, value: color });
      input.dataset.color = color;
      input.title = t.colors[color];
      input.setAttribute("aria-label", t.colors[color]);
      input.addEventListener("change", () => set(index, { color }));
      return input;
    });
    const group = element("div", { className: "colors" }, ...inputs);
    group.setAttribute("role", "radiogroup");
    group.setAttribute("aria-label", t.color);
    return group;
  }

  /** What only matters when the player wants another look. */
  function look(index, t) {
    const back = element("button", { type: "button", className: "action", textContent: t.besideMap });
    back.addEventListener("click", () => set(index, { place: null }));
    return element(
      "details",
      { name: "timer-look" },
      element("summary", { textContent: t.timerLook }),
      element("div", { className: "sliders" }, slider("size", index, t), slider("opacity", index, t)),
      element("div", { className: "row" }, colors(index, t), back),
    );
  }

  function card(timer, index, t) {
    const name = timerName(timer, t);
    const title =
      timer.effect === "own"
        ? element("input", { type: "text", maxLength: 20, placeholder: t.timerName, spellcheck: false })
        : element("h4", { textContent: name });
    if (timer.effect === "own") {
      title.setAttribute("aria-label", t.timerName);
      title.addEventListener("change", () => set(index, { name: title.value.trim() }));
    } else {
      title.append(element("small", { className: "hint", textContent: t.effects[timer.effect].note }));
    }
    const remove = element("button", {
      type: "button",
      className: "remove",
      textContent: "×",
      title: t.remove,
    });
    remove.setAttribute("aria-label", `${t.remove}: ${name}`);
    remove.addEventListener("click", () => change(timers.filter((_, place) => place !== index)));

    const seconds = element("input", { type: "number", min: 1, max: 3600, required: true });
    seconds.setAttribute("aria-label", `${t.seconds}: ${name}`);
    seconds.addEventListener("change", () => {
      const wanted = Math.round(seconds.valueAsNumber);
      if (Number.isNaN(wanted)) seconds.value = timers[index].seconds;
      else set(index, { seconds: Math.max(1, Math.min(3600, wanted)) });
    });
    const key = element("button", { type: "button", className: "key" });
    key.dataset.key = timerKey(index);
    return element(
      "li",
      { className: "card" },
      element("div", { className: "row" }, effectIcon(timer.effect), title, remove),
      element("div", { className: "row" }, element("label", {}, seconds, t.seconds), key),
      look(index, t),
    );
  }

  function choice(effect, t) {
    const { name, note } = t.effects[effect];
    const button = element(
      "button",
      { type: "button", title: `${note}\n${EFFECTS[effect]} ${t.seconds}` },
      effectIcon(effect),
      element("span", { textContent: name }),
    );
    button.addEventListener("click", () => add(effect));
    return button;
  }

  function choices(t) {
    if (timers.length >= MOST_TIMERS) return [element("p", { textContent: t.timersFull })];
    const effects = Object.keys(EFFECTS);
    return GROUPS.flatMap(([group, first, last]) => {
      const all = effects.slice(effects.indexOf(first), effects.indexOf(last) + 1);
      const left = all.filter((effect) => effect === "own" || !timers.some((t) => t.effect === effect));
      if (left.length === 0) return [];
      return [
        element("h4", { textContent: t[group] }),
        element("div", { className: "choices" }, ...left.map((effect) => choice(effect, t))),
      ];
    });
  }

  function update(item, timer) {
    for (const [input, value] of [
      [item.querySelector("[type=number]"), timer.seconds],
      [item.querySelector("[type=text]"), timer.name],
    ]) {
      if (input && input !== document.activeElement) input.value = value;
    }
    for (const input of item.querySelectorAll("[type=range]")) {
      showSlider(input, timer[input.dataset.value]);
    }
    item.querySelector(`[type=radio][value=${timer.color}]`).checked = true;
    item.querySelector(".action").hidden = !timer.place;
  }

  return {
    render(settings, t) {
      ({ timers } = settings);
      const wanted = [settings.language, ...timers.map((timer) => timer.effect)].join();
      if (made !== wanted) {
        made = wanted;
        list.replaceChildren(...timers.map((timer, index) => card(timer, index, t)));
        more.replaceChildren(...choices(t));
      }
      timers.forEach((timer, index) => update(list.children[index], timer));
    },
    /** Opens what belongs to the look of a timer. */
    open(index) {
      const item = list.children[index];
      item.querySelector("details").open = true;
      item.scrollIntoView({ block: "nearest", behavior: "smooth" });
    },
  };
}
