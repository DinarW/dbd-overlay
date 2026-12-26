"""Prepares the fonts that the overlay compares text in the game with.

Keeps only the letters that are needed. The game moves some pairs of letters
closer together in titles, but not on buttons, so the titles' font also gets a
simple table of these pairs that `shape.rs` can read. Run it again when
`ui/maps.json` or `continue.txt` changes. A test fails if a letter is missing.

Usage: python tools/game_fonts.py <Roboto-Light.ttf> <Roboto-Bold.ttf>
Needs: pip install fonttools uharfbuzz
"""

import json
import sys
from itertools import pairwise
from pathlib import Path

import uharfbuzz as hb
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0

ROOT = Path(__file__).parent.parent
FONTS = ROOT / "crates/core/fonts"


def titles():
    for realm in json.loads((ROOT / "ui/maps.json").read_text("utf-8")):
        for map in realm["maps"]:
            yield from map["name"].values()


def buttons():
    return (FONTS / "continue.txt").read_text("utf-8").split()


def make(source, texts, target, *, close_pairs):
    texts = [text.upper() for text in texts]
    font = TTFont(source)
    shaper = hb.Font(hb.Face(hb.Blob.from_file_path(source)))
    glyphs = font.getBestCmap()

    def width(text):
        buffer = hb.Buffer()
        buffer.add_str(text)
        buffer.guess_segment_properties()
        hb.shape(shaper, buffer)
        return sum(position.x_advance for position in buffer.glyph_positions)

    kerning = {}
    pairs = {pair for text in texts for pair in pairwise(text)} if close_pairs else set()
    for pair in sorted(pairs):
        left, right = pair
        if move := width(left + right) - width(left) - width(right):
            kerning[glyphs[ord(left)], glyphs[ord(right)]] = move

    options = Options(layout_features=[], hinting=False, name_IDs=[0, 1, 2, 5, 13, 14])
    subsetter = Subsetter(options)
    subsetter.populate(text="".join(texts))
    subsetter.subset(font)

    if kerning:
        part = KernTable_format_0()
        part.coverage, part.tupleIndex, part.kernTable = 1, None, kerning
        font["kern"] = table = newTable("kern")
        table.version, table.kernTables = 0, [part]
    font.save(FONTS / target)
    print(f"{target}: {(FONTS / target).stat().st_size} bytes, {len(kerning)} pairs")


if __name__ == "__main__":
    light, bold = sys.argv[1:]
    make(light, titles(), "roboto-titles.ttf", close_pairs=True)
    make(bold, buttons(), "roboto-buttons.ttf", close_pairs=False)
