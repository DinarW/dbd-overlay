import { texts } from "./i18n.js";
import { portrait, streakName } from "./streak-names.js";
import { element } from "./widget.js";

/** How long a list stands still before it moves on to the next killer. */
const REST = 2200;

/** Makes the list with the streaks of the other killers, which shows between matches. */
export function createOtherKillers() {
  const list = element("div", "list");
  const face = element("div", "face", list);
  const node = element("div", "widget other-killers", face);
  /** What the list was made from. */
  let drawn = null;
  let first = 0;

  function fill(killers, rows, { settings, streaks }) {
    const t = texts(settings.language);
    const lines = killers.map((id) => {
      const { now, best } = streaks.streaks[id];
      const name = element("span", "name", streakName(id, settings.language, t));
      const record = element("small", "", t.best, element("b", "", best));
      return element("div", "killer", element("i", "", portrait(id)), name, element("b", "", now), record);
    });
    // After the last killer, the first ones follow.
    const again = killers.length > rows ? lines.slice(0, rows).map((line) => line.cloneNode(true)) : [];
    list.replaceChildren(...lines, ...again);
    first = 0;
    list.style.setProperty("--first", first);
  }

  function goTo(row, glides) {
    first = row;
    list.classList.toggle("glides", glides);
    list.style.setProperty("--first", first);
  }

  function moveOn({ killers, rows, still }) {
    if (still || killers.length <= rows) return;
    if (first === killers.length) {
      goTo(0, false);
      // The browser has to notice that it went back.
      void list.offsetWidth;
    }
    goTo(first + 1, true);
  }

  let shown = null;
  const timer = setInterval(() => {
    if (!node.isConnected) clearInterval(timer);
    else if (shown && node.checkVisibility()) moveOn(shown);
  }, REST);

  return {
    node,
    /** `values` is its part of what the app told last, `state`. */
    show(values, state) {
      const { settings, streaks } = state;
      const { color, opacity, motion, ground } = settings.widgets[values.beside];
      shown = { ...values, still: motion === "off" };
      node.dataset.color = color;
      node.style.setProperty("--opacity", opacity / 100);
      node.style.setProperty("--at", values.right ? 1 : 0);
      node.style.setProperty("--rows", values.rows);
      node.classList.toggle("clear", !ground);
      node.classList.toggle("still", shown.still);
      const numbers = values.killers.map((id) => [id, streaks.streaks[id].now, streaks.streaks[id].best]);
      const next = JSON.stringify([settings.language, values.rows, numbers]);
      if (next !== drawn) fill(values.killers, values.rows, state);
      drawn = next;
    },
  };
}
