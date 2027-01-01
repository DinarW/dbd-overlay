import { effectIcon } from "./effects.js";
import { timerName } from "./i18n.js";
import { makeMovable, WHOLE } from "./movable.js";

/** The small screen on which the player moves the timers. `move` gets the place
    in the list of the timer and its new place on the screen, as in `timers.rs`.
    `choose` gets the first one when it was only clicked. */
export function createTimerScreen(box, move, choose) {
  /** What the pictures were made for. */
  let made = null;
  let shown = [];

  function createChip({ effect }, index) {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.append(effectIcon(effect));
    makeMovable(box, chip, {
      place: () => shown[index],
      move: (place) => move(index, place),
      choose: () => choose(index),
    });
    return chip;
  }

  return {
    /** `places` are those of all timers, from the app. */
    render({ timers, timer_seconds }, places, t) {
      box.classList.toggle("with-seconds", timer_seconds);
      const wanted = timers.map((timer) => timer.effect).join();
      if (made !== wanted) {
        made = wanted;
        for (const chip of box.querySelectorAll("button")) chip.remove();
        box.append(...timers.map(createChip));
      }
      // The app answers a moment later, so a new place is shown at once.
      shown = timers.map((timer, index) => timer.place ?? places[index] ?? { x: WHOLE / 2, y: WHOLE / 2 });
      [...box.querySelectorAll("button")].forEach((chip, index) => {
        const timer = timers[index];
        chip.setAttribute("aria-label", `${t.move}: ${timerName(timer, t)}`);
        chip.title = timerName(timer, t);
        chip.dataset.color = timer.color;
        for (const [property, value] of [
          ["--x", shown[index].x / WHOLE],
          ["--y", shown[index].y / WHOLE],
          ["--timer-size", timer.size / 100],
          ["--timer-opacity", timer.opacity / 100],
        ]) {
          chip.style.setProperty(property, value);
        }
      });
    },
  };
}
