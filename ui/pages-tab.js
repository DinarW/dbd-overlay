import { texts } from "./i18n.js";
import { makeMovable, WHOLE } from "./movable.js";
import { createPagePreviews } from "./page-previews.js";
import { showSlider } from "./slider.js";

const $ = (selector) => document.querySelector(selector);

/** All of these are also in pages.rs. */
const MOST_PAGES = 4;
const LONGEST_LINK = 2000;
const SIDES = { width: { min: 100, max: 1920 }, height: { min: 30, max: 1080 } };
/** YouTube's smallest player. */
const LEAST_PLAYER = 200;
/** What has to be left of a page that is cut. */
const LEAST_LEFT = { width: 40, height: 20 };
const WHOLE_PAGE = { left: 0, top: 0, right: 0, bottom: 0 };
const SLIDERS = { size: { min: 20, max: 200, step: 5 }, opacity: { min: 20, max: 100, step: 5 } };
const REFRESH = [0, 1, 5, 15];

/** A page that was just added. It stands below the first place of the streaks. */
const NEW = {
  shown: true,
  width: 480,
  height: 270,
  cut: WHOLE_PAGE,
  size: 100,
  opacity: 100,
  ground: true,
  refresh: 0,
  place: { x: 345, y: 300 },
};

/** A player's page on NeatQueue, with the two numbers that name the player. */
const STATS = /^(?:https?:\/\/)?(?:www\.)?neatqueue\.com\/stats\/(\d+)\/(\d+)/;
/** The panel that NeatQueue made for streams, for the same player. */
const PANEL = /^(?:https?:\/\/)?(?:www\.)?neatqueue\.com\/overlay\//;

/** A short video on YouTube, which is as tall as a phone. The app opens the player
    alone for this and for all other links to videos. */
const SHORT = /^(?:https?:\/\/)?(?:(?:www|m)\.)?youtube\.com\/shorts\//;

/** Websites also offer code that shows a part of them in another page, such as a
    music player. Its address and size are all that is needed here. */
function readCode(text) {
  if (!/<iframe\s/i.test(text)) return null;
  const code = new DOMParser().parseFromString(text, "text/html").querySelector("iframe");
  const link = code?.getAttribute("src")?.trim();
  if (!link) return null;
  const read = { link: link.replace(/^\/\//, "https://") };
  for (const [name, { min, max }] of Object.entries(SIDES)) {
    // Some are as wide as the page around them, which says nothing here.
    const side = [code.style[name], code.getAttribute(name)].find((side) =>
      /^\s*\d+(\.\d+)?(px)?\s*$/.test(side),
    );
    if (side) read[name] = Math.max(min, Math.min(max, Math.round(Number.parseFloat(side))));
  }
  return read;
}

/** The link that the player pasted, with what fits its page. */
function readLink(text) {
  const code = readCode(text);
  return code ?? { link: text, ...startFor(text) };
}

/** The sides of a page from left to right and from top to bottom. */
const AXES = [
  { size: "width", near: "left", far: "right", way: "x" },
  { size: "height", near: "top", far: "bottom", way: "y" },
];

/** As in pages.rs: a page that became smaller may have less left to cut. */
function repairCut(page) {
  const cut = {};
  for (const { size, near, far } of AXES) {
    const most = page[size] - LEAST_LEFT[size];
    cut[near] = Math.min(page.cut[near], most);
    cut[far] = Math.min(page.cut[far], most - cut[near]);
  }
  return cut;
}

/** What is left of the width or the height of a page. */
const left = (page, { size, near, far }) => page[size] - page.cut[near] - page.cut[far];

/** What fits a page that is known, and NEW for all others. */
function startFor(link) {
  // The whole page is wide, and its numbers only change when it is loaded again.
  if (STATS.test(link)) return { width: 1000, height: 880, size: 60, refresh: 5 };
  if (PANEL.test(link)) return { width: 400, height: 120, size: 100, refresh: 0 };
  if (SHORT.test(link)) return { width: 270, height: 480 };
  return {};
}

/** The name of the website, or the link as it was typed if it isn't one. */
function nameOf(link) {
  try {
    const { host } = new URL(link.includes("://") ? link : `https://${link}`);
    return /^[^%]*[.:]|^localhost$/.test(host) ? host.replace(/^www\./, "") : link;
  } catch {
    return link;
  }
}

function element(tag, values, ...children) {
  const node = Object.assign(document.createElement(tag), values);
  node.append(...children);
  return node;
}

/** Text that changes with the language. `translate` sets it. */
function text(tag, name, values = {}) {
  const node = element(tag, values);
  node.dataset.pageText = name;
  return node;
}

/** The tab with the web pages. `change` gets the new pages of the settings.
    `reload` and `signIn` get the place of a page to load again, or to sign in to.
    `showPreviews` gets where the pages can show in the settings. */
export function createPagesTab({ change, reload, signIn, signOut, showPreviews }) {
  let pages = [];
  /** What the app told last. */
  let state = null;
  let dragged = null;

  const cards = $("#page-cards");
  const screen = $("#page-screen");
  const previews = createPagePreviews($("#page-previews"), showPreviews);
  const form = $("#add-page");
  const field = form.querySelector("input");
  field.maxLength = LONGEST_LINK;

  const set = (index, values) => {
    const page = { ...pages[index], ...values };
    change(pages.with(index, { ...page, cut: repairCut(page) }));
  };

  function add(link) {
    if (!link || pages.length >= MOST_PAGES) return;
    field.value = "";
    const page = { ...NEW, ...readLink(link) };
    change([...pages, { ...page, place: freePlace(page) }]);
  }

  /** All of these are in lines of a screen with 1080 of them, as the size of a page. */
  const sideOf = (page, axis) => (left(page, axis) * page.size) / 100;
  const sideOfScreen = ({ way }) => (way === "x" ? (1080 * screen.clientWidth) / screen.clientHeight : 1080);
  const startOf = (page, axis) => (page.place[axis.way] / WHOLE) * (sideOfScreen(axis) - sideOf(page, axis));

  const overlap = (a, b) =>
    AXES.every((axis) => {
      const [first, second] = [a, b].map((page) => startOf(page, axis));
      return first < second + sideOf(b, axis) && second < first + sideOf(a, axis);
    });

  /** The first place where a new page hides none of the others. */
  function freePlace(page) {
    const steps = Array.from({ length: 21 }, (_, step) => step * 50);
    const ways = [NEW.place.x, ...steps].flatMap((x) => [NEW.place.y, ...steps].map((y) => ({ x, y })));
    const others = pages.filter(({ shown }) => shown);
    const isFree = (place) => !others.some((other) => overlap(other, { ...page, place }));
    return ways.find(isFree) ?? NEW.place;
  }

  function setLink(index, link) {
    if (link !== pages[index].link) set(index, { cut: WHOLE_PAGE, ...readLink(link) });
  }

  $("#sign-out").addEventListener("click", signOut);

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    add(field.value.trim());
  });
  // A link that is pasted into the empty field is added at once.
  field.addEventListener("paste", () => {
    if (!field.value) setTimeout(() => add(field.value.trim()));
  });

  function sideInput(index, name) {
    const input = element("input", { type: "number", ...SIDES[name] });
    input.dataset.value = name;
    input.addEventListener("change", () => {
      const { max } = SIDES[name];
      const min = state.pages[index]?.is_player ? LEAST_PLAYER : SIDES[name].min;
      const wanted = Math.round(input.valueAsNumber);
      if (Number.isNaN(wanted)) input.value = pages[index][name];
      else set(index, { [name]: Math.max(min, Math.min(max, wanted)) });
    });
    return element("label", {}, text("span", name === "width" ? "pageWidth" : "pageHeight"), input);
  }

  /** Cuts `page`, as it was before, and moves it so that the rest stays where it is
      on the screen. */
  function setCut(index, page, cut) {
    const now = { ...page, cut };
    const place = {};
    for (const axis of AXES) {
      const gone = ((cut[axis.near] - page.cut[axis.near]) * page.size) / 100;
      const room = sideOfScreen(axis) - sideOf(now, axis);
      const wanted = (startOf(page, axis) + gone) / room;
      place[axis.way] = Math.round(Math.max(0, Math.min(1, wanted || 0)) * WHOLE);
    }
    set(index, { cut, place });
  }

  function cutInput(index, { size }, side, other) {
    const input = element("input", { type: "number", min: 0 });
    input.dataset.cut = side;
    input.addEventListener("change", () => {
      const page = pages[index];
      const most = page[size] - page.cut[other] - LEAST_LEFT[size];
      const wanted = Math.round(input.valueAsNumber);
      if (!Number.isNaN(wanted)) {
        setCut(index, page, { ...page.cut, [side]: Math.max(0, Math.min(most, wanted)) });
      }
      input.value = pages[index].cut[side];
    });
    return element("label", {}, text("span", `cut_${side}`), input);
  }

  /** A box for the page with a frame around the part that is shown. Its edges and
      corners can be dragged, and the frame itself too. */
  function cutBox(index) {
    const frame = element("div", { className: "cut-frame" });
    const box = element("div", { className: "cut-box" }, frame);
    // Everybody else can use the numbers below it.
    box.setAttribute("aria-hidden", "true");
    const edges = ["left", "right", "top", "bottom"];
    const corners = ["left top", "right top", "left bottom", "right bottom"];
    for (const sides of [...edges, ...corners]) {
      const handle = element("i");
      handle.dataset.sides = sides;
      frame.append(handle);
    }
    frame.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      frame.setPointerCapture(event.pointerId);
      const page = pages[index];
      const held = event.target.dataset.sides?.split(" ") ?? edges;
      const follow = ({ clientX, clientY }) => {
        const by = {
          x: ((clientX - event.clientX) / box.clientWidth) * page.width,
          y: ((clientY - event.clientY) / box.clientHeight) * page.height,
        };
        const cut = { ...page.cut };
        for (const { size, near, far, way } of AXES) {
          const [hasNear, hasFar] = [held.includes(near), held.includes(far)];
          const rest = hasNear && hasFar ? 0 : page[size] - LEAST_LEFT[size] - cut[near] - cut[far];
          // How far it can go before it meets the other side or the end.
          const least = hasNear ? -cut[near] : -rest;
          const most = hasFar ? cut[far] : rest;
          const step = Math.round(Math.max(least, Math.min(most, by[way])));
          if (hasNear) cut[near] += step;
          if (hasFar) cut[far] -= step;
        }
        if (held === edges) set(index, { cut });
        else setCut(index, page, cut);
      };
      const end = () => {
        frame.removeEventListener("pointermove", follow);
        frame.removeEventListener("lostpointercapture", end);
      };
      frame.addEventListener("pointermove", follow);
      frame.addEventListener("lostpointercapture", end);
    });
    return box;
  }

  function slider(index, name) {
    const input = element("input", { type: "range", ...SLIDERS[name] });
    input.dataset.value = name;
    input.addEventListener("input", () => set(index, { [name]: Number(input.value) }));
    return element("label", {}, text("span", name), element("output"), input);
  }

  function refreshChoice(index) {
    const choices = REFRESH.map((minutes) => {
      const input = element("input", { type: "radio", name: `page-${index}-refresh`, value: minutes });
      input.addEventListener("change", () => set(index, { refresh: minutes }));
      const name = minutes
        ? element("span", { textContent: `${minutes} min` })
        : text("span", "refreshNever");
      return element("label", {}, input, name);
    });
    const group = element("div", { className: "choice" }, ...choices);
    group.setAttribute("role", "radiogroup");
    group.dataset.pageLabel = "refresh";
    return element("div", { className: "row" }, text("span", "refresh"), group);
  }

  function smallButton(name, run) {
    const button = text("button", name, { type: "button", className: "action" });
    button.addEventListener("click", run);
    return button;
  }

  function createCard(index) {
    const name = element("span");
    const note = element("small");
    note.setAttribute("role", "status");
    const shown = element("input", { type: "checkbox" });
    shown.setAttribute("role", "switch");
    shown.addEventListener("change", () => set(index, { shown: shown.checked }));
    const link = element("input", { type: "text", maxLength: LONGEST_LINK, spellcheck: false });
    link.autocomplete = "off";
    link.dataset.pageLabel = "pageLink";
    link.addEventListener("change", () => {
      setLink(index, link.value.trim());
      link.value = pages[index].link;
    });
    const ground = element("input", { type: "checkbox" });
    ground.setAttribute("role", "switch");
    ground.addEventListener("change", () => set(index, { ground: ground.checked }));
    const neatQueue = element(
      "div",
      { className: "row tip" },
      text("span", "smallNeatQueue"),
      smallButton("showSmallNeatQueue", () => {
        const [, server, player] = pages[index].link.match(STATS);
        setLink(index, `https://neatqueue.com/overlay/${server}/${player}`);
      }),
    );
    const video = element("p", { className: "tip" }, text("span", "startVideo"));
    const opacity = slider(index, "opacity");
    const box = cutBox(index);
    const whole = smallButton("wholePage", () => setCut(index, pages[index], WHOLE_PAGE));
    const cuts = AXES.flatMap((axis) => [
      cutInput(index, axis, axis.near, axis.far),
      cutInput(index, axis, axis.far, axis.near),
    ]);
    const changes = [
      element("div", { className: "row" }, text("span", "cutPage"), whole),
      box,
      element("div", { className: "numbers-row cuts" }, ...cuts),
      element("label", { className: "row" }, text("span", "ground"), ground),
      refreshChoice(index),
    ];
    const look = element(
      "details",
      { name: "page-look" },
      text("summary", "timerLook"),
      element("div", { className: "numbers-row" }, sideInput(index, "width"), sideInput(index, "height")),
      element("div", { className: "sliders" }, slider(index, "size"), opacity),
      ...changes,
      element(
        "div",
        { className: "row" },
        text("span", "needsAccount"),
        smallButton("signIn", () => signIn(index)),
      ),
    );
    const remove = smallButton("remove", () => change(pages.toSpliced(index, 1)));
    const options = element(
      "div",
      { className: "options" },
      link,
      neatQueue,
      video,
      look,
      element(
        "div",
        { className: "row" },
        smallButton("reloadPage", () => reload(index)),
        remove,
      ),
    );
    const node = element(
      "div",
      { className: "card" },
      element("label", { className: "row" }, element("h4", {}, name, note), shown),
      options,
    );
    // YouTube wants its player to be shown as it is.
    const notForVideos = [opacity, ...changes];
    return { node, name, note, shown, link, ground, neatQueue, video, notForVideos, look, box, whole };
  }

  /** A small stand-in for the page, which the settings can't show themselves. */
  function createSmall(index) {
    const item = element("button", { type: "button", className: "small-page" });
    makeMovable(screen, item, {
      place: () => placeOf(index),
      move: (place) => set(index, { place }),
      choose() {
        const { node, look } = made[index];
        look.open = true;
        node.scrollIntoView({ block: "nearest", behavior: "smooth" });
      },
    });
    item.addEventListener("pointerdown", () => {
      dragged = index;
      item.classList.add("dragged");
    });
    item.addEventListener("lostpointercapture", () => {
      dragged = null;
      item.classList.remove("dragged");
      renderSmall(index, texts(language));
    });
    return item;
  }

  /** The card and the small page of every page. */
  const made = Array.from({ length: MOST_PAGES }, (_, index) => ({
    ...createCard(index),
    small: createSmall(index),
  }));
  cards.append(...made.map(({ node }) => node));
  screen.append(...made.map(({ small }) => small));

  /** Where a page is. The app moves one away that would hide what it reads. It
      tells so a moment later, so its answer may still be about older settings. */
  function placeOf(index) {
    const { place } = pages[index];
    const known = state.settings.pages[index];
    // The app sends the same values in another order.
    const isSame = (one, other) =>
      Object(one) === one ? Object.keys(one).every((key) => one[key] === other?.[key]) : one === other;
    const same = (name) => isSame(pages[index][name], known?.[name]);
    const isNew = !["link", "place", "size", "width", "height", "cut"].every(same);
    return dragged === index || isNew ? place : (state.pages[index]?.place ?? place);
  }

  let language = null;

  function translate(wanted) {
    if (language === wanted) return;
    language = wanted;
    const t = texts(language);
    for (const node of cards.querySelectorAll("[data-page-text]")) {
      node.textContent = t[node.dataset.pageText];
    }
    for (const node of cards.querySelectorAll("[data-page-label]")) {
      node.setAttribute("aria-label", t[node.dataset.pageLabel]);
    }
  }

  function renderCard(index, t) {
    const { node, name, note, shown, link, ground, neatQueue, video, notForVideos, box, whole } = made[index];
    const page = pages[index];
    node.hidden = !page;
    if (!page) return;
    name.textContent = nameOf(page.link);
    // The app answers a moment later.
    const isKnown = state.settings.pages[index]?.link === page.link;
    const isVideo = isKnown && state.pages[index].is_player;
    video.hidden = !isVideo;
    for (const choice of notForVideos) choice.hidden = isVideo;
    const said = t.pageStates[isKnown ? state.pages[index].state : "loading"];
    note.textContent = said ?? "";
    note.hidden = !said || !page.shown;
    shown.checked = page.shown;
    if (link !== document.activeElement) link.value = page.link;
    ground.checked = page.ground;
    neatQueue.hidden = !STATS.test(page.link);
    for (const input of node.querySelectorAll("[type=number]")) {
      const { value, cut } = input.dataset;
      if (input !== document.activeElement) input.value = cut ? page.cut[cut] : page[value];
    }
    whole.hidden = Object.values(page.cut).every((side) => side === 0);
    box.style.setProperty("--shape", page.width / page.height);
    for (const { size, near, far } of AXES) {
      for (const side of [near, far]) {
        box.firstChild.style[side] = `${(page.cut[side] / page[size]) * 100}%`;
      }
    }
    for (const input of node.querySelectorAll("[type=range]")) {
      showSlider(input, page[input.dataset.value]);
    }
    for (const input of node.querySelectorAll("[type=radio]")) {
      input.checked = Number(input.value) === page.refresh;
    }
  }

  function renderSmall(index, t) {
    const { small } = made[index];
    const page = pages[index];
    small.hidden = !page?.shown;
    if (small.hidden) return;
    const { x, y } = placeOf(index);
    small.style.setProperty("--x", x / WHOLE);
    small.style.setProperty("--y", y / WHOLE);
    // A page of 100 % is as large as on a screen of 1080 lines.
    small.style.setProperty("--p", `${page.size / 1080}cqh`);
    small.style.setProperty("--w", left(page, AXES[0]));
    small.style.setProperty("--h", left(page, AXES[1]));
    small.style.opacity = state.pages[index]?.is_player ? 1 : page.opacity / 100;
    small.textContent = nameOf(page.link);
    small.setAttribute("aria-label", `${t.move}: ${small.textContent}`);
  }

  /** What page-previews.js has to know about a page. */
  function inSettings(page) {
    if (!page.shown) return null;
    const [width, height] = AXES.map((axis) => sideOf(page, axis) / 1080);
    return { name: nameOf(page.link), width, height };
  }

  return {
    /** `state` is what the app told last. Its settings can be older. */
    render(settings, newState) {
      ({ pages } = settings);
      state = newState;
      translate(settings.language);
      const t = texts(language);
      const isFull = pages.length >= MOST_PAGES;
      form.hidden = isFull;
      $("#most-pages").hidden = !isFull;
      $("#pages-pane").classList.toggle("unused", pages.length === 0);
      $("#signed-in").hidden = !state.settings.signed_in;
      made.forEach((_, index) => {
        renderCard(index, t);
        renderSmall(index, t);
      });
      if (!state.settings_open) previews.forget();
      previews.render(pages.map(inSettings));
    },
    watchPreviews: previews.watch,
  };
}
