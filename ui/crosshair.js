import { drawCrosshair } from "./crosshair-shape.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const drawing = document.querySelector("#crosshair");
let shown = null;

function draw() {
  if (shown) drawCrosshair(drawing, shown.shape, shown.unit * window.innerHeight);
}

function render({ crosshair }) {
  drawing.classList.toggle("shown", crosshair !== null);
  // The old one stays while it fades out.
  if (!crosshair) return;
  shown = crosshair;
  drawing.dataset.color = shown.color;
  drawing.style.setProperty("--opacity", shown.opacity / 100);
  draw();
}

// The window gets its new size a moment before or after the new state.
window.addEventListener("resize", draw);
await listen("state", (event) => render(event.payload));
render(await invoke("get_state"));
