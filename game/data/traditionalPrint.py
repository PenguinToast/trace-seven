"""Typeset the Traditional Chinese inspector rules on the publisher's card stock."""
import json
import re
import shutil
import subprocess
from functools import lru_cache
from pathlib import Path

import pymupdf
from PIL import Image, ImageDraw, ImageFont

here = Path(__file__).resolve().parent
font_file = 'NotoSansCJKtc-Medium.otf'
font_source = {
    'url': 'https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/TraditionalChinese/' + font_file,
    'sha256': '2905dd3de65d7b7de764596e2294978407986f4cc0a66c9584c5b95c5aa9572e',
}
opening = '（「《'
closing = '，：。！；、）」》'
scale = 4


def glyph(svg):
    svg = svg.replace('1em', '96').replace('currentColor', 'black')
    with pymupdf.open(stream=svg.encode(), filetype='svg') as doc:
        pixels = doc[0].get_pixmap(alpha=True)
        return Image.frombytes('RGBA', (pixels.width, pixels.height), pixels.samples).getchannel('A')


def inspector(locale):
    bun = ['bun'] if shutil.which('bun') else ['./with-bun', 'bun']
    return json.loads(subprocess.check_output(
        [*bun, '--no-env-file', '--no-install', 'data/printRules.tsx', locale], cwd=here.parent))


def can_break(prev, next_token):
    # Keep punctuation, signs and currency units with the corresponding text.
    return (prev not in opening + '•+-' and next_token not in closing + ':;'
            and not (prev in ('[subroutine]', '[interrupt]', '→') or next_token == '→')
            and not ((prev.isdigit() or prev == 'X') and next_token.startswith('[')))


def paper(image, box, program, trash_corner):
    # The sheets are flattened. Interpolate the stock under the dark strokes
    # from nearby unprinted pixels. Keep symbols protruding into the corners.
    import cv2
    import numpy as np

    # All reviewed panel coordinates (including cutouts) are in 450 × 630
    # units. Sample the paper at the source density, even for HD sheets.
    factor = image.width / 450

    def pixel(v):
        return round(v * factor)

    rect = tuple(map(pixel, box))
    left, top, _, bottom = rect
    stock = image.crop(rect).convert('RGB')
    gray = np.array(stock.convert('L'))
    peak = cv2.dilate(gray, np.ones((2 * pixel(10) + 1,) * 2, np.uint8))
    mask = cv2.dilate((peak - gray > 54).astype(np.uint8), np.ones((2 * pixel(2) + 1,) * 2, np.uint8))
    if program:
        mask[:pixel(4), pixel(398) - left:] = 0
        mask[:pixel(9), pixel(406) - left:] = 0
        if bottom > pixel(565):
            mask[pixel(565) - top:, :pixel(96) - left] = 0
    if trash_corner:
        mask[pixel(568) - top:, pixel(391) - left:] = 0
    return Image.fromarray(cv2.inpaint(np.array(stock), mask, pixel(4), cv2.INPAINT_NS))


class Printer:
    def __init__(self, path, locale='zh-Hant', boxes=None):
        self.boxes = boxes if boxes is not None else json.loads((here / 'traditionalPanels.json').read_text())
        # TC centers punctuation in the em. SC puts it at the left edge.
        self.left_aligned = closing if locale == 'zh-Hans' else '）」》'
        data = inspector(locale)
        self.rules = data['rules']
        self.symbols = {k: glyph(svg) for k, svg in data['symbols'].items()}
        self.font = ImageFont.truetype(str(path), 96, layout_engine=ImageFont.Layout.BASIC)
        if self.boxes.keys() - self.rules.keys():
            raise ValueError(f'Unknown {locale} printing in panel index')
        font = pymupdf.Font(fontfile=str(path))
        characters = set(''.join(self.rules[k] for k in self.boxes))
        missing = {c for c in characters if not c.isspace() and not font.has_glyph(ord(c))}
        if missing:
            raise ValueError(f'Missing {locale} characters: {missing}')

    @lru_cache(maxsize=4096)
    def advance(self, c):
        if c in self.symbols:
            return 0.66 if c == '[credit]' else 1.06
        if c in opening + closing:
            return 0.62
        return self.font.getlength(c) / 96

    def layout(self, rules, width, height, size, program):
        lines = []
        y = 0
        for part in rules.splitlines(keepends=True):
            para = part.rstrip('\r\n\u2028')
            tokens = re.findall(r'\[[\w-]+\]|\d+|.', para)
            if ''.join(tokens) != para:
                raise ValueError(para)
            cost = para.find('：')
            offset = 0
            while tokens:
                remaining = width - (15 if program and not lines else 0)
                end = 0
                for i, c in enumerate(tokens):
                    remaining -= size * self.advance(c)
                    if remaining < 0:
                        break
                    if i + 1 == len(tokens) or can_break(c, tokens[i + 1]):
                        end = i + 1
                if not end or y + size > height:
                    return None
                # Avoid leaving a lone character or punctuation on the next line.
                if 0 < len(tokens) - end < 3 and end > 6:
                    while end > 3 and (len(tokens) - end < 3 or not can_break(tokens[end - 1], tokens[end])):
                        end -= 1
                lines.append((y, tokens[:end], cost - offset))
                offset += len(''.join(tokens[:end]))
                tokens = tokens[end:]
                y += size * 1.17
            if not part.endswith('\u2028'):
                y += size * 0.27
        return lines

    @lru_cache(maxsize=8192)
    def ink(self, c, bold):
        if c in self.symbols:
            return self.symbols[c]
        if c.startswith('[') and not re.fullmatch(r'\[\d+\]', c):
            raise ValueError('Unknown symbol ' + c)
        w = max(96, round(self.advance(c) * 96))
        mask = Image.new('L', (w, 96))
        # ASCII punctuation and trace brackets extend below the CJK baseline.
        baseline = 74 if c == ';' else 78 if c == '/' or c.startswith('[') else 83
        ImageDraw.Draw(mask).text((w / 2, baseline), c, anchor='ms', font=self.font, fill=255,
                                  stroke_width=2 if bold else 0)
        return mask

    def render(self, key, image, program):
        box = self.boxes[key]
        left, top, right, bottom = box
        if not (0 <= left < right <= 450 and 0 <= top < bottom <= 630 and image.width * 7 == image.height * 5):
            raise ValueError('Invalid print area for ' + key)
        # Leave space for the strength badge and round faction emblem on programs.
        width = right - left - 10
        trash_corner = key in ('34038', '34129', '35082')
        height = (min(bottom, 564) if program or trash_corner else bottom) - top - 7
        rules = self.rules[key]
        for quarter in range(78, 43, -1):
            size = quarter / 4
            lines = self.layout(rules, width, height, size, program)
            if lines:
                break
        else:
            raise ValueError('Rules do not fit on ' + key)

        stock = paper(image, box, program, trash_corner)
        panel = stock.resize(((right - left) * scale, (bottom - top) * scale))
        reminder = False
        for y, line, cost in lines:
            x = 5
            for c in line:
                if c == '（':
                    reminder = True
                w = self.advance(c) * size
                if c != ' ':
                    mask = self.ink(c, cost >= 0 and not reminder)
                    mw = size * mask.width / mask.height
                    # Corner brackets occupy one side of the full-width em.
                    dx = w - mw if c in opening else 0 if c in self.left_aligned else (w - mw) / 2
                    dest = round((x + dx) * scale), round((4 + y) * scale)
                    mask = mask.resize((round(mw * scale), round(size * scale)), Image.Resampling.LANCZOS)
                    panel.paste((72, 66, 65) if reminder else (19, 17, 18), dest, mask)
                if c == '）':
                    reminder = False
                x += w
                cost -= len(c)
        dest = (round(left * image.width / 450), round(top * image.height / 630))
        image.paste(panel.resize(stock.size, Image.Resampling.LANCZOS), dest)
        return size


@lru_cache(maxsize=1)
def printer(cache):
    return Printer(cache / font_file)
