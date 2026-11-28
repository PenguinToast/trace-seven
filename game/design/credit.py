"""Rebuild the inline credit glyph from the UI's SVG path. Requires fontTools."""
import json
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path

game = Path(__file__).resolve().parents[1]
pen = TTGlyphPen(None)
# Match Barlow's vertical metrics and center the gem on its capital digits.
# One 24-unit SVG grid = one 1200-unit em. The glyph has 90-unit side bearings.
path = json.loads((game / "data/creditPath.json").read_text())
parse_path(path, TransformPen(pen, (50, 0, 0, -50, -210, 1020)))

font = FontBuilder(1200, isTTF=True)
font.setupGlyphOrder([".notdef", "credit"])
font.setupCharacterMap({0x20A1: "credit"})
font.setupGlyf({".notdef": TTGlyphPen(None).glyph(), "credit": pen.glyph()})
font.setupHorizontalMetrics({".notdef": (0, 0), "credit": (780, 90)})
font.setupHorizontalHeader(ascent=1200, descent=-240)
font.setupOS2(sTypoAscender=1200, sTypoDescender=-240, usWinAscent=1200, usWinDescent=240)
font.setupNameTable({"familyName": "Game Credit", "styleName": "Regular", "psName": "GameCredit"})
font.setupPost()
font.font["head"].created = font.font["head"].modified = 2082844800  # Unix epoch
font.save(game / "public/credit.ttf")
