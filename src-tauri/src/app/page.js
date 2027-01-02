// Runs in the web pages over the game: before their own code, when they have
// loaded (both with `start`), and whenever the player changes something. The pages
// aren't changed in any other way.
(({ opacity, ground, ends, rests, scroll, start }) => {
  // These would stop the page, and nobody could answer them during a match.
  for (const name of ["alert", "confirm", "prompt", "print"]) window[name] = () => null;

  // The website's own sign-in opens when the player clicks, never by itself.
  if (start && !window.__overlayOpens) {
    const open = window.open;
    const opens = (...wanted) =>
      navigator.userActivation?.isActive === false ? null : open.apply(window, wanted);
    window.open = opens;
    Object.defineProperty(window, "__overlayOpens", { value: opens });
  }

  // YouTube only allows its player to play while it can be seen.
  const video = document.querySelector("video");
  if (rests && video && !video.paused) {
    video.pause();
    window.__overlayRests = true;
  } else if (!rests && window.__overlayRests) {
    window.__overlayRests = false;
    video?.play().catch(() => {});
  }

  // Lets NeatQueue's panel touch the edges of the screen that its page is at.
  const [right, bottom] = ends ?? [];
  const atEdges = `
    #root > :first-child {
      position: fixed !important;
      inset: ${bottom ? "auto" : 0} ${right ? 0 : "auto"} ${bottom ? 0 : "auto"} ${right ? "auto" : 0} !important;
      min-height: 0 !important;
    }
    /* What came below it stays there. */
    #root { padding-top: 100vh !important; }
  `;

  // Also works where the page forbids styles that aren't its own.
  const sheet = window.__overlaySheet ?? new CSSStyleSheet();
  sheet.replaceSync(`
    html { opacity: ${opacity / 100} !important; scrollbar-width: none !important; }
    ::-webkit-scrollbar { display: none !important; }
    ${ground ? "" : "html, body { background: none transparent !important; }"}
    ${ends ? atEdges : ""}
  `);
  Object.defineProperty(window, "__overlaySheet", { value: sheet, configurable: true });
  if (!document.adoptedStyleSheets.includes(sheet)) document.adoptedStyleSheets.push(sheet);

  if (!start || window.__overlayScrolls === false) return;
  // Many pages only grow to their full length a while after they loaded.
  const [x, y] = scroll;
  const end = Date.now() + 10_000;
  const isThere = () => Math.abs(scrollX - x) < 2 && Math.abs(scrollY - y) < 2;
  const go = () => {
    // Somebody else took over: the player, or this code with a newer place.
    if (window.__overlayScrolls !== go) return;
    if (isThere() || Date.now() > end) {
      window.__overlayScrolls = null;
      return;
    }
    window.scrollTo({ left: x, top: y, behavior: "instant" });
    setTimeout(go, 200);
  };
  window.__overlayScrolls = go;
  const stop = () => {
    window.__overlayScrolls = false;
  };
  for (const name of ["wheel", "pointerdown", "keydown"]) addEventListener(name, stop, { passive: true });
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", go);
  else go();
})
