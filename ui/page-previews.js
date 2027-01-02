/** For so many pictures of the screen, a place has to stay the same. */
const STILL = 3;

/** Room for the web pages in their tab. The pages are windows of their own, so the app
    puts them there. `show` gets a place for each page, or null, in pixels of the screen. */
export function createPagePreviews(container, show) {
  const panes = document.querySelector("#panes");
  let rooms = [];
  let sent = "[]";
  let watching = 0;

  function send(places) {
    const text = JSON.stringify(places);
    if (text === sent) return;
    sent = text;
    show(places);
  }

  /** Where a page can show now. Nothing may cut a part of it off. */
  function placeOf(room) {
    const isOpen = document.body.classList.contains("open") && !container.closest("[inert]");
    if (!isOpen || !room.checkVisibility()) return null;
    const { left, top, bottom, width } = room.getBoundingClientRect();
    const around = panes.getBoundingClientRect();
    if (width < 1 || top < around.top - 5 || bottom > around.bottom + 5) return null;
    const pixels = (length) => Math.round(length * window.devicePixelRatio);
    return { x: pixels(left), y: pixels(top), width: pixels(width) };
  }

  /** Waits until nothing moves any more. Until then, a page that moves is hidden. */
  function watch() {
    cancelAnimationFrame(watching);
    let last = null;
    let still = 0;
    const look = () => {
      const places = rooms.map(placeOf);
      const text = JSON.stringify(places);
      still = text === last ? still + 1 : 0;
      last = text;
      if (still >= STILL || text === sent) send(places);
      else send(rooms.map(() => null));
      if (still < STILL) watching = requestAnimationFrame(look);
    };
    look();
  }

  panes.addEventListener("scroll", watch, true);
  window.addEventListener("resize", watch);

  return {
    watch,
    /** `pages` has for each page its name and its size on the screen as a share of the
        screen's height, or null if it is off. */
    render(pages) {
      if (rooms.length !== pages.length) {
        rooms = pages.map(() => Object.assign(document.createElement("div"), { className: "page-room" }));
        container.replaceChildren(...rooms);
      }
      container.style.setProperty("--count", pages.filter((page) => page).length);
      pages.forEach((page, index) => {
        const room = rooms[index];
        room.hidden = !page;
        if (!page) return;
        room.textContent = page.name;
        room.style.setProperty("--shape", page.width / page.height);
        room.style.setProperty("--height", page.height);
      });
      watch();
    },
    /** The app forgets the places when the settings close. */
    forget() {
      sent = "[]";
    },
  };
}
