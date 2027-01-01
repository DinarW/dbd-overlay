const { invoke } = window.__TAURI__.core;

const $ = (selector) => document.querySelector(selector);

/** The longest side in pixels, enough for the largest map on a 4K screen.
    pictures.rs refuses more. */
const LONGEST_SIDE = 2048;
/** Larger files and pictures could fill the memory. */
const MOST_BYTES = 40 * 1024 * 1024;
const MOST_PIXELS = 100_000_000;

/** The width and height in a picture file. Fails if it is none. */
async function sizeOf(content) {
  const reader = new FileReader();
  const image = new Image();
  await new Promise((resolve, reject) => {
    reader.onload = () => Object.assign(image, { onload: resolve, onerror: reject, src: reader.result });
    reader.onerror = reject;
    reader.readAsDataURL(content);
  });
  return [image.naturalWidth, image.naturalHeight];
}

/** Draws the picture in a file again, as a PNG. So only what can be seen gets
    into the app, and not where a photo was taken, for example. */
async function redraw(file) {
  if (file.size > MOST_BYTES) throw new Error("too large");
  // The browser finds out itself what kind of picture it is, except for SVG.
  // That can hold more than a picture, so it isn't read with this type.
  const content = new Blob([file], { type: "image/png" });
  const [width, height] = await sizeOf(content);
  if (width * height > MOST_PIXELS) throw new Error("too large");
  // Fails if a part of the file is missing.
  const picture = await createImageBitmap(content);
  const scale = Math.min(1, LONGEST_SIDE / Math.max(width, height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const context = canvas.getContext("2d");
  context.imageSmoothingQuality = "high";
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  picture.close();
  const png = await new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
  return new Uint8Array(await png.arrayBuffer());
}

/** The buttons that give the current map a picture of the player, or take it
    away. `done` gets the name of the error, or null if it worked. */
export function createOwnPicture(done) {
  let current = null;
  /** The map that the file is for. Another match may start until it is chosen. */
  let target = null;
  let work = Promise.resolve();

  /** Does one change after the other. */
  function change(run) {
    work = work.then(run).then(
      () => done(null),
      (error) => done(typeof error === "string" ? error : "picture_unusable"),
    );
  }

  const save = (map, file) =>
    change(async () => invoke("save_picture", await redraw(file), { headers: { map } }));

  $("#choose-picture").addEventListener("click", () => {
    target = current;
    // Otherwise, choosing the same file again would do nothing.
    $("#picture-file").value = "";
    $("#picture-file").click();
  });
  $("#picture-file").addEventListener("change", ({ target: { files } }) => {
    if (files.length > 0) save(target, files[0]);
  });
  $("#remove-picture").addEventListener("click", () => {
    const map = current;
    change(() => invoke("remove_picture", { map }));
  });

  return {
    /** Takes a pasted picture. Returns whether there was one. */
    paste(files) {
      if (!current || files.length === 0) return false;
      save(current, files[0]);
      return true;
    },

    render(map, isOwn, t) {
      current = map;
      $("#own-picture").hidden = !map;
      $("#choose-picture").textContent = isOwn ? t.replacePicture : t.ownPicture;
      $("#remove-picture").hidden = !isOwn;
      $("#paste-hint").hidden = isOwn;
    },
  };
}
