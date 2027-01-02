import { texts } from "./i18n.js";
import { createNumber, element } from "./widget.js";

/** Width and height of each look, as in widgets.rs. */
export const DUEL_SPACE = {
  plates: [44, 9.6],
  edge: [26, 11.4],
  strip: [54, 4.2],
};

/** In tenths of a second, as in duel.rs. */
const LONGEST_CHASE = 35999;
const TENTH = 100;
/** Tenths that are left when a chase gets close to the one it has to beat. */
const NEAR = 100;

/** Shows tenths of a second as 1:02.4. */
function createClock() {
  const [whole, tenth] = [document.createTextNode(""), document.createTextNode("")];
  return {
    // All digits are equally wide, and the point between them isn't.
    node: element("b", "time", whole, element("i", "", "."), tenth),
    show(tenths) {
      const seconds = Math.floor(tenths / 10);
      whole.data = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
      tenth.data = tenths % 10;
    },
  };
}

/** How far a chase is from the other one, such as −12.3 or +0.4. */
const gapText = (gap) => `${gap > 0 ? "+" : "−"}${(Math.abs(gap) / 10).toFixed(1)}`;

/** What one player has on the panel. */
function createSide() {
  const name = element("p", "name");
  const clock = createClock();
  const gap = element("span", "gap");
  const points = createNumber("points");
  return { name, clock, time: clock.node, gap, points, way: element("i", "way") };
}

function createScore(sides) {
  const [one, other] = sides.map(({ points }) => points.node);
  return element("div", "score", one, element("i", "colon", ":"), other);
}

/** How the parts stand in each look. */
const LOOKS = {
  plates: (sides, label) => [
    ...sides.map(({ name, time, gap, way }) =>
      element("div", "side", element("div", "plate", name, time, way), gap),
    ),
    element("div", "middle", label, createScore(sides)),
  ],
  edge: (sides, label) => [
    ...sides.map(({ name, time, points, way }) => element("div", "side", name, time, points.node, way)),
    element("div", "foot", label, ...sides.map(({ gap }) => gap)),
  ],
  // There is only room for one of the small texts.
  strip: (sides, label) => [
    ...sides.map(({ name, time, way }) => element("div", "side", name, time, way)),
    element("div", "middle", ...sides.map(({ gap }) => gap), label, createScore(sides)),
  ],
};

/** What the players are called on the screen. */
export const playerNames = (names, t) =>
  names.map((name, index) => name.trim() || `${t.player} ${index + 1}`);

/** The panel of the 1v1 timer. Like the other panels, it needs --p. */
export function createDuelPanel() {
  const node = element("div", "widget");
  node.dataset.kind = "duel";
  const sides = [createSide(), createSide()];
  const label = element("p", "label");
  let look = null;
  let duel = null;
  /** The clock that runs, and when it would have been at zero. */
  let run = null;
  let zero = 0;
  let next = 0;

  function showTime(index, tenths) {
    const { clock, time, gap, way } = sides[index];
    const other = duel.chases[1 - index];
    const isChased = duel.clock !== null && index === duel.runner;
    clock.show(tenths);
    // The first chase of a round has nothing to beat. After the round, only the
    // longer one shows by how much.
    const isCompared = other !== null && (isChased || tenths > other);
    const left = other - tenths;
    gap.textContent = gapText(-left);
    gap.hidden = !isCompared || left === 0;
    way.style.setProperty("--way", isCompared && other > 0 ? Math.min(1, tenths / other) : 0);
    for (const { classList } of [time.closest(".side"), gap]) {
      classList.toggle("near", isCompared && left > 0 && left <= NEAR);
      classList.toggle("ahead", isCompared && left < 0);
    }
  }

  function tick() {
    clearTimeout(next);
    if (!duel.clock) return;
    const passed = performance.now() - zero;
    showTime(duel.runner, Math.min(LONGEST_CHASE, Math.floor(passed / TENTH)));
    // Nothing is drawn for a panel that is gone.
    if (node.isConnected) next = setTimeout(tick, TENTH - (passed % TENTH));
  }

  function build(wanted) {
    look = wanted;
    node.replaceChildren(element("div", `face duel-${look}`, ...LOOKS[look](sides, label)));
    const [width, height] = DUEL_SPACE[look];
    node.style.setProperty("--w", width);
    node.style.setProperty("--h", height);
  }

  function showLabel({ chases, winner, round }, t) {
    const isDraw = chases[0] !== null && chases[0] === chases[1];
    label.textContent = winner !== null ? t.setWon : isDraw ? t.draw : `${t.round} ${round}`;
  }

  return {
    node,
    /** `values` is its part of the settings. */
    show(values, { settings, duel: shown }) {
      const t = texts(settings.language);
      duel = shown;
      if (values.look !== look) build(values.look);
      node.dataset.color = values.color;
      node.style.setProperty("--opacity", values.opacity / 100);
      node.style.setProperty("--at", values.place.x / 1000);
      node.classList.toggle("clear", !values.ground);
      if (duel.clock && duel.clock.run !== run) zero = performance.now() - duel.clock.millis;
      run = duel.clock?.run ?? null;

      const { chases, clock, runner, winner } = duel;
      const isOver = chases.every((chase) => chase !== null);
      showLabel(duel, t);
      node.classList.toggle("set-over", winner !== null);
      const names = playerNames(settings.duel.names, t);
      sides.forEach(({ name, time, points }, index) => {
        name.textContent = names[index];
        points.show(duel.points[index]);
        showTime(index, chases[index] ?? 0);
        const { classList } = time.closest(".side");
        classList.toggle("live", clock !== null && index === runner);
        classList.toggle("next", clock === null && index === runner && winner === null);
        classList.toggle("idle", chases[index] === null && (clock === null || index !== runner));
        classList.toggle("won", isOver && chases[index] > chases[1 - index]);
        classList.toggle("lost", isOver && chases[index] < chases[1 - index]);
      });
      tick();
    },
  };
}
