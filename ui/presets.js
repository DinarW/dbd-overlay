import { createDropdown } from "./dropdown.js";

const $ = (selector) => document.querySelector(selector);

/** The name of a preset without its folder and ending. */
const title = (file) => file.replace(/^.*\//, "").replace(/\.[^.]*$/, "");

/** The card for ReShade's presets, which is hidden without ReShade. `change`
    gets the new choices of the settings. */
export function createPresets(realms, change) {
  const maps = realms.flatMap((realm) => realm.maps);
  const root = $("#presets");
  let choices = null;
  /** What the lists were made for, and the lists. */
  let made = null;
  let lists = null;

  $("#presets-on").addEventListener("change", (event) => change({ ...choices, on: event.target.checked }));

  function row(id, name, options, choose) {
    const line = document.createElement("div");
    line.className = "row";
    const label = document.createElement("span");
    label.id = `preset-${id}-label`;
    label.textContent = name;
    const box = document.createElement("div");
    Object.assign(box, { id: `preset-${id}`, className: "dropdown" });
    line.append(label, box);
    return { line, list: createDropdown(box, label.id, options, choose) };
  }

  function make(files, language, t) {
    const presets = files.map((file) => [file, title(file)]);
    const keep = [["", t.keepPreset], ...presets];
    const none = [["", t.noPreset], ...presets];
    const menu = row("menu", t.presetMenu, keep, (menu) => change({ ...choices, menu }));
    const other = row("other", t.presetOther, keep, (other) => change({ ...choices, other }));
    $("#preset-rows").replaceChildren(menu.line, other.line);
    const rows = maps.map(({ id, name }) => {
      const choose = (file) => change({ ...choices, maps: { ...choices.maps, [id]: file } });
      return [id, row(id, name[language], none, choose)];
    });
    $("#preset-maps").replaceChildren(...rows.map(([, { line }]) => line));
    lists = { menu: menu.list, other: other.list, maps: rows.map(([id, { list }]) => [id, list]) };
  }

  return {
    render(settings, reshade, t) {
      root.hidden = !reshade;
      if (!reshade) return;
      choices = settings.reshade;
      const { presets, guesses, progress } = reshade;
      const wanted = JSON.stringify([settings.language, presets]);
      if (made !== wanted) make(presets, settings.language, t);
      made = wanted;
      // A file that was deleted is no choice any more, as in presets.rs.
      const chosen = (file, guess) => (file === "" || presets.includes(file) ? file : (guess ?? ""));
      lists.menu.show(chosen(choices.menu, guesses.menu));
      lists.other.show(chosen(choices.other, guesses.other));
      for (const [id, list] of lists.maps) list.show(chosen(choices.maps[id], guesses.maps[id]));
      $("#presets-on").checked = choices.on;
      $("#preset-choices").hidden = !choices.on;
      $("#preset-note").textContent = choices.on ? t.presetNotes[progress] : t.presetHint;
      $("#preset-note").classList.toggle("urgent", choices.on && progress !== "ready");
    },
  };
}
