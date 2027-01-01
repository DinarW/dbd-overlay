import { texts } from "./i18n.js";
import { isKiller, killers, portrait, streakName } from "./streak-names.js";

/** How long a new best is celebrated. */
const CELEBRATION = 4000;

function element(tag, className, ...children) {
  const node = document.createElement(tag);
  node.className = className;
  node.append(...children);
  return node;
}

/** A number that rolls to its next value. */
function createNumber(className) {
  const node = element("b", className);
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
  const number = createNumber("");
  const label = element("small", "");
  const node = element("span", "fact", label, number.node);
  return {
    node,
    show(name, value) {
      node.hidden = value === null;
      if (value === null) return;
      label.textContent = name;
      number.show(value);
    },
  };
}

const NOTHING = { now: 0, best: 0, goal: 0 };

/** What each kind of widget says. `done` is how much of the bar is full, and
    `best` is the number whose growth is celebrated. */
const CONTENT = {
  streak({ playing, streaks }, language, t) {
    const { now, best, goal } = streaks[playing] ?? NOTHING;
    const target = goal || best;
    return {
      subject: playing,
      title: streakName(playing, language, t),
      main: now,
      facts: [
        [t.best, best],
        [t.goal, goal || null],
      ],
      done: target && now / target,
      best,
    };
  },
  score({ score: { won, lost } }, _language, t) {
    return {
      title: t.score,
      main: won,
      versus: lost,
      facts: [],
      done: won + lost && won / (won + lost),
    };
  },
  run({ run }, _language, t) {
    const all = killers.length - run.without.length;
    return {
      title: t.run,
      main: run.done.length,
      of: all,
      facts: [
        [t.best, run.best],
        [t.runNumber, run.lost + 1],
      ],
      done: run.done.length / all,
      best: run.best,
    };
  },
};

/** One of the panels over the game. It is also used on the small screen in the
    settings. widget.css needs --p, which is one percent of its size. */
export function createWidget(kind) {
  const title = element("p", "title");
  const main = createNumber("main");
  const versus = createNumber("versus");
  const of = element("small", "of");
  const facts = [createFact(), createFact()];
  const beside = element("div", "facts", ...facts.map((fact) => fact.node));
  const numbers = element("div", "numbers", main.node, of, versus.node, beside);
  const bar = element("i", "bar");
  const node = element("div", "widget", element("div", "text", title, numbers), bar);
  node.dataset.kind = kind;

  let pictured = null;
  /** What the last best was for, and how high it was. */
  let last = null;
  let celebration = 0;

  /** The picture of the killer that is played, if it is about one. */
  function picture(id) {
    if (id === pictured) return;
    pictured = id;
    node.querySelector(".portrait")?.remove();
    if (id) node.prepend(portrait(id));
  }

  function celebrate({ subject, best }) {
    const isSame = last !== null && last.subject === subject;
    const grew = isSame && last.best > 0 && best > last.best;
    const dropped = !isSame || best < last.best;
    last = { subject, best };
    if (!grew && !dropped) return;
    clearTimeout(celebration);
    node.classList.toggle("new-best", grew);
    if (grew) celebration = setTimeout(() => node.classList.remove("new-best"), CELEBRATION);
  }

  return {
    node,
    /** `settings` is its part of the settings. */
    show({ look, color, opacity }, streaks, language) {
      const t = texts(language);
      const content = CONTENT[kind](streaks, language, t);
      node.dataset.look = look;
      node.dataset.color = color;
      node.style.setProperty("--opacity", opacity / 100);
      node.style.setProperty("--done", Math.min(1, content.done));
      title.dataset.text = t.newBest;
      title.textContent = content.title;
      main.show(content.main);
      node.classList.toggle("long", content.main > 999 || content.versus > 999);
      of.textContent = "of" in content ? `/ ${content.of}` : "";
      versus.node.hidden = !("versus" in content);
      if ("versus" in content) versus.show(content.versus);
      facts.forEach((fact, index) => fact.show(...(content.facts[index] ?? ["", null])));
      picture(isKiller(content.subject) ? content.subject : null);
      if ("best" in content) celebrate(content);
    },
  };
}
