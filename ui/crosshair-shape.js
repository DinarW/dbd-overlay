const THIN = 0.2;
/** The parts of each shape in percent of the screen height, as seen from its
    middle. A bar is [x, y, width, height] with the place of its own middle. A
    circle is [radius, width of its line], and filled without the second. The
    space for each shape is in `crosshair.rs`. */
const SHAPES = {
  dot: { circles: [[0.32]] },
  cross: {
    bars: [
      [-1.05, 0, 1, THIN],
      [1.05, 0, 1, THIN],
      [0, -1.05, THIN, 1],
      [0, 1.05, THIN, 1],
    ],
  },
  circle: { circles: [[1.4, THIN], [0.22]] },
  line: {
    bars: [
      [0, -2.1, THIN, 2.8],
      [0, 2.1, THIN, 2.8],
    ],
    circles: [[0.26]],
  },
  steps: {
    bars: [
      [0, 2, 2, THIN],
      [0, 4, 1.5, THIN],
      [0, 6, 1, THIN],
    ],
    circles: [[0.28]],
  },
};
/** Around every part, so it can be seen over snow too. */
const EDGE = 0.09;

export const CROSSHAIR_SHAPES = Object.keys(SHAPES);

function part(name, values) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(values)) node.setAttribute(key, value);
  return node;
}

/** Draws a crosshair in the middle of an svg element. `unit` is how many CSS
    pixels one percent has. Everything lies on whole pixels of the screen, so
    that thin lines are sharp. */
export function drawCrosshair(svg, shape, unit) {
  const scale = window.devicePixelRatio;
  const space = svg.getBoundingClientRect();
  const [width, height] = [space.width, space.height].map((side) => Math.round(side * scale));
  const pixels = (percent) => percent * unit * scale;
  // The middle is between two pixels.
  const even = (percent) => Math.max(2, 2 * Math.round(pixels(percent) / 2));
  const edge = Math.max(1, Math.round(pixels(EDGE)));
  const { bars = [], circles = [] } = SHAPES[shape];
  const [edges, parts] = [[], []];
  for (const [x, y, w, h] of bars) {
    const [wide, high] = [even(w), even(h)];
    const [left, top] = [Math.round(pixels(x)) - wide / 2, Math.round(pixels(y)) - high / 2];
    parts.push(part("rect", { x: left, y: top, width: wide, height: high }));
    edges.push(
      part("rect", { x: left - edge, y: top - edge, width: wide + 2 * edge, height: high + 2 * edge }),
    );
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
}
