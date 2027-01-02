const tabs = [...document.querySelectorAll("[role=tab]")];

/** The large words on the left, which open the tabs. `opened` is called after every
    change. */
export function createTabs(opened) {
  /** The others can't be reached with the keyboard then. */
  function open(wanted) {
    for (const tab of tabs) {
      const isOpen = tab === wanted;
      tab.setAttribute("aria-selected", isOpen);
      tab.tabIndex = isOpen ? 0 : -1;
      document.getElementById(tab.getAttribute("aria-controls")).inert = !isOpen;
    }
    opened();
  }

  for (const tab of tabs) tab.addEventListener("click", () => open(tab));
  document.querySelector("#tabs").addEventListener("keydown", (event) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    const step = event.key === "ArrowUp" ? -1 : 1;
    const next = tabs.at((tabs.indexOf(event.target) + step) % tabs.length);
    open(next);
    next.focus();
  });

  return { openFirst: () => open(tabs[0]) };
}
