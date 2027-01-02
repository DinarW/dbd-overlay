const $ = (selector) => document.querySelector(selector);

/** How long the button tells that the address was copied. */
const COPIED = 2000;

/** The card for showing the overlay in OBS. */
export function createStreamCard(change) {
  let copied = false;
  let t = null;

  const nameButton = () => {
    $("#copy-stream").textContent = copied ? t.copied : t.copyLink;
  };

  $("#stream-on").addEventListener("change", ({ target }) => change(target.checked));
  $("#copy-stream").addEventListener("click", async () => {
    await navigator.clipboard.writeText($("#stream-address").textContent);
    copied = true;
    nameButton();
    setTimeout(() => {
      copied = false;
      nameButton();
    }, COPIED);
  });

  return {
    render({ stream }, { stream_address, stream_failed }, texts) {
      t = texts;
      $("#stream-on").checked = stream;
      $("#stream-address").textContent = stream_address;
      $("#stream-link").hidden = !stream || stream_failed;
      $("#stream-note").hidden = !stream_failed;
      nameButton();
    },
  };
}
