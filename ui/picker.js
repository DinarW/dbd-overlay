import { showDrawing } from "./maps.js";

const $ = (selector) => document.querySelector(selector);

/** A text as the search compares it. Accents may be left out, as in "wieza". */
export const plain = (text) =>
  text
    .toLowerCase()
    .replaceAll("ł", "l")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");

/** The list of realms with the maps of one of them, and the search.
    `choose` gets the map that was clicked. */
export function createPicker(realms, choose) {
  const realmChoices = realms.map(({ id, name, maps }, index) => {
    const row = document.createElement("label");
    row.className = "realm";
    row.dataset.realm = id;
    const input = document.createElement("input");
    Object.assign(input, { type: "radio", name: "realm", value: id });
    input.addEventListener("change", () => openRealm(index));
    const label = document.createElement("span");
    const count = document.createElement("small");
    count.textContent = maps.length > 1 ? maps.length : "";
    row.append(input, label, count);
    return { name, row, input, label };
  });
  $("#realms").append(...realmChoices.map(({ row }) => row));

  const tiles = realms.flatMap((realm, realmIndex) =>
    realm.maps.map(({ id, name }) => {
      const button = document.createElement("button");
      Object.assign(button, { type: "button", className: "tile" });
      const picture = document.createElement("div");
      picture.className = "picture";
      const label = document.createElement("span");
      button.append(picture, label);
      button.addEventListener("click", () => choose(id));
      const words = plain([...Object.values(name), ...Object.values(realm.name)].join(" "));
      return { id, name, realm, realmIndex, button, picture, label, words };
    }),
  );
  $("#tiles").append(...tiles.map((tile) => tile.button));

  /** The realm whose maps are shown while there is no search. */
  let openedRealm = 0;

  /** Shows the maps that match the search, or else those of the opened realm. */
  function showTiles() {
    const text = plain($("#find").value.trim());
    const shown = tiles.filter(({ words, realmIndex }) =>
      text ? words.includes(text) : realmIndex === openedRealm,
    );
    for (const tile of tiles) {
      const place = shown.indexOf(tile);
      tile.button.hidden = place < 0;
      tile.button.classList.toggle("alone", shown.length === 1);
      tile.button.style.setProperty("--n", Math.min(place, 8));
      // The player's own pictures can be large, so only those in view are loaded.
      if (place >= 0) showDrawing(tile.picture, tile.id);
    }
    realmChoices.forEach(({ row, input }, index) => {
      // Without a checked realm, any of them can be clicked to leave the search.
      input.checked = !text && index === openedRealm;
      row.classList.toggle("no-match", !shown.some(({ realmIndex }) => realmIndex === index) && !!text);
    });
    $("#realms").classList.toggle("searching", !!text);
    $("#realms").style.setProperty("--realm", openedRealm);
    $("#none-found").hidden = shown.length > 0;
  }

  /** Opens a realm and ends the search. */
  function openRealm(index) {
    $("#tiles").style.setProperty("--from", index < openedRealm ? "-18px" : "18px");
    openedRealm = index;
    $("#find").value = "";
    $("#tiles").scrollTop = 0;
    showTiles();
    realmChoices[index].row.scrollIntoView({ block: "nearest" });
  }

  $("#find").addEventListener("input", () => {
    $("#tiles").style.removeProperty("--from");
    $("#tiles").scrollTop = 0;
    showTiles();
    const first = realmChoices.find(({ row }) => $("#find").value && !row.classList.contains("no-match"));
    first?.row.scrollIntoView({ block: "nearest" });
  });
  showTiles();

  return {
    /** The names of a map and its realm, or nothing if there is no such map. */
    find: (id) => tiles.find((tile) => tile.id === id),

    /** Opens the realm of a map and scrolls to the map if it isn't in view. */
    reveal(id) {
      const tile = this.find(id);
      if (!tile) return;
      if (tile.realmIndex !== openedRealm || $("#find").value) openRealm(tile.realmIndex);
      tile.button.scrollIntoView({ block: "nearest" });
    },

    /** Ends the search. Returns whether there was one. */
    clearSearch() {
      if (!$("#find").value) return false;
      $("#find").value = "";
      showTiles();
      return true;
    },

    translate(language) {
      for (const { name, label } of realmChoices) label.textContent = name[language];
      for (const { name, realm, button, label } of tiles) {
        label.textContent = name[language];
        button.title = realm.name[language];
      }
    },

    /** Marks the current map and its realm. */
    render(map) {
      for (const { id, button, picture } of tiles) {
        button.setAttribute("aria-pressed", id === map);
        // The player may have changed it.
        if (!button.hidden) showDrawing(picture, id);
      }
      const current = this.find(map);
      realmChoices.forEach(({ row }, index) =>
        row.classList.toggle("current-map", index === current?.realmIndex),
      );
    },
  };
}
