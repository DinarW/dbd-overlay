import { texts } from "./i18n.js";
import { isKiller, portrait, streakName } from "./streak-names.js";

/** How long a new best and other changes are shown. */
const CELEBRATION = 4000;
const CHANGE = 1000;
/** Motion that never stops moves 25 times per second. That looks smooth, and less is
    drawn while a game is running than on every picture of a fast screen. */
const STEP = 40;
/** Marks for wins, in groups of five. */
const MOST_MARKS = 25;
const SPARKS = 22;

/** Width and height of each look, as in widgets.rs. */
export const SPACE = {
  edge: [28, 9],
  plates: [28, 12.5],
  strip: [36, 4.4],
  ring: [28, 11],
  scratches: [34, 9.4],
  embers: [26, 11.5],
  line: [37, 4],
};

/** Four marks and one across them. */
const MARKS = [
  "M10 2 14 1 10 60 5 97 4 96Z",
  "M30 6 35 3 30 58 24 99 22 97Z",
  "M51 1 56 2 50 62 45 95 43 95Z",
  "M72 5 76 4 71 60 64 98 62 97Z",
  "M-4 74 -2 69 50 44 96 20 97 23 52 53Z",
];

/** The widgets with motion that never stops. */
const moving = new Set();
let clock = 0;

function step() {
  for (const node of moving) {
    if (!node.isConnected) moving.delete(node);
    else if (node.checkVisibility()) {
      for (const animation of node.getAnimations({ subtree: true })) {
        if (!animation.animationName?.startsWith("idle-")) continue;
        if (animation.playState !== "paused") animation.pause();
        animation.currentTime = performance.now();
      }
    }
  }
  if (moving.size > 0) return;
  clearInterval(clock);
  clock = 0;
}

function keepMoving(node, moves) {
  node.classList.toggle("moves", moves);
  if (!moves) moving.delete(node);
  else {
    moving.add(node);
    clock ||= setInterval(step, STEP);
  }
}

export function element(tag, className, ...children) {
  const node = document.createElement(tag);
  node.className = className;
  node.append(...children);
  return node;
}

function shape(tag, values) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(values)) node.setAttribute(name, value);
  return node;
}

/** A number that rolls to its next value. */
export function createNumber(className) {
  const node = element("span", `number ${className}`);
  let shown = null;
  return {
    node,
    show(value) {
      if (value === shown) return;
      const digits = element("span", shown === null ? "" : value > shown ? "up" : "down");
      digits.textContent = value;
      node.replaceChildren(digits);
      shown = value;
    },
  };
}

/** A small number with its name. */
function createFact() {
  const label = element("small", "");
  const number = element("b", "");
  const node = element("span", "fact", label, number);
  return {
    node,
    show(name, value) {
      node.hidden = value === null;
      label.textContent = name;
      number.textContent = value;
    },
  };
}

const glint = () => element("i", "glint");

/** The parts of a plate, for the look of this name. */
function plate(className, ...children) {
  return element("div", `plate ${className}`, ...children, glint());
}

/** How the parts stand in each look. */
const LOOKS = {
  edge: ({ picture, title, main, versus, facts, bar }) => [
    element("i", "side", glint()),
    picture,
    element(
      "div",
      "text",
      title,
      element("div", "line", element("span", "", main, versus), element("div", "facts", ...facts)),
    ),
    bar,
    element("i", "sweep"),
  ],
  plates({ picture, title, main, versus, facts, names }) {
    facts.forEach((fact, index) => {
      fact.className = `fact plate ${index === 1 ? "last" : ""}`;
      fact.append(glint());
    });
    const first = plate("", names[0], main, element("i", "sweep"));
    return [picture, element("div", "text", title, first, plate("lost", names[1], versus), ...facts)];
  },
  strip: ({ picture, title, main, versus, facts, bar }) => [
    picture,
    title,
    element("div", "box", main, versus),
    element("div", "facts", ...facts),
    bar,
    glint(),
  ],
  ring({ picture, title, main, facts }) {
    const circle = { cx: 50, cy: 50, r: 46.5 };
    const ring = shape("svg", { viewBox: "0 0 100 100" });
    ring.append(shape("circle", circle), shape("circle", { ...circle, class: "filled", pathLength: 100 }));
    const disc = element("div", "disc", picture);
    return [
      element("div", "round", disc, ring, glint(), element("i", "wave")),
      element("div", "text", title, main, element("div", "facts", ...facts)),
    ];
  },
  scratches: ({ title, main, marks, facts }) => [
    main,
    element("div", "text", title, marks, element("div", "facts", ...facts)),
  ],
  embers: ({ title, main, facts, sparks }) => [
    title,
    main,
    element("div", "facts", ...facts),
    element("div", "sparks", ...sparks),
  ],
  line: ({ title, main, versus, facts }) => [title, main, versus, ...facts],
};

/** They look the same every time. */
function createSparks() {
  return Array.from({ length: SPARKS }, (_, index) => {
    const spark = element("i", "spark");
    const values = {
      x: 12 + ((index * 37) % 77),
      size: 0.34 + ((index * 13) % 10) / 22,
      time: 1.8 + ((index * 7) % 10) / 6,
      late: ((index * 17) % 30) / 10,
      drift: ((index * 29) % 7) - 3,
    };
    for (const [name, value] of Object.entries(values)) spark.style.setProperty(`--${name}`, value);
    return spark;
  });
}

function drawMarks(marks, count) {
  const groups = [];
  for (let index = 0; index < count; index += 1) {
    if (index % MARKS.length === 0) {
      const group = shape("svg", { viewBox: "0 0 92 100", preserveAspectRatio: "none" });
      group.style.setProperty("--group", groups.length);
      groups.push(group);
    }
    groups.at(-1).append(shape("path", { d: MARKS[index % MARKS.length] }));
  }
  marks.replaceChildren(...groups);
}

/** Everything on a widget, as it stands in one look. */
function createFace(look) {
  const main = createNumber("main");
  const versus = createNumber("versus");
  const facts = [createFact(), createFact()];
  const title = element("p", "title");
  const picture = element("span", "picture");
  const marks = element("div", "marks");
  const sparks = look === "embers" ? createSparks() : [];
  const names = [element("small", ""), element("small", "")];
  const parts = {
    picture,
    title,
    main: main.node,
    versus: versus.node,
    facts: facts.map((fact) => fact.node),
    names,
    marks,
    sparks,
    bar: element("i", "bar"),
  };
  const node = element("div", `face ${look}`, ...LOOKS[look](parts));
  let pictured = null;
  let marked = null;

  /** In the ring, the number takes the place of a picture that isn't there. */
  function makeRoom() {
    picture.hidden = picture.childElementCount === 0;
    if (look !== "ring") return;
    if (picture.hidden) picture.parentNode.append(main.node);
    else title.after(main.node);
  }

  return {
    node,
    show(content, heading, t) {
      title.dataset.text = t.newBest;
      title.textContent = heading;
      main.show(content.main);
      const isScore = content.versus !== null;
      versus.node.hidden = !isScore;
      if (isScore) versus.show(content.versus);
      const lost = node.querySelector(".plate.lost");
      if (lost) lost.hidden = !isScore;
      names[0].textContent = isScore ? t.won : t.now;
      names[1].textContent = t.lost;
      facts.forEach((fact, index) => fact.show(...(content.facts[index] ?? ["", null])));
      if (content.picture !== pictured) {
        pictured = content.picture;
        picture.replaceChildren();
        if (pictured) {
          const image = portrait(pictured);
          image.addEventListener("error", makeRoom);
          picture.append(image);
        }
      }
      makeRoom();
      const count = Math.min(MOST_MARKS, content.main);
      if (look === "scratches" && count !== marked) {
        marked = count;
        drawMarks(marks, count);
      }
      const lit = content.best > 0 ? Math.round((content.main / content.best) * SPARKS) : 0;
      sparks.forEach((spark, index) => spark.classList.toggle("lit", index < lit));
    },
  };
}

const NOTHING = { now: 0, best: 0, goal: 0, record: 0 };

/** What each kind of widget says. `done` is how much of the bar is full, and
    `best` is the number whose growth is celebrated. */
const CONTENT = {
  streak({ playing, streaks, world_record }, settings, language, t) {
    const { now, best, goal, record } = streaks[playing] ?? NOTHING;
    // What the player typed is more important than what was loaded.
    const third = { goal, record: record || world_record, none: 0 }[settings.third];
    const target = third || best;
    return {
      subject: playing,
      title: streakName(playing, language, t),
      picture: settings.portrait && isKiller(playing) ? playing : null,
      main: now,
      versus: null,
      facts: [
        [t.best, settings.best ? best : null],
        [settings.third === "record" ? t.record : t.goal, third || null],
      ],
      done: target && now / target,
      best,
    };
  },
  score({ score: { won, lost } }, _settings, _language, t) {
    return {
      title: t.score,
      picture: null,
      main: won,
      versus: lost,
      facts: [],
      done: won + lost && won / (won + lost),
      best: 0,
    };
  },
};

/** One of the panels over the game. It is also used in the settings. widget.css
    needs --p, which is one percent of its size. */
export function createWidget(kind) {
  const node = element("div", "widget");
  node.dataset.kind = kind;
  let face = null;
  let look = null;
  /** What was shown last. */
  let last = null;
  const timeouts = {};

  /** Something happens once, even if it just happened. */
  function happens(name, time) {
    clearTimeout(timeouts[name]);
    node.classList.remove(name);
    // The browser has to notice that it was gone.
    void node.offsetWidth;
    node.classList.add(name);
    timeouts[name] = setTimeout(() => node.classList.remove(name), time);
  }

  function celebrate(content) {
    const before = last;
    last = content;
    if (before === null || before.subject !== content.subject) {
      node.classList.remove("win", "loss", "new-best");
      return;
    }
    if (content.main > before.main) happens("win", CHANGE);
    if (content.main < before.main || content.versus > before.versus) happens("loss", CHANGE);
    if (before.best > 0 && content.best > before.best) happens("new-best", CELEBRATION);
    if (content.best < before.best) node.classList.remove("new-best");
  }

  return {
    node,
    /** `settings` is its part of the settings. */
    show(settings, streaks, language) {
      const t = texts(language);
      const content = CONTENT[kind](streaks, settings, language, t);
      if (settings.look !== look) {
        look = settings.look;
        face = createFace(look);
        node.replaceChildren(face.node);
        const [width, height] = SPACE[look];
        node.style.setProperty("--w", width);
        node.style.setProperty("--h", height);
      }
      node.dataset.color = settings.color;
      node.style.setProperty("--opacity", settings.opacity / 100);
      node.style.setProperty("--at", settings.place.x / 1000);
      node.style.setProperty("--done", Math.min(1, content.done));
      node.classList.toggle("clear", !settings.ground);
      node.classList.toggle("still", settings.motion === "off");
      node.classList.toggle("empty", content.done === 0);
      node.classList.toggle("long", content.main > 999 || content.versus > 999);
      face.show(content, settings.heading.trim() || content.title, t);
      keepMoving(node, settings.motion === "always");
      celebrate(content);
    },
  };
}
