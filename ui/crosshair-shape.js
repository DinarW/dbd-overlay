const THIN = 0.2;
/** The parts of each shape in percent of the screen height, as seen from its
    middle. A bar is [x, y, width, height] with the place of its own middle. A
    circle is [radius, width of its line], and filled without the second. `side`
    is how far the marks of a throw are from the middle once they have closed
    in. The space for each shape is in `crosshair.rs`. */
const SHAPES = {
  dot: { circles: [[0.32]], side: 0.9 },
  cross: {
    bars: [
      [-1.05, 0, 1, THIN],
      [1.05, 0, 1, THIN],
      [0, -1.05, THIN, 1],
      [0, 1.05, THIN, 1],
    ],
    side: 2,
  },
  circle: { circles: [[1.4, THIN], [0.22]], side: 2 },
  line: {
    bars: [
      [0, -2.1, THIN, 2.8],
      [0, 2.1, THIN, 2.8],
    ],
    circles: [[0.26]],
    side: 0.9,
  },
  steps: {
    bars: [
      [0, 2, 2, THIN],
      [0, 4, 1.5, THIN],
      [0, 6, 1, THIN],
    ],
    circles: [[0.28]],
    side: 0.9,
  },
};
/** Around every part, so it can be seen over snow too. */
const EDGE = 0.09;
/** The height of the marks of a throw, and the way that they close in. */
const MARK = 1.3;
const WAY = 2.6;

export const CROSSHAIR_SHAPES = Object.keys(SHAPES);

function part(name, values) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(values)) node.setAttribute(key, value);
  return node;
}

/** Draws a crosshair in the middle of an svg element. `unit` is how many CSS
    pixels one percent has. `follows` adds the marks of a throw, closed in.
    Everything lies on whole pixels of the screen, so that thin lines are
    sharp. */
export function drawCrosshair(svg, shape, unit, follows = false) {
  const scale = window.devicePixelRatio;
  const space = svg.getBoundingClientRect();
  const [width, height] = [space.width, space.height].map((side) => Math.round(side * scale));
  const pixels = (percent) => percent * unit * scale;
  // The middle is between two pixels.
  const even = (percent) => Math.max(2, 2 * Math.round(pixels(percent) / 2));
  const edge = Math.max(1, Math.round(pixels(EDGE)));
  const { bars = [], circles = [], side } = SHAPES[shape];
  const [edges, parts] = [[], []];
  function bar([x, y, w, h]) {
    const [wide, high] = [even(w), even(h)];
    const [left, top] = [Math.round(pixels(x)) - wide / 2, Math.round(pixels(y)) - high / 2];
    return [
      part("rect", { x: left - edge, y: top - edge, width: wide + 2 * edge, height: high + 2 * edge }),
      part("rect", { x: left, y: top, width: wide, height: high }),
    ];
  }
  for (const values of bars) {
    const [around, inner] = bar(values);
    edges.push(around);
    parts.push(inner);
  }
  for (const [radius, line] of circles) {
    const [r, wide] = [Math.max(1, pixels(radius)), line ? even(line) : 0];
    const look = line ? "ring" : "disc";
    parts.push(part("circle", { r, "stroke-width": wide, class: look }));
    edges.push(part("circle", { r: line ? r : r + edge, "stroke-width": wide + 2 * edge, class: look }));
  }
  const group = part("g", { class: "edge" });
  group.append(...edges);
  svg.setAttribute("viewBox", `${-(width >> 1)} ${-(height >> 1)} ${width} ${height}`);
  svg.replaceChildren(group, ...parts);
  if (!follows) return;
  for (const way of [-1, 1]) {
    const mark = part("g", { class: "mark", "data-way": way * pixels(WAY) });
    const [around, inner] = bar([way * side, 0, THIN, MARK]);
    around.setAttribute("class", "edge");
    mark.append(around, inner);
    svg.append(mark);
  }
}

/** Moves the marks of a crosshair in and changes its color once the throw is at
    full charge. */
export function createThrow(svg) {
  let timer = null;
  const stop = () => clearTimeout(timer);
  return {
    stop,
    /** Goes on with a throw that started at this time. The crosshair was just
        drawn. */
    play({ color, charge }, started) {
      stop();
      const passed = performance.now() - started;
      for (const mark of svg.querySelectorAll(".mark")) {
        const apart = { transform: `translateX(${mark.dataset.way}px)` };
        mark.animate([apart, { transform: "none" }], charge).currentTime = passed;
      }
      const charged = () => {
        svg.dataset.color = color === "green" ? "white" : "green";
      };
      if (passed >= charge) charged();
      else timer = setTimeout(charged, charge - passed);
    },
  };
}
