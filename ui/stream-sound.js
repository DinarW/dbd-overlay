/* Plays what the overlay's web pages play, so that it gets into the stream on its own.
   Only inside OBS, which takes the sound of its browser source: everywhere else, the
   player would hear everything twice. The sound comes from platform/sound.rs. */
const RATE = 48_000;

async function play() {
  const context = new AudioContext({ sampleRate: RATE, latencyHint: "playback" });
  try {
    await context.audioWorklet.addModule("stream-sound-player.js");
    const player = new AudioWorkletNode(context, "player", { outputChannelCount: [2] });
    player.connect(context.destination);
    const { ok, body } = await fetch("sound");
    if (!ok) return;
    const reader = body.getReader();
    for (let part = await reader.read(); !part.done; part = await reader.read())
      player.port.postMessage(part.value);
  } finally {
    await context.close();
  }
}

/** The app may not run yet, or was started again. */
async function keepPlaying() {
  for (;;) {
    await play().catch(() => {});
    await new Promise((done) => setTimeout(done, 3000));
  }
}

if (window.obsstudio) keepPlaying();
