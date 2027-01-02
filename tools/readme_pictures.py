"""Makes the pictures in the README and the guide from the app's own screens.

Run it again whenever ui changes. It replaces these files in docs:

    demo.webp        the animation at the top of the README
    demo-still.webp  its first picture, for players who switched off animations
    card-*.webp      one card for each feature
    download.webp    the download button
    settings.webp    the tabs of the settings, for the guide
    maps.webp        all maps, for the guide

The scenes and the story of the animation are in tools/readme.

Usage: python tools/readme_pictures.py [path of a Chromium or Chrome]
Needs: pip install playwright pillow
       playwright install chromium (not with a path)
"""

import functools
import io
import sys
import threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
STAGE = {"width": 1700, "height": 812}  # As in tools/readme/style.css.
WIDTH = 1280  # Of the animation.
STEP = 40  # Milliseconds between two pictures of a movement.


class Server(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


def picture(page, selector, **options):
    data = page.locator(selector).screenshot(omit_background=True, animations="allow", **options)
    return Image.open(io.BytesIO(data)).convert("RGBA")


def save(image, name, width=None):
    if width:
        image = image.resize((width, round(image.height * width / image.width)), Image.LANCZOS)
    image.save(DOCS / name, quality=88, method=6)


def open_page(browser, address, sharpness):
    page = browser.new_page(viewport=STAGE, device_scale_factor=sharpness)
    page.add_init_script("if (top !== window) top.enter(window);")
    page.goto(address)
    page.wait_for_selector("body[data-ready]")
    return page


def film(page):
    """The pictures of the animation and how long each one stays."""
    count = page.evaluate("film.length")
    # Start as if the animation had just played, because it repeats.
    page.evaluate("index => film.play(index)", count - 1)
    finish(page)
    pictures, times, first = [], [], 0
    for index in range(count):
        part = page.evaluate("index => film.play(index)", index)
        step = part.get("step", STEP)
        while page.evaluate("time => film.step(time)", step):
            pictures.append(picture(page, "#stage"))
            times.append(step)
        if part.get("first"):
            first = len(pictures)
        every = part.get("every", part["hold"])
        for _ in range(part["hold"] // every):
            pictures.append(picture(page, "#stage"))
            times.append(every)
            page.evaluate("time => film.step(time)", every)
    return pictures[first:] + pictures[:first], times[first:] + times[:first]


def finish(page):
    while page.evaluate("film.step(10000)"):
        pass


def main():
    handler = functools.partial(Server, directory=ROOT)
    server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{server.server_port}/tools/readme/index.html"
    browser_path = sys.argv[1] if len(sys.argv) > 1 else None

    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=browser_path)
        page = open_page(browser, address, WIDTH / STAGE["width"])
        pictures, times = film(page)
        page.close()
        page = open_page(browser, address, 2)
        for card in page.locator(".feature").all():
            name = card.get_attribute("id")
            save(picture(page, f"#{name}"), f"{name}.webp")
        save(picture(page, "#maps"), "maps.webp", 1700)
        save(picture(page, "#download"), "download.webp")
        page.set_viewport_size({"width": 3224, "height": 1824})
        page.evaluate("showSettings()")
        finish(page)
        save(picture(page, "#stage"), "settings.webp", 2400)
        browser.close()

    save(pictures[0], "demo-still.webp")
    pictures[0].save(
        DOCS / "demo.webp",
        save_all=True,
        append_images=pictures[1:],
        duration=times,
        loop=0,
        quality=76,
        method=2,
    )


main()
