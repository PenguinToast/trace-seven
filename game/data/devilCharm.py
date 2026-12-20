"""Restore the lettering on the one Uprising card printed with bleed in Catalan.

Use the identical German hardware frame. Keep the compositor's line breaks and
spacing on this card, including the Valencian wording and the italic caption.
Coordinates are in the final 750 × 1050 print, with supersampled ink only.
"""
from io import BytesIO

import cv2
import numpy as np
import pymupdf
from PIL import Image, ImageDraw, ImageFont

from traditionalPrint import glyph


scale = 6
ink = (15, 12, 9)


def _face(data):
    return ImageFont.truetype(BytesIO(data), 200, layout_engine=ImageFont.Layout.BASIC)


def _embedded(doc, family, letters):
    # Font subsets on the sheets have different coverage. Never substitute
    # a missing-glyph box, and do not write the embedded fonts to disk.
    for ref in sorted({f[0] for page in doc for f in page.get_fonts() if f[3].endswith(family)}):
        data = doc.extract_font(ref)[3]
        font = pymupdf.Font(fontbuffer=data)
        if all(font.has_glyph(ord(c)) for c in set(letters)):
            return _face(data)
    raise ValueError(f'Check {family} subset for Catalan Devil Charm')


def _paper(image, adjacent):
    # Adjacent Anarch hardware carries the same background. Recover the
    # watermark behind the removed ink, interpolating only shared strokes.
    for rect in [(233, 51, 568, 90), (84, 592, 295, 629), (84, 652, 670, 884)]:
        paper = np.array(image.crop(rect))
        missing = cv2.dilate((paper[:, :, 0] < 210).astype('uint8'), np.ones((7, 7), np.uint8))
        for donor in adjacent:
            patch = np.array(donor.crop(rect))
            clear = cv2.erode((patch[:, :, 0] >= 210).astype('uint8'), np.ones((5, 5), np.uint8))
            use = (clear & missing) != 0
            paper[use] = patch[use]
            missing[use] = 0
        image.paste(Image.fromarray(cv2.inpaint(paper, missing, 3, cv2.INPAINT_NS)), rect)


def typeset(image, adjacent, ca, de, rebellion):
    lines = [
        ('Quan t’enfrontes amb un gel, pots eliminar', 685.4,
         [(91, 164), (174, 310), (320, 376), (386, 419), (428, 472), (482, 537), (546, 658)]),
        ('aquest maquinari del joc. Si ho fas, eixe gel', 720.8,
         [(91, 175), (185, 323), (332, 369), (377, 424), (435, 457), (467, 499),
          (509, 551), (561, 612), (621, 657)]),
        ('obté -6 de força durant la resta de la', 756.1,
         [(91, 147), (157, 182), (192, 221), (231, 296), (306, 393), (402, 424),
          (434, 495), (504, 534), (543, 565)]),
        ('incursió.', 791.5, [(92, 205)]),
    ]
    caption = 'Una senzilla caixa menuda, vessant temptació.'
    main = _embedded(rebellion, 'MinionPro-NSG-Regular',
                     set(''.join(s for s, _, _ in lines)) - set('QS-’'))
    italic = _embedded(ca, 'MinionPro-It', set(caption) - {'z'})
    italic_z = _embedded(de, 'MinionPro-It', 'z')
    typeface = _embedded(rebellion, 'Orbitron-Black', 'MAQUINARI:')
    # MuPDF's built-in Roman face supplies the few missing serif capitals.
    roman = _face(pymupdf.Font('tiro').buffer)
    bold = _face(pymupdf.Font('tibo').buffer)
    _paper(image, adjacent)
    mask = Image.new('L', (image.width * scale, image.height * scale))

    def text(word, face, x, right, baseline, size, substitutes=None, top=None):
        stamp = Image.new('L', ((len(word) + 1) * 220, 300))
        draw = ImageDraw.Draw(stamp)
        cursor = 32
        for letter in word:
            f = (substitutes or {}).get(letter, face)
            draw.text((cursor, 210), letter, font=f, anchor='ls', fill=255,
                      stroke_width=1 if face == bold else 0)
            cursor += f.getlength(letter)
            if letter == '’':
                cursor -= 26  # Tuck the lower-case e under the apostrophe.
        l, t, r, b = stamp.getbbox()
        y = baseline + (t - 210) * size / 200 if top is None else top
        bottom = baseline + (b - 210) * size / 200 if top is None else baseline
        dims = (round((right - x) * scale), round((bottom - y) * scale))
        mask.paste(stamp.crop((l, t, r, b)).resize(dims, Image.Resampling.LANCZOS),
                   (round(x * scale), round(y * scale)))

    # The title's initial is a large capital. The remaining small caps
    # retain their original widths, overshoots, and high acute accent.
    title = 'Amulet demoníac'
    spans = [(257, 282), (284, 309), (311, 332), (334, 349), (352, 368), (370, 387),
             (398, 418), (421, 437), (440, 464), (467, 486), (488, 509), (511, 520),
             (523, 542), (544, 561)]
    for i, (c, (x, r)) in enumerate(zip(title.upper().replace(' ', ''), spans, strict=True)):
        top = 57 if not i or c == 'Í' else 64.3 if c in 'OC' else 64.8
        text(c, bold, x, r, 82.8 if c in 'OCU' else 82.3, 0, top=top)
    spans = [(91, 110), (111, 126), (127, 142), (143, 158), (160, 163.5),
             (166, 180), (182, 196), (198.5, 212), (214, 218), (221, 224.5)]
    for c, (x, r) in zip('MAQUINARI:', spans, strict=True):
        text(c, typeface, x, r, 621 if c == 'Q' else 620, 0,
             top=606 if c == ':' else 600.5)
    # The unique diamond and thin square lettering of "Xip" are absent
    # from the embedded display face. Match their outline on the source.
    ImageDraw.Draw(mask).polygon([(x*scale, y*scale) for x, y in
                                  [(241, 72.5), (248, 65.5), (255, 72.5), (248, 79.5)]], fill=255)
    subtype = glyph(f'<svg width="{38*scale}" height="{25*scale}" viewBox="0 0 38 25">'
                    '<path fill="none" stroke="black" stroke-width="2.2" '
                    'd="M2 1L15 20 M15 1L2 20 M19 1V4 M19 6V20 M24 24V6.5H32'
                    'Q35 6.5 35 9.5V16 Q35 19 32 19H24"/></svg>')
    mask.paste(subtype, (233*scale, 600*scale))
    for line, y, spans in lines:
        for word, (x, r) in zip(line.split(), spans, strict=True):
            text(word, main, x, r, y, 33.4, dict.fromkeys('QS-’', roman))
    spans = [(93, 134), (142, 219), (227, 281), (290, 380), (390, 464), (472, 576)]
    for word, (x, r) in zip(caption.split(), spans, strict=True):
        text(word, italic, x, r, 841.6, 27, {'z': italic_z})
    image.paste(ink, mask=mask.resize(image.size, Image.Resampling.LANCZOS))
    return image
