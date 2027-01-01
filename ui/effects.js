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
  const icon = document.createElement("span");
  icon.className = "effect";
  if (effect === "wiggle") {
    // Our own drawing, but with colors, so it can't be a mask like the others.
    icon.append(pictureOf("effects/wiggle.svg"));
    return icon;
  }
  if (!(effect in SHORT)) {
    icon.classList.add("drawn");
    icon.style.maskImage = `url("effects/${effect}.svg")`;
    return icon;
  }
  icon.textContent = SHORT[effect];
  const picture = pictureOf(`game-icons/${effect}.webp`);
  picture.addEventListener("load", () => icon.replaceChildren(picture));
  return icon;
}

function pictureOf(source) {
  const picture = new Image();
  picture.alt = "";
  picture.draggable = false;
  picture.src = source;
  return picture;
}
