/** What changes something in the game while the player drags it: the sliders, the small
    screens with things to move, and the crosshair. How long a throw takes shows nowhere. */
const HOLDABLE = ".sliders:not(#charge) > label, .screen:has(> button), #aim";
/** In pixels. Less is a click. */
const LEAST = 3;

/** While the player drags such a thing, the settings let them see the game with all that
    the overlay shows there. `tell` hears when that starts and ends. */
export function createSeeThrough(tell) {
  /** What is held, and where the pointer took hold of it. */
  let held = null;
  let start = null;

  function follow({ buttons, clientX, clientY }) {
    if (!start) return;
    // Another window may have got the release of the button.
    if (buttons === 0) return end();
    if (held || Math.hypot(clientX - start.x, clientY - start.y) <= LEAST) return;
    held = start.item;
    held.classList.add("held");
    document.body.classList.add("see-through");
    tell(true);
  }

  function end() {
    start = null;
    if (!held) return;
    held.classList.remove("held");
    document.body.classList.remove("see-through");
    held = null;
    tell(false);
  }

  document.addEventListener("pointerdown", ({ button, target, clientX, clientY }) => {
    const item = button === 0 && target.closest?.(HOLDABLE);
    // Beside the things on a small screen, there is nothing to hold.
    if (item && !target.matches(".screen")) start = { item, x: clientX, y: clientY };
  });
  document.addEventListener("pointermove", follow);
  for (const name of ["pointerup", "pointercancel"]) document.addEventListener(name, end);

  return { end };
}
