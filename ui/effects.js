/** What players write for the perks, powers and killers. This stands in for the pictures
    from the game, which are all in the folder game-icons. The overlay also works
    without that folder. */
const SHORT = {
  off_the_record: "OTR",
  decisive_strike: "DS",
  borrowed_time: "BT",
  unhook_protection: "END",
  made_for_this: "MFT",
  were_gonna_live_forever: "WGLF",
  exhausted: "EXH",
  wiggle: "WIG",
  reassurance: "REA",
  corrupt_intervention: "CI",
  dead_mans_switch: "DMS",
  dragons_grip: "DG",
  bamboozle: "BAM",
  blood_fury: "ONI",
  victor: "VIC",
  huntress: "HUN",
  springtrap: "SPR",
  clown: "CLO",
  plague: "PLA",
  unknown: "UNK",
  krasue: "KRA",
  art: "ART",
  trickster: "TRI",
  deathslinger: "SLI",
  jason: "JAS",
  singularity: "SIN",
  artist: "CRO",
  pyramid_head: "PYR",
  nemesis: "NEM",
  xenomorph: "XEN",
  dracula: "DRA",
};

/** The picture of a timer or a killer. */
export function effectIcon(effect) {
  const icon = effectFigure(effect);
  icon.append(...effectArrow(effect));
  return icon;
}

/** That picture without the arrow, because the circle of a timer goes between them. */
export function effectFigure(effect) {
  const icon = document.createElement("span");
  icon.className = "effect";
  if (!(effect in SHORT)) {
    icon.classList.add("drawn");
    icon.style.maskImage = `url("effects/${effect}.svg")`;
    return icon;
  }
  const short = document.createTextNode(SHORT[effect]);
  const picture = pictureOf(effect);
  picture.addEventListener("load", () => short.replaceWith(picture));
  icon.append(short);
  return icon;
}

/** Borrowed Time makes Endurance last longer. The game shows that with an arrow beside
    the icon of Endurance, and without the arrow it would be the unhook protection. */
export function effectArrow(effect) {
  if (effect !== "borrowed_time") return [];
  const arrow = pictureOf("arrow");
  arrow.className = "arrow";
  return [arrow];
}

function pictureOf(name) {
  const picture = new Image();
  picture.alt = "";
  picture.draggable = false;
  picture.src = `game-icons/${name}.webp`;
  return picture;
}
