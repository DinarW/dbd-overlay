import { chordText } from "./i18n.js";

/** What to print on the button. Russian letters fall back to the Latin key name. */
function labelFor(event) {
  if (/^[\x21-\x7e]$/.test(event.key) && !event.shiftKey) return event.key.toUpperCase();
  if (/^Key[A-Z]$/.test(event.code)) {
    return /^[a-z]$/i.test(event.key) ? event.key.toUpperCase() : event.code.slice(3);
  }
  return event.code
    .replace(/^Digit/, "")
    .replace(/^Numpad/, "Num ")
    .replace(/^Arrow/, "");
}

const MODIFIER = /^(Control|Shift|Alt|Meta)/;

/** The buttons that wait for a new key, which are all with the class "key".
    Their data-key is the name of what the key does. `save` gets that name and
    the key. `pause` switches the overlay's own keys off meanwhile. */
export function createKeyButtons({ save, pause }) {
  /** The name of the button that waits for a key press, or null. */
  let waiting = null;
  let shown = null;

  /** `actions` has the label and the key of each name. The key can be null. */
  function render(actions, t) {
    shown = [actions, t];
    for (const button of document.querySelectorAll(".key")) {
      const { key } = button.dataset;
      const { label, chord } = actions[key];
      const text = key === waiting ? t.pressKey : chord ? chordText(chord, t) : t.noKey;
      button.classList.toggle("waiting", key === waiting);
      button.classList.toggle("missing", key !== waiting && !chord);
      const caps = key === waiting || !chord ? [text] : text.split(" + ");
      button.replaceChildren(
        ...caps.map((cap) => Object.assign(document.createElement("kbd"), { textContent: cap })),
      );
      button.setAttribute("aria-label", `${label}: ${text}`);
    }
  }

  async function start(key) {
    if (waiting === key) return;
    waiting = key;
    render(...shown);
    await pause(true);
  }

  async function stop() {
    if (!waiting) return;
    waiting = null;
    render(...shown);
    await pause(false);
  }

  /** Takes a key press while a button waits. Returns whether one did. */
  function press(event) {
    if (!waiting) return false;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") stop();
    else if (!event.repeat && !MODIFIER.test(event.code)) set(event);
    return true;
  }

  async function set(event) {
    const { ctrlKey: ctrl, altKey: alt, shiftKey: shift, code } = event;
    const key = waiting;
    waiting = null;
    await save(key, { code, label: labelFor(event), ctrl, alt, shift });
    await pause(false);
  }

  document.addEventListener("click", ({ target }) => {
    const button = target.closest(".key");
    if (button) start(button.dataset.key);
    // The waiting timer may be removed.
    else stop();
  });
  // Space and Enter press a focused button when released.
  document.addEventListener("keyup", (event) => {
    if (event.target.closest?.(".key")) event.preventDefault();
  });
  // Leaving the window while it waits would leave the settings key switched off.
  window.addEventListener("blur", stop);

  return { render, press };
}
