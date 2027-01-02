import { createThrow, drawCrosshair } from "./crosshair-shape.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** How long a crosshair that waits for a throw shows that it is switched on. */
const HELLO = 1200;

const drawing = document.querySelector("#crosshair");
const held = createThrow(drawing);
let shown = null;
/** When the throw on the screen started. */
let started = 0;
let hello = null;

function draw() {
  if (!shown) return;
  const unit = shown.unit * window.innerHeight;
  drawCrosshair(drawing, shown, unit);
  if (shown.throw !== null) held.play(shown, unit, started);
}

function render({ crosshair }) {
  const before = drawing.dataset.on === "true";
  drawing.dataset.on = crosshair !== null;
  drawing.classList.toggle("shown", crosshair !== null && !crosshair.waits);
  held.stop();
  // The old one stays as it is while it fades out.
  if (!crosshair || (crosshair.waits && before)) return;
  hello?.cancel();
  if (crosshair.throw !== null && crosshair.throw !== shown?.throw) started = performance.now();
  shown = crosshair;
  drawing.dataset.color = shown.color;
  const opacity = shown.opacity / 100;
  drawing.style.setProperty("--opacity", opacity);
  draw();
  if (shown.waits) hello = drawing.animate({ opacity: [opacity, opacity, 0] }, HELLO);
}

// The window gets its new size a moment before or after the new state.
window.addEventListener("resize", draw);
await listen("state", (event) => render(event.payload));
render(await invoke("get_state"));
