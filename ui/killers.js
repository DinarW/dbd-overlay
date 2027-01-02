import { CROSSHAIR_SHAPES, createThrow, drawCrosshair } from "./crosshair-shape.js";
import { effectIcon } from "./effects.js";
import { showSlider } from "./slider.js";

const $ = (selector) => document.querySelector(selector);

/** The killers to choose from and the shape that suits their power.
    `crosshair.rs` has the same. */
const KILLERS = {
  huntress: "landing",
  springtrap: "steps",
  clown: "steps",
  plague: "steps",
  unknown: "steps",
  krasue: "steps",
  art: "cross",
  trickster: "cross",
  deathslinger: "cross",
  jason: "cross",
  singularity: "cross",
  artist: "line",
  pyramid_head: "line",
  nemesis: "line",
  xenomorph: "line",
  dracula: "line",
  other: "cross",
};
/** How long they charge a throw, in milliseconds. Only these crosshairs can
    follow it. `crosshair.rs` has the same. */
const CHARGES = {
  huntress: 1900,
  springtrap: 1000,
};
/** What the small picture of the landing places is drawn with, at the start of a throw. */
const SAMPLE = { size: 130, sides: true, fov: 103, charge: 1900 };
const COLORS = ["white", "violet", "blue", "green", "orange", "red"];
/** How far the crosshair can be moved, in thousandths of the screen height. */
const FARTHEST = 200;
/** The part of the screen that the preview shows, in the same measure. */
const PREVIEW = 480;

const inside = (value) => Math.round(Math.max(-FARTHEST, Math.min(FARTHEST, value)));

function radio(name, value) {
  return Object.assign(document.createElement("input"), { type: "radio", name, value });
}

/** The tab with the crosshairs. `change` gets the settings that are new. */
export function createKillers(change) {
  let settings = null;
  let look = null;
  /** The language that the list was made for. */
  let made = null;
  const aim = $("#aim");
  const drawing = $("#aim > svg");
  const held = createThrow(drawing);
  /** When the player started to try a throw on the preview. */
  let trying = null;

  const set = (values) =>
    change({ crosshairs: { ...settings.crosshairs, [settings.killer]: { ...look, ...values } } });
  const move = (x, y) => set({ x: inside(x), y: inside(y) });

  /** Follows the pointer from the point where it took hold of the preview. */
  aim.addEventListener("pointerdown", (event) => {
    if (event.button === 2) tryThrow(event);
    if (event.button !== 0) return;
    aim.setPointerCapture(event.pointerId);
    const from = look;
    const thousandths = PREVIEW / aim.clientHeight;
    const follow = ({ clientX, clientY }) =>
      move(
        from.x + (clientX - event.clientX) * thousandths,
        from.y + (clientY - event.clientY) * thousandths,
      );
    aim.addEventListener("pointermove", follow);
    aim.addEventListener("lostpointercapture", () => aim.removeEventListener("pointermove", follow), {
      once: true,
    });
  });
  function tryThrow(event) {
    if (!look.follows && look.shape !== "landing") return;
    aim.setPointerCapture(event.pointerId);
    trying = performance.now();
    drawLook();
    const end = () => {
      trying = null;
      drawLook();
    };
    aim.addEventListener("lostpointercapture", end, { once: true });
  }
  aim.addEventListener("keydown", (event) => {
    const by = event.shiftKey ? 10 : 1;
    const ways = { ArrowLeft: [-by, 0], ArrowRight: [by, 0], ArrowUp: [0, -by], ArrowDown: [0, by] };
    const way = ways[event.key];
    if (!way) return;
    event.preventDefault();
    move(look.x + way[0], look.y + way[1]);
  });
  $("#to-middle").addEventListener("click", () => move(0, 0));
  for (const name of ["size", "opacity"]) {
    $(`#crosshair-${name}`).addEventListener("input", ({ target }) => set({ [name]: Number(target.value) }));
  }

  $("#crosshair-follows").addEventListener("change", ({ target }) => set({ follows: target.checked }));
  $("#crosshair-sides").addEventListener("change", ({ target }) => set({ sides: target.checked }));
  $("#crosshair-fov").addEventListener("input", ({ target }) => set({ fov: Number(target.value) }));
  $("#crosshair-charge").addEventListener("input", ({ target }) => set({ charge: Number(target.value) }));

  for (const shape of CROSSHAIR_SHAPES) {
    const label = document.createElement("label");
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", "crosshair");
    svg.dataset.shape = shape;
    label.append(radio("crosshair-shape", shape), svg);
    $("#crosshair-shapes").append(label);
  }
  $("#crosshair-shapes").addEventListener("change", ({ target }) => set({ shape: target.value }));
  for (const color of COLORS) {
    const input = radio("crosshair-color", color);
    input.dataset.color = color;
    $("#crosshair-colors").append(input);
  }
  $("#crosshair-colors").addEventListener("change", ({ target }) => set({ color: target.value }));

  function choice(killer, t) {
    const button = Object.assign(document.createElement("button"), { type: "button" });
    button.dataset.killer = killer;
    const name = Object.assign(document.createElement("span"), { textContent: t.killers[killer] });
    button.append(effectIcon(killer), name);
    // Choosing the current one again takes the crosshair away.
    button.addEventListener("click", () => change({ killer: killer === settings.killer ? null : killer }));
    return button;
  }

  function translate(t) {
    if (made === settings.language) return;
    made = settings.language;
    for (const input of document.querySelectorAll("#crosshair-colors input")) {
      input.title = t.colors[input.value];
      input.setAttribute("aria-label", t.colors[input.value]);
    }
    for (const input of document.querySelectorAll("#crosshair-shapes input")) {
      input.parentElement.title = t.shapes[input.value];
      input.setAttribute("aria-label", t.shapes[input.value]);
    }
    $("#killers").replaceChildren(...Object.keys(KILLERS).map((killer) => choice(killer, t)));
  }

  function renderLook(t) {
    $("#crosshair-of").textContent = t.killers[settings.killer];
    for (const name of ["size", "opacity"]) showSlider($(`#crosshair-${name}`), look[name]);
    $(`#crosshair-shapes [value=${look.shape}]`).checked = true;
    $(`#crosshair-colors [value=${look.color}]`).checked = true;
    $("#to-middle").disabled = look.x === 0 && look.y === 0;
    for (const svg of document.querySelectorAll("#crosshair-shapes svg")) {
      const { shape } = svg.dataset;
      const lands = shape === "landing";
      drawCrosshair(svg, { ...SAMPLE, shape }, lands ? 1.9 : shape === "steps" ? 2.4 : 4, 0);
      svg.parentElement.hidden = lands && settings.killer !== "huntress";
    }
    const lands = look.shape === "landing";
    $("#aim-hint").hidden = lands;
    $("#landing").hidden = !lands;
    $("#crosshair-sides").checked = look.sides;
    showSlider($("#crosshair-fov"), look.fov, `${look.fov}°`);
    $("#follow").hidden = !(settings.killer in CHARGES);
    $("#crosshair-follows").checked = look.follows;
    $("#follow-hint").hidden = lands;
    $("#charge").hidden = !look.follows && !lands;
    const seconds = { style: "unit", unit: "second", minimumFractionDigits: 2 };
    const time = (look.charge / 1000).toLocaleString(settings.language, seconds);
    showSlider($("#crosshair-charge"), look.charge, time);
    drawLook();
  }

  function drawLook() {
    const height = aim.clientHeight;
    drawing.dataset.color = look.color;
    drawing.style.opacity = look.opacity / 100;
    drawing.style.translate = `${(look.x / PREVIEW) * height}px ${(look.y / PREVIEW) * height}px`;
    const unit = (height / PREVIEW) * 10 * (look.size / 100);
    drawCrosshair(drawing, look, unit);
    held.stop();
    if (trying !== null) held.play(look, unit, trying);
  }

  return {
    render(newSettings, t) {
      settings = newSettings;
      translate(t);
      const { killer } = settings;
      for (const button of document.querySelectorAll("#killers button")) {
        button.setAttribute("aria-pressed", button.dataset.killer === killer);
      }
      $("#crosshair-look").hidden = !killer;
      if (!killer) return;
      const start = {
        shape: KILLERS[killer],
        size: 100,
        opacity: 100,
        color: "white",
        x: 0,
        y: 0,
        follows: false,
        charge: CHARGES[killer] ?? 0,
        sides: true,
        fov: 103,
      };
      look = settings.crosshairs[killer] ?? start;
      renderLook(t);
    },
  };
}
