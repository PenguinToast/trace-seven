"""Trace the Overdrive lettering from the shipped Barlow fonts. Requires fontTools.

Run from any directory after updating the typefaces. These small SVG alphabets
let a standalone image use the print design under the game's locked SVG policy.
Barlow and Barlow Condensed are licensed under the SIL Open Font License.
See public/barlow-OFL.txt and public/barlowcondensed-OFL.txt.
"""
import json
from pathlib import Path
from string import ascii_letters, ascii_uppercase, digits

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

game = Path(__file__).resolve().parents[1]


def pair_adjustment(lookup, left, right):
    # Barlow stores both individual pairs and groups of similarly shaped letters.
    for table in lookup.SubTable:
        if left not in table.Coverage.glyphs:
            continue
        if table.Format == 1:
            pairs = table.PairSet[table.Coverage.glyphs.index(left)]
            pair = next((p for p in pairs.PairValueRecord if p.SecondGlyph == right), None)
            if not pair:
                continue
        else:
            row = table.ClassDef1.classDefs.get(left, 0)
            column = table.ClassDef2.classDefs.get(right, 0)
            pair = table.Class1Record[row].Class2Record[column]
        return pair.Value1.XAdvance
    return 0


def alphabet(name, chars):
    font = TTFont(game / "public" / (name + ".ttf"))
    assert font["head"].unitsPerEm == 1000
    glyphs = font.getGlyphSet()
    names = {c: font.getBestCmap()[ord(c)] for c in chars}
    letters = {}
    for char, glyph in names.items():
        pen = SVGPathPen(glyphs)
        glyphs[glyph].draw(pen)
        letters[char] = {"width": glyphs[glyph].width, "path": pen.getCommands()}
    positions = font["GPOS"].table
    kern = next(f.Feature for f in positions.FeatureList.FeatureRecord if f.FeatureTag == "kern")
    lookups = [positions.LookupList.Lookup[i] for i in kern.LookupListIndex]
    pairs = {}
    for a, left in names.items():
        for b, right in names.items():
            adjust = sum(pair_adjustment(lookup, left, right) for lookup in lookups)
            if adjust:
                pairs[a + b] = adjust
    return {"letters": letters, "pairs": pairs}


faces = {
    "title": alphabet("barlowcondensed-BarlowCondensed-BoldItalic", ascii_uppercase + digits + " "),
    "label": alphabet("barlowcondensed-BarlowCondensed-SemiBold", ascii_uppercase),
    "body": alphabet("barlow-Barlow-Medium", ascii_letters + digits + " &()+,.-’ﬁﬂ"),
}
(game / "server/overdriveGlyphs.json").write_text(json.dumps(faces, separators=(",", ":")) + "\n")
