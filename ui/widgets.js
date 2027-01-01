import { createWidget } from "./widget.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** The widgets on the screen by their kind. */
const onScreen = new Map();

/** Whether the settings were open when the widgets were last drawn. */
let wasOpen = false;

function render({ settings, settings_open, widgets, streaks }) {
  document.documentElement.lang = settings.language;
  // The window is another one beside the settings, so all places in it change.
  const sameWindow = settings_open === wasOpen;
  wasOpen = settings_open;

  for (const [kind, { node }] of onScreen) {
    if (widgets.some((shown) => shown.kind === kind)) continue;
    onScreen.delete(kind);
    node.classList.add("gone");
    setTimeout(() => node.remove(), 200);
  }
  for (const shown of widgets) {
    let widget = onScreen.get(shown.kind);
    widget?.node.classList.toggle("glides", sameWindow);
    if (!widget) {
      widget = createWidget(shown.kind);
      onScreen.set(shown.kind, widget);
      document.body.append(widget.node);
    }
    for (const name of ["x", "y", "unit"]) widget.node.style.setProperty(`--${name}`, shown[name]);
    widget.show(shown, streaks, settings.language);
  }
}

await listen("state", (event) => render(event.payload));
render(await invoke("get_state"));
