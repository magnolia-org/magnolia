# makes src/media/remixicon-centered.woff2, run it again after updating remixicon.
# needs: pip install fonttools brotli
#
# remixicon puts the baseline at 85% of an icon's height. browsers round that to a whole pixel, so
# most sizes end up off center. at the bottom of the icon it is always whole.

from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "node_modules/remixicon/fonts/remixicon.ttf"
TARGET = ROOT / "src/media/remixicon-centered.woff2"

font = TTFont(SOURCE)
hhea, os2 = font["hhea"], font["OS/2"]
shift = -hhea.descent

glyphs = font["glyf"]
for name in glyphs.keys():
    glyph = glyphs[name]
    # the others are made of these, and move along
    if glyph.numberOfContours > 0:
        glyph.coordinates.translate((0, shift))
metrics = font["hmtx"].metrics
for name in glyphs.keys():
    glyph = glyphs[name]
    glyph.recalcBounds(glyphs)
    # remixicon leaves the left margin at 0, which moves icons there once their bounds are right
    metrics[name] = (metrics[name][0], getattr(glyph, "xMin", 0))

hhea.ascent = os2.sTypoAscender = font["head"].unitsPerEm
hhea.descent = os2.sTypoDescender = 0
hhea.lineGap = os2.sTypoLineGap = 0
os2.usWinAscent += shift
os2.usWinDescent = max(0, os2.usWinDescent - shift)

font.flavor = "woff2"
font.save(TARGET)
