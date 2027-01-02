import { createDuelPanel } from "./duel.js";
import { createWidget } from "./widget.js";

/** Makes the panel of any kind. `show` gets its part of the settings and what the
    app told last. */
export function createPanel(kind) {
  if (kind === "duel") return createDuelPanel();
  const { node, show } = createWidget(kind);
  return {
    node,
    show: (values, state) =>
      show(values, { ...state.streaks, world_record: state.world_record }, state.settings.language),
  };
}
