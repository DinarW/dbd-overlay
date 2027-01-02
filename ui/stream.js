/* Shows the overlay's windows where they are on the player's screen. See stream.rs. */
const screen = document.querySelector("#screen");

/** In the order in which they lie over each other. */
const PANES = ["map", "timers", "widgets", "crosshair"];

let scene = null;
const listeners = [];

/** For stream-window.js. */
window.scenes = {
  state: () => scene.state,
  listen: (tell) => listeners.push(tell),
};

const frames = new Map();

/** Puts a window to its place. Its page has the size that it also has in the app, and
    fades out by itself when the window goes away. */
function place(name, spot) {
  if (!spot) return;
  let frame = frames.get(name);
  const isNew = !frame;
  if (isNew) {
    frame = document.createElement("iframe");
    frames.set(name, frame);
  }
  const [left, top, width, height] = [spot.x, spot.y, spot.width, spot.height].map(
    (pixels) => `${pixels / scene.scale}px`,
  );
  const sameSize = frame.style.width === width && frame.style.height === height;
  frame.classList.toggle("glides", sameSize && name !== "crosshair");
  Object.assign(frame.style, { left, top, width, height });
  if (isNew) {
    frame.src = `${name}.html`;
    screen.append(frame);
    // The later ones belong in front.
    for (const other of PANES) if (frames.has(other)) frames.get(other).style.zIndex = PANES.indexOf(other);
  }
}

function fit() {
  if (!scene) return;
  const width = scene.width / scene.scale;
  const height = scene.height / scene.scale;
  Object.assign(screen.style, { width: `${width}px`, height: `${height}px` });
  screen.style.scale = Math.min(window.innerWidth / width, window.innerHeight / height);
}
window.addEventListener("resize", fit);

// The browser connects again by itself once the app is back.
const scenes = new EventSource("scenes");
scenes.addEventListener("message", ({ data }) => {
  scene = JSON.parse(data);
  screen.classList.remove("lost");
  fit();
  for (const name of PANES) place(name, scene.panes[name]);
  for (const tell of listeners) tell(scene.state);
});
scenes.addEventListener("error", () => screen.classList.add("lost"));
