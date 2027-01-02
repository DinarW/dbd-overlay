"""Prepares the fonts that the overlay compares text in the game with.

Keeps only the letters that are needed. Run it again when `ui/maps.json`,
`ui/killers.json` or `continue.txt` changes. A test fails if a letter is missing.

Usage: python tools/game_fonts.py <Roboto-Light.ttf> <Roboto-Bold.ttf> <Roboto-Medium.ttf>
Needs: pip install fonttools
"""

import json
import sys
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont

ROOT = Path(__file__).parent.parent
FONTS = ROOT / "crates/core/fonts"


def titles():
    for realm in json.loads((ROOT / "ui/maps.json").read_text("utf-8")):
        for map in realm["maps"]:
            yield from map["name"].values()


def killers():
    for killer in json.loads((ROOT / "ui/killers.json").read_text("utf-8")):
        yield from killer["name"].values()


def buttons():
    return (FONTS / "continue.txt").read_text("utf-8").split()


def make(source, texts, target):
    font = TTFont(source)
    options = Options(layout_features=[], hinting=False, name_IDs=[0, 1, 2, 5, 13, 14])
    subsetter = Subsetter(options)
    subsetter.populate(text="".join(texts).upper())
    subsetter.subset(font)
    font.save(FONTS / target)
    print(f"{target}: {(FONTS / target).stat().st_size} bytes")


if __name__ == "__main__":
    light, bold, medium = sys.argv[1:]
    make(light, titles(), "roboto-titles.ttf")
    make(bold, buttons(), "roboto-buttons.ttf")
    make(medium, killers(), "roboto-killers.ttf")
