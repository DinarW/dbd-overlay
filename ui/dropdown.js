/** A list that opens from a button. The browser's own list would be a window of
    its own, which could open behind the overlay.

    `options` are pairs of a value and its name. `choose` gets the new value. */
export function createDropdown(root, labelId, options, choose) {
  const button = document.createElement("button");
  Object.assign(button, { type: "button", id: `${root.id}-button` });
  button.setAttribute("aria-haspopup", "listbox");
  button.setAttribute("aria-labelledby", `${labelId} ${button.id}`);
  const shown = document.createElement("span");
  button.append(shown);

  const list = document.createElement("ul");
  list.id = `${root.id}-list`;
  list.tabIndex = -1;
  list.setAttribute("role", "listbox");
  list.setAttribute("aria-labelledby", labelId);
  button.setAttribute("aria-controls", list.id);
  const items = options.map(([value, name], place) => {
    const item = document.createElement("li");
    item.id = `${root.id}-${place}`;
    item.textContent = name;
    item.setAttribute("role", "option");
    item.addEventListener("click", () => pick(value));
    item.addEventListener("pointermove", () => mark(items.indexOf(item)));
    return item;
  });
  list.append(...items);
  root.append(button, list);

  let value = null;
  /** The place of the option that the keyboard or the mouse is on. */
  let marked = 0;

  const isOpen = () => root.classList.contains("open");

  function mark(index) {
    marked = Math.max(0, Math.min(items.length - 1, index));
    items.forEach((item, place) => item.classList.toggle("marked", place === marked));
    list.setAttribute("aria-activedescendant", items[marked].id);
  }

  function move(index) {
    mark(index);
    items[marked].scrollIntoView({ block: "nearest" });
  }

  function open() {
    root.classList.add("open");
    button.setAttribute("aria-expanded", "true");
    mark(options.findIndex(([option]) => option === value));
    list.focus({ preventScroll: true });
    // Long lists scroll, and the last rows of a page open below its end.
    items[marked].scrollIntoView({ block: "nearest" });
    list.scrollIntoView({ block: "nearest" });
  }

  function close() {
    if (!isOpen()) return;
    const focused = list === document.activeElement;
    root.classList.remove("open");
    button.setAttribute("aria-expanded", "false");
    if (focused) button.focus({ preventScroll: true });
  }

  function pick(picked) {
    close();
    if (picked !== value) choose(picked);
  }

  const KEYS = {
    ArrowDown: () => move(marked + 1),
    ArrowUp: () => move(marked - 1),
    Home: () => move(0),
    End: () => move(items.length - 1),
    Enter: () => pick(options[marked][0]),
    " ": () => pick(options[marked][0]),
    Escape: close,
    Tab: close,
  };
  list.addEventListener("keydown", (event) => {
    if (!KEYS[event.key]) return;
    if (event.key !== "Tab") event.preventDefault();
    KEYS[event.key]();
  });
  button.addEventListener("click", () => (isOpen() ? close() : open()));
  button.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    open();
  });
  // Pressing the button itself closes the list in its click.
  root.addEventListener("focusout", (event) => {
    if (!root.contains(event.relatedTarget)) close();
  });
  button.setAttribute("aria-expanded", "false");

  return {
    isOpen,
    close,
    show(next) {
      value = next;
      options.forEach(([option, name], place) => {
        items[place].setAttribute("aria-selected", option === value);
        if (option === value) shown.textContent = name;
      });
    },
  };
}
