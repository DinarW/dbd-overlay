/** The far end of a place, as in timers.rs. */
export const WHOLE = 1000;
const inside = (share) => Math.round(Math.max(0, Math.min(WHOLE, share)));

/** Lets the player move `item` on the small screen `box`, with the mouse or the
    arrow keys. `place` returns where it is, `move` gets its new place, and
    `choose` is called when it was only clicked. */
export function makeMovable(box, item, { place, move, choose }) {
  /** Follows the pointer from the point where it took hold of the item. */
  item.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    item.focus();
    item.setPointerCapture(event.pointerId);
    const from = place();
    const start = { x: event.clientX, y: event.clientY };
    let moved = false;
    const follow = ({ clientX, clientY }) => {
      const [x, y] = [clientX - start.x, clientY - start.y];
      moved ||= Math.hypot(x, y) > 3;
      if (!moved) return;
      move({
        x: inside(from.x + (x / (box.clientWidth - item.offsetWidth)) * WHOLE),
        y: inside(from.y + (y / (box.clientHeight - item.offsetHeight)) * WHOLE),
      });
    };
    const end = () => {
      item.removeEventListener("pointermove", follow);
      item.removeEventListener("lostpointercapture", end);
      if (!moved) choose();
    };
    item.addEventListener("pointermove", follow);
    item.addEventListener("lostpointercapture", end);
  });

  item.addEventListener("keydown", (event) => {
    const by = event.shiftKey ? 50 : 10;
    const ways = { ArrowLeft: [-by, 0], ArrowRight: [by, 0], ArrowUp: [0, -by], ArrowDown: [0, by] };
    const way = ways[event.key];
    if (!way) return;
    event.preventDefault();
    const { x, y } = place();
    move({ x: inside(x + way[0]), y: inside(y + way[1]) });
  });
}
