/* Plays sound as it comes in: two channels of 16 bits, one after the other. It waits
   for a little of it first, because the parts don't come evenly. */
const FRAME = 4;
/** In frames, 48 for each millisecond. */
const START = 48 * 80;
const MOST = 48 * 300;
const SIZE = MOST * 4;

class Player extends AudioWorkletProcessor {
  #left = new Float32Array(SIZE);
  #right = new Float32Array(SIZE);
  /** How many frames came in and were played. */
  #written = 0;
  #played = 0;
  #plays = false;
  /** The start of a frame whose rest comes with the next part. */
  #rest = new Uint8Array();

  constructor() {
    super();
    this.port.onmessage = ({ data }) => this.#take(data);
  }

  #take(data) {
    const bytes = new Uint8Array(this.#rest.length + data.length);
    bytes.set(this.#rest);
    bytes.set(data, this.#rest.length);
    const frames = Math.floor(bytes.length / FRAME);
    const view = new DataView(bytes.buffer);
    for (let frame = 0; frame < frames; frame++) {
      const at = this.#written++ % SIZE;
      this.#left[at] = view.getInt16(frame * FRAME, true) / 32768;
      this.#right[at] = view.getInt16(frame * FRAME + 2, true) / 32768;
    }
    this.#rest = bytes.slice(frames * FRAME);
    // The two clocks don't run at the same speed, or this page had to wait.
    if (this.#written - this.#played > MOST) this.#played = this.#written - START;
  }

  process(_, [[left, right]]) {
    const waiting = this.#written - this.#played;
    if (waiting < left.length) this.#plays = false;
    else if (waiting >= START) this.#plays = true;
    if (!this.#plays) return true;
    for (let frame = 0; frame < left.length; frame++) {
      const at = this.#played++ % SIZE;
      left[frame] = this.#left[at];
      right[frame] = this.#right[at];
    }
    return true;
  }
}

registerProcessor("player", Player);
