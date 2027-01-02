const $ = (selector) => document.querySelector(selector);

/** The newest version that is public. Drafts don't count. */
const NEWEST = "https://api.github.com/repos/DinarW/dbd-overlay/releases/latest";
/** Where the player can download it. commands.rs has the same address. */
const PAGE = "github.com/DinarW/dbd-overlay/releases/latest";

const isNewer = (found, version) => found.localeCompare(version, "en", { numeric: true }) > 0;

/** The card that looks for a newer version, only when the player asks for it.
    `open` opens the page with the download and tells whether that worked. */
export function createUpdates(version, open) {
  let state = "unchecked";
  let found = null;
  let t = null;

  function render() {
    const notes = {
      upToDate: t.upToDate,
      newer: `${t.newVersion} ${found}`,
      failed: t.checkFailed,
      noBrowser: PAGE,
    };
    const downloads = state === "newer" || state === "noBrowser";
    $("#version").textContent = `${t.version} ${version}`;
    $("#update-note").textContent = notes[state] ?? "";
    $("#check-updates").textContent = state === "checking" ? t.checking : t.checkUpdates;
    $("#check-updates").hidden = downloads;
    $("#download-update").hidden = !downloads;
  }

  async function check() {
    if (state === "checking") return;
    state = "checking";
    render();
    try {
      const answer = await fetch(NEWEST, { cache: "no-store", signal: AbortSignal.timeout(15_000) });
      if (!answer.ok) throw new Error(answer.status);
      found = (await answer.json()).tag_name.replace(/^v/, "");
      state = isNewer(found, version) ? "newer" : "upToDate";
    } catch {
      state = "failed";
    }
    render();
    if (state === "newer") $("#download-update").focus();
  }

  $("#check-updates").addEventListener("click", check);
  $("#download-update").addEventListener("click", async () => {
    state = (await open()) ? "newer" : "noBrowser";
    render();
  });

  return {
    render(texts) {
      t = texts;
      render();
    },
  };
}
