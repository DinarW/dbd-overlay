"""Draws the app's icon, one sheet floating over another.

The small sizes are drawn on their own, with their corners on whole pixels, so
that the icon stays sharp in the taskbar and beside the clock. It replaces the
files in src-tauri/icons.

Usage: python tools/icon.py [path of a Chromium or Chrome]
Needs: pip install playwright
       playwright install chromium (not with a path)
"""

import struct
import sys
from pathlib import Path

from playwright.sync_api import sync_playwright

ICONS = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
# What Windows asks for at the usual display scales.
SIZES = [16, 20, 24, 32, 40, 48, 64, 256]


def small(size):
    """Two flat sheets. Every step of the slanted edges is two pixels wide and one high."""
    middle, half = size // 2, size // 4
    thick = gap = round(size / 16)
    apart = round(size * 5 / 16)  # From the upper sheet to the lower one.
    top = (size - 2 * half - thick - apart) // 2
    side, low = top + half, top + half + apart
    # Where the lower sheet comes out from under the upper one.
    out = apart - thick - gap
    return f"""<path fill="#949bf6" d="M{middle} {top}L{size} {side}v{thick}L{middle} {side + half + thick}L0 {side + thick}v{-thick}Z"/>
  <path fill="#6469da" d="M0 {low}L{out} {low - out / 2}L{middle} {side + half + thick + gap}L{size - out} {low - out / 2}L{size} {low}v{thick}L{middle} {low + half + thick}L0 {low + thick}Z"/>"""


LARGE = """<linearGradient id="violet" x2="0" y2="1">
    <stop stop-color="#a9b0ff"/><stop offset="1" stop-color="#6f74e6"/>
  </linearGradient>
  <g stroke-width="14" stroke-linejoin="round">
    <path fill="#17182d" stroke="#6f74e6" d="M128 104L244 166L128 228L12 166Z"/>
    <path fill="url(#violet)" stroke="url(#violet)" d="M128 28L244 90L128 152L12 90Z"/>
  </g>"""


def drawing(size):
    box, shapes = (size, small(size)) if size < 48 else (256, LARGE)
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {box} {box}">
  {shapes}
</svg>"""


def ico(pictures):
    """Puts PNG pictures into one .ico file."""
    head = struct.pack("<HHH", 0, 1, len(pictures))
    place = len(head) + 16 * len(pictures)
    for size, data in pictures:
        # 256 is written as 0.
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), place)
        place += len(data)
    return head + b"".join(data for _, data in pictures)


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else None
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=path)
        page = browser.new_page()

        def png(size):
            page.set_viewport_size({"width": size, "height": size})
            page.set_content(f"<style>body {{ margin: 0 }} svg {{ display: block }}</style>{drawing(size)}")
            return page.screenshot(omit_background=True)

        (ICONS / "icon.ico").write_bytes(ico([(size, png(size)) for size in SIZES]))
        for size in (32, 128):
            (ICONS / f"{size}x{size}.png").write_bytes(png(size))
        browser.close()


if __name__ == "__main__":
    main()
