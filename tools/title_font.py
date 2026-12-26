"""Prepares the font that the overlay compares titles in the game with.

Keeps only the letters of the map names, and stores the kerning of the pairs in
them as a simple table that `title.rs` can read. Run it again when
`ui/maps.json` changes. A test in `title.rs` fails if a letter is missing.

Usage: python tools/title_font.py <Roboto-Light.ttf>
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
TARGET = ROOT / "crates/core/fonts/roboto-titles.ttf"


def names():
    for realm in json.loads((ROOT / "ui/maps.json").read_text("utf-8")):
        for map in realm["maps"]:
            yield from (name.upper() for name in map["name"].values())


def main(source):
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
    for pair in sorted({pair for name in names() for pair in pairwise(name)}):
        left, right = pair
        if move := width(left + right) - width(left) - width(right):
            kerning[glyphs[ord(left)], glyphs[ord(right)]] = move

    options = Options(layout_features=[], hinting=False, name_IDs=[0, 1, 2, 5, 13, 14])
    subsetter = Subsetter(options)
    subsetter.populate(text="".join(names()))
    subsetter.subset(font)

    pairs = KernTable_format_0()
    pairs.coverage, pairs.tupleIndex, pairs.kernTable = 1, None, kerning
    font["kern"] = table = newTable("kern")
    table.version, table.kernTables = 0, [pairs]
    font.save(TARGET)
    print(f"{TARGET.stat().st_size} bytes, {len(kerning)} pairs")


if __name__ == "__main__":
    main(sys.argv[1])
