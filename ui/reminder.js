import { chordText, texts } from "./i18n.js";

/** Makes the reminder of the keys that count a match as won or lost. */
export function createReminder() {
  const node = document.createElement("div");
  node.className = "widget reminder";
  const face = document.createElement("div");
  face.className = "face";
  node.append(face);

  return {
    node,
    /** `shown` is its part of what the app told last, `state`. */
    show(shown, { settings, widgets }) {
      const t = texts(settings.language);
      const { color, opacity } = widgets.find((widget) => widget.kind === shown.beside);
      node.dataset.color = color;
      node.style.setProperty("--opacity", opacity / 100);
      node.style.setProperty("--at", shown.right ? 1 : 0);
      const keys = [
        [t.won, settings.won_key],
        [t.lost, settings.lost_key],
      ];
      const parts = keys.filter(([, chord]) => chord);
      face.replaceChildren(
        ...parts.map(([label, chord]) => {
          const part = document.createElement("span");
          const caps = chordText(chord, t).split(" + ");
          part.append(
            label,
            ...caps.map((cap) => Object.assign(document.createElement("kbd"), { textContent: cap })),
          );
          return part;
        }),
      );
      // Long names of keys make all of it smaller.
      face.style.setProperty("--fit", 1);
      face.style.setProperty("--fit", Math.min(1, node.clientWidth / face.offsetWidth));
    },
  };
}
