/** How the hatchet of the Huntress flies, as measured in the game, version 10.3.2,
    without add-ons. In metres, seconds and degrees. */
const HATCHET = {
  /** It starts this far below the eye. */
  below: 0.207,
  fall: 6.3,
  /** As soon as she can throw, and at full charge. Between the two, both numbers change
      evenly. That part wasn't measured. */
  weak: { speed: 25, up: 3.7 },
  full: { speed: 40, up: 0 },
};
/** How long the hatchet gets faster, in milliseconds. It ends at full charge. */
const CHARGING = 1000;
/** How fast a survivor runs. */
const RUN = 4;
/** What the three marks stand for, and how wide they are, in percent of the screen
    height. */
const MARKS = [
  [8, 3.6],
  [16, 2.2],
  [24, 1],
];
const THIN = 0.24;
const SIDE = 3;

const radians = (degrees) => (degrees * Math.PI) / 180;

/** The parts of this crosshair as in `crosshair-shape.js`, for a throw that the player
    holds for `time` milliseconds. Its places don't change with `size`. */
export function landing({ size, sides, fov, charge }, time) {
  const done = Math.min(1, Math.max(0, 1 - (charge - time) / CHARGING));
  const { weak, full } = HATCHET;
  const speed = weak.speed + (full.speed - weak.speed) * done;
  const up = radians(weak.up + (full.up - weak.up) * done);
  // A place that is as far from the middle as from the eye would be here. The game's
  // picture is 16 to 9.
  const far = ((800 / 9 / Math.tan(radians(fov / 2))) * 100) / size;
  const at = (metres) => {
    const fallen = (HATCHET.fall * metres) / (2 * (speed * Math.cos(up)) ** 2);
    return far * (HATCHET.below / metres - Math.tan(up) + fallen);
  };
  const [near, middle, last] = MARKS.map(([metres]) => at(metres));
  const bars = MARKS.map(([metres, width]) => [0, at(metres), width, THIN]);
  const [top, bottom] = [Math.min(near, middle), last];
  bars.push([0, (top + bottom) / 2, THIN, bottom - top]);
  // The survivor is as far ahead at every distance, because both fly and run evenly.
  const ahead = (far * RUN) / speed;
  const ways = sides ? [-1, 1] : [];
  for (const way of ways) bars.push([way * ahead, middle, THIN, SIDE]);
  return { bars, arrows: ways.map((way) => [way * (ahead - 0.9), middle, -way]) };
}
