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

/** The buttons that wait for a new key. `save` gets the setting's name and the
    key. `pause` switches the overlay's own keys off meanwhile. */
export function createKeyButtons(buttons, { save, pause }) {
  /** The setting that waits for a key press: "map_key", "settings_key" or null. */
  let waiting = null;
  let shown = null;

  function render(settings, t) {
    shown = [settings, t];
    for (const button of buttons) {
      const { key } = button.dataset;
      const text = key === waiting ? t.pressKey : chordText(settings[key], t);
      button.classList.toggle("waiting", key === waiting);
      const caps = key === waiting ? [text] : text.split(" + ");
      button.replaceChildren(
        ...caps.map((cap) => Object.assign(document.createElement("kbd"), { textContent: cap })),
      );
      button.setAttribute("aria-label", `${key === "map_key" ? t.mapKey : t.settingsKey}: ${text}`);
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

  for (const button of buttons) {
    button.addEventListener("click", () => start(button.dataset.key));
    // Space and Enter press a focused button when released.
    button.addEventListener("keyup", (event) => event.preventDefault());
  }
  // Leaving the window while it waits would leave the settings key switched off.
  window.addEventListener("blur", stop);

  return { render, press };
}
