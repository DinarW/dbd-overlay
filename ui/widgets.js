import { createOtherKillers } from "./other-killers.js";
import { createPanel } from "./panels.js";
import { createReminder } from "./reminder.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** What only shows between matches. These are names in what the app tells. */
const EXTRAS = { reminder: createReminder, others: createOtherKillers };

/** The widgets and extras on the screen by their kind. */
const onScreen = new Map();

/** Whether the settings were open when the widgets were last drawn. */
let wasOpen = false;

function render(state) {
  const { settings, settings_open, widgets } = state;
  const extras = Object.keys(EXTRAS).filter((kind) => state[kind]);
  const all = [...widgets, ...extras.map((kind) => ({ ...state[kind], kind }))];
  document.documentElement.lang = settings.language;
  // The window is another one beside the settings, so all places in it change.
  const sameWindow = settings_open === wasOpen;
  wasOpen = settings_open;

  for (const [kind, { node }] of onScreen) {
    if (all.some((shown) => shown.kind === kind)) continue;
    onScreen.delete(kind);
    node.classList.add("gone");
    setTimeout(() => node.remove(), 200);
  }
  for (const shown of all) {
    let widget = onScreen.get(shown.kind);
    widget?.node.classList.toggle("glides", sameWindow);
    if (!widget) {
      widget = EXTRAS[shown.kind]?.() ?? createPanel(shown.kind);
      onScreen.set(shown.kind, widget);
      document.body.append(widget.node);
    }
    for (const name of ["x", "y", "unit"]) widget.node.style.setProperty(`--${name}`, shown[name]);
    widget.show(shown, state);
  }
}

await listen("state", (event) => render(event.payload));
render(await invoke("get_state"));
