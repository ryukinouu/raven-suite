#!/usr/bin/env python3
"""Builds the fonts the hub offers in Settings (src/assets/fonts/*.woff2).

They are the reading families of PSP-Journal's reader, made for a window instead of the PSP's
screen: the same open-licensed fonts, cut down to the letters the interface uses, with a weight
range where the font has one, and saved as WOFF2. Changed fonts get names of their own, as their
licences ask ("Raven Serif" and so on); each file keeps its copyright and licence notes, and the
licence texts are in src/assets/fonts/licenses.

The results are committed, so this only runs again when the choice of fonts changes.
Needs fonttools and brotli (pip install fonttools brotli).

    python tools/make-fonts.py [--cache DIR]
"""

from __future__ import annotations

import argparse
import io
import urllib.request
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src" / "assets" / "fonts"

GF = "https://raw.githubusercontent.com/google/fonts/main/ofl/"
# OpenDyslexic is not on Google Fonts: its own repository, at a fixed commit.
OD = "https://raw.githubusercontent.com/antijingoist/opendyslexic/77bda89f3f2069c78d81d33de43b461c2de6c48e/"
SOURCES = {
    "Literata.ttf": GF + "literata/Literata%5Bopsz%2Cwght%5D.ttf",
    "Literata-OFL.txt": GF + "literata/OFL.txt",
    "AtkinsonNext.ttf": GF + "atkinsonhyperlegiblenext/AtkinsonHyperlegibleNext%5Bwght%5D.ttf",
    "AtkinsonNext-OFL.txt": GF + "atkinsonhyperlegiblenext/OFL.txt",
    "CharisSIL-Regular.ttf": GF + "charissil/CharisSIL-Regular.ttf",
    "CharisSIL-Bold.ttf": GF + "charissil/CharisSIL-Bold.ttf",
    "CharisSIL-OFL.txt": GF + "charissil/OFL.txt",
    "Bitter.ttf": GF + "bitter/Bitter%5Bwght%5D.ttf",
    "Bitter-OFL.txt": GF + "bitter/OFL.txt",
    "Nunito.ttf": GF + "nunito/Nunito%5Bwght%5D.ttf",
    "Nunito-OFL.txt": GF + "nunito/OFL.txt",
    "OpenDyslexic-Regular.otf": OD + "compiled/OpenDyslexic-Regular.otf",
    "OpenDyslexic-Bold.otf": OD + "compiled/OpenDyslexic-Bold.otf",
    "OpenDyslexic-OFL.txt": OD + "OFL.txt",
}

# The interface's weights run from 400 to 750.
WEIGHTS = (400, 800)

# family, licence text, then each file: (name, source, axes or None, style)
FAMILIES = [
    # Literata has an optical-size axis: a low value gives the sturdier letters small text needs.
    ("Raven Serif", "Literata-OFL.txt", [("RavenSerif", "Literata.ttf", {"opsz": 12, "wght": WEIGHTS}, "Regular")]),
    ("Raven Sans", "AtkinsonNext-OFL.txt", [("RavenSans", "AtkinsonNext.ttf", {"wght": WEIGHTS}, "Regular")]),
    ("Raven Classic", "CharisSIL-OFL.txt", [
        ("RavenClassic-Regular", "CharisSIL-Regular.ttf", None, "Regular"),
        ("RavenClassic-Bold", "CharisSIL-Bold.ttf", None, "Bold"),
    ]),
    ("Raven Slab", "Bitter-OFL.txt", [("RavenSlab", "Bitter.ttf", {"wght": WEIGHTS}, "Regular")]),
    ("Raven Rounded", "Nunito-OFL.txt", [("RavenRounded", "Nunito.ttf", {"wght": WEIGHTS}, "Regular")]),
    ("Raven Dyslexic", "OpenDyslexic-OFL.txt", [
        ("RavenDyslexic-Regular", "OpenDyslexic-Regular.otf", None, "Regular"),
        ("RavenDyslexic-Bold", "OpenDyslexic-Bold.otf", None, "Bold"),
    ]),
]


def span(first: int, last: int) -> set[int]:
    return set(range(first, last + 1))


# What the interface and people's own words in it can hold: Latin with its accents, punctuation,
# and the few signs the pages use. Anything else falls back to the system's font.
KEEP = (
    span(0x20, 0x7E) | span(0xA0, 0xFF)     # ASCII, Latin-1
    | span(0x100, 0x17F)                    # Latin Extended-A
    | span(0x2010, 0x2027) | span(0x2030, 0x205E)   # dashes, quotes, the ellipsis, bullets
    | {0x20AC, 0x2122, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0xFFFD}
)


def fetch(cache: Path) -> None:
    cache.mkdir(parents=True, exist_ok=True)
    for name, url in SOURCES.items():
        dest = cache / name
        if dest.exists() and dest.stat().st_size > 0:
            continue
        print(f"  downloading {name}")
        request = urllib.request.Request(url, headers={"User-Agent": "font-build-script/1.0"})
        with urllib.request.urlopen(request, timeout=120) as response:
            dest.write_bytes(response.read())


def rename(font: TTFont, family: str, style: str) -> None:
    """Gives a changed font its own name, and keeps the original's copyright and licence."""
    full = family if style == "Regular" else f"{family} {style}"
    ps = f"{family.replace(' ', '')}-{style}"
    values = {1: family, 2: style, 3: f"{ps};RavenSuite", 4: full, 6: ps, 16: family, 17: style}
    name = font["name"]
    name.names = [n for n in name.names if n.nameID in (0, 7, 8, 9, 11, 12, 13, 14)]
    for name_id, value in values.items():
        name.setName(value, name_id, 3, 1, 0x409)
        name.setName(value, name_id, 1, 0, 0)
    if "CFF " in font:
        # CFF outlines carry their names a second time.
        cff = font["CFF "].cff
        cff.fontNames = [ps]
        top = cff.topDictIndex[0]
        top.FullName = full
        top.FamilyName = family


def make(source: Path, axes: dict | None, family: str, style: str, out: Path) -> None:
    font = TTFont(io.BytesIO(source.read_bytes()))
    unicodes = sorted(set(font.getBestCmap()) & KEEP)

    options = subset.Options()
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.glyph_names = False
    options.hinting = True
    options.drop_tables += ["DSIG", "meta"]
    cut = subset.Subsetter(options)
    cut.populate(unicodes=unicodes)
    cut.subset(font)
    # After the cut, not before it: a font limited to part of its weights first loses the
    # variation data the cut then looks for.
    if axes and "fvar" in font:
        font = instancer.instantiateVariableFont(font, axes, inplace=False)

    rename(font, family, style)
    # No time of its own, so a font that did not change is the same file again.
    font["head"].modified = font["head"].created
    font.recalcTimestamp = False
    font.flavor = "woff2"
    buffer = io.BytesIO()
    font.save(buffer, reorderTables=False)
    data = buffer.getvalue()
    if not (out.exists() and out.read_bytes() == data):
        out.write_bytes(data)
    print(f"  {out.name:<28} {len(unicodes):>4} characters  {len(data) / 1024:6.1f} KB")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--cache", type=Path, default=ROOT / "tools" / ".font-cache",
                        help="where the downloaded fonts are kept")
    cache: Path = parser.parse_args().cache

    print("Fetching the fonts")
    fetch(cache)
    print("Building")
    (OUT / "licenses").mkdir(parents=True, exist_ok=True)
    for family, licence, files in FAMILIES:
        for name, source, axes, style in files:
            make(cache / source, axes, family, style, OUT / f"{name}.woff2")
        text = (cache / licence).read_text(encoding="utf-8").replace("\r\n", "\n")
        (OUT / "licenses" / licence).write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
