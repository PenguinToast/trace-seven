"""Typeset localized stock where no translated printing is available."""
import hashlib
import json
import math
import re
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache

import pymupdf
from PIL import Image, ImageDraw, ImageFont

from printHeaders import headers
from printAreas import corners, rules_area
from traditionalPrint import glyph, here, inspector


latin = 'https://raw.githubusercontent.com/notofonts/noto-fonts/ffebf8c1ee449e544955a7e813c54f9b73848eac/hinted/ttf/'
cjk = 'https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/'
fonts = {
    'body': (latin + 'NotoSans/NotoSans-SemiCondensedMedium.ttf',
             '3e688192da9b04861d12f7101169c292f2a24c53573ffb87c6f479da4bc4023d'),
    'title': (latin + 'NotoSerif/NotoSerif-SemiCondensedBold.ttf',
              'e5c27bf1eb1e93e6e489f339c6039d33066f2a290e5ee09c6de455e7e0ac28a2'),
    'flavor': (latin + 'NotoSerif/NotoSerif-SemiCondensedItalic.ttf',
               'e19e587588c115509774fbae1b0a260e54831bbfc47e00abb499e9c6eaac7495'),
    'ja': (cjk + 'Japanese/NotoSansCJKjp-Medium.otf',
           'dd523e580e3413c480b2d701bf64e534c20f8419e3cfb6a44c2bdcd8d2a6c052'),
    'ko': (cjk + 'Korean/NotoSansCJKkr-Medium.otf',
           '15c12166634936c31307b91bd049d95b4ba30c248e8c389b5388f75ae8ba90d6'),
}
em = 80
scale = 3
ink = (21, 19, 20)
opening = '（「『《(«“‘'
closing = '、。！？」』）》：；，,.!?):;»”’ーっゃゅょァィゥェォッャュョ'
star = 'M12 2 15 9H23L17 14 19 22 12 17 5 22 7 14 1 9H9Z'
icons = {'♦': 'M12 3 21 12 12 21 3 12Z', '−': 'M2 11H22V13H2Z',
         '↑': 'M11 23V7L6 12V9L12 2L18 9V12L13 7V23Z',
         '★': star, '☆': star,
         '→': 'M1 11H17L12 6H15L22 12L15 18H12L17 13H1Z'}


def at_resolution(rect, width):
    """Round shared coordinates once so adjoining fields still meet."""
    return tuple(round(x * width / 450) for x in rect)


def blank(image, rect, exclusions):
    """Clear ink inside a text field without touching the frame or badges."""
    import cv2
    import numpy as np

    ratio = image.width / 450
    l, t, r, b = rect
    assert 0 <= l < r <= image.width and 0 <= t < b <= image.height
    field = np.array(image.crop(rect))
    gray = cv2.cvtColor(field, cv2.COLOR_RGB2GRAY)

    def kernel(radius):
        diameter = 2 * round(radius * ratio) + 1
        return np.ones((diameter, diameter), np.uint8)

    if min(gray.shape) <= 35 * ratio:
        strokes = gray < 115
    else:
        peak = cv2.dilate(gray, kernel(8))
        strokes = peak - gray > 47
    mask = cv2.dilate(strokes.astype(np.uint8), kernel(2))
    for x, y, x2, y2 in exclusions:
        if x < r and y < b and x2 > l and y2 > t:
            mask[max(0, y-t):y2-t, max(0, x-l):x2-l] = 0
    return Image.fromarray(cv2.inpaint(field, mask, round(4 * ratio), cv2.INPAINT_NS))


class Typeface:
    def __init__(self, path, symbols):
        self.font = ImageFont.truetype(str(path), em, layout_engine=ImageFont.Layout.BASIC)
        self.symbols = symbols

    @lru_cache(maxsize=16384)
    def width(self, token):
        if token in self.symbols:
            return 0.65 if token in ('[credit]', '−', '♦') else 1.04
        return self.font.getlength(token) / em

    @lru_cache(maxsize=4096)
    def stamp(self, token, bold):
        if token in self.symbols:
            mask = self.symbols[token]
            width = self.width(token)
            size = 0.8 if token in ('−', '♦') else 1
            return mask, (width - size) / 2, -0.37 - size / 2, size, size
        stroke = 2 if bold else 0
        l, t, r, b = self.font.getbbox(token, anchor='ls', stroke_width=stroke)
        mask = Image.new('L', (r-l, b-t))
        ImageDraw.Draw(mask).text((-l, -t), token, anchor='ls', font=self.font, fill=255, stroke_width=stroke)
        return mask, l/em, t/em, (r-l)/em, (b-t)/em

    def draw(self, panel, token, x, baseline, size, bold, color):
        if token.isspace():
            return
        mask, dx, dy, w, h = self.stamp(token, bold)
        if w and h:
            dims = (max(1, round(w * size * scale)), max(1, round(h * size * scale)))
            offset = (round((x + dx * size) * scale), round((baseline + dy * size) * scale))
            panel.paste(color, offset, mask.resize(dims, Image.Resampling.LANCZOS))


def chunks(text, japanese):
    """Break at word spaces or Japanese character boundaries. Keep amounts with icons."""
    pieces = re.findall(r'\[[\w-]+\]|\s+|[♦−→]|[0-9]+|.' if japanese else
                        r'\[[\w-]+\]|\s+|[♦−→↑★☆₰():：]|[^\s\[♦−→↑★☆₰():：]+|\[', text)
    if ''.join(pieces) != text:
        raise ValueError(f'Unsupported text: {text}')
    groups = []
    for token in pieces:
        prior = groups[-1][-1] if groups else ''
        if (not groups or token.isspace() or prior.isspace() or
            (japanese and prior not in opening + '+−-•' and token[0] not in closing and
             not token.startswith('[') and prior not in ('[subroutine]', '[interrupt]'))):
            groups.append([])
        groups[-1].append(token)
    # Bind punctuation after French spaces and introductory icons to the following word.
    for i in range(len(groups)-2, 0, -1):
        if (i < len(groups)-1 and groups[i][0].isspace() and
            (groups[i+1][0][0] in closing or groups[i-1][-1] in ('•', '[subroutine]', '[interrupt]', '→'))):
            groups[i-1:i+2] = [groups[i-1] + groups[i] + groups[i+1]]
    return groups


def line_area(box, exclusions, y, size):
    l, top, r, _ = box
    for x1, y1, x2, y2 in exclusions:
        if y2 > top + y and y1 < top + y + size * 1.24:
            if x1 <= l:
                l = max(l, x2)
            else:
                r = min(r, x1)
    return l - box[0] + 4, r - l - 8


def layout(font, paragraphs, box, exclusions, size, y=2):
    lines = []
    for groups in paragraphs:
        i = 0
        while i < len(groups):
            if y + size * 1.24 > box[3] - box[1] - 2:
                return None
            x, space = line_area(box, exclusions, y, size)
            start = i
            while i < len(groups):
                group = groups[i]
                space -= size * sum(font.width(token) for token in group)
                if space < 0 and not group[0].isspace():
                    break
                i += 1
            if i == start:
                return None
            lines.append((x, y, [t for g in groups[start:i] for t in g], i == len(groups)))
            y += size * 1.18
        y += size * 0.25
    return lines


def rules(field, font, text, box, exclusions, japanese, flavor, italic, buzz=False):
    width, height = box[2] - box[0], box[3] - box[1]
    paragraphs = [chunks(p, japanese) for p in text.splitlines() if p]
    quote = [chunks(p, japanese) for p in flavor.splitlines() if p]
    if buzz:
        # Vicsek's sound effect winds across the lower third of the ice.
        box = (*box[:3], box[3] - 88)
        quote = []
    for quarter in range(78, 39, -1):
        size = quarter / 4
        lines = layout(font, paragraphs, box, exclusions, size)
        if not lines:
            continue
        small = min(size, max(11.5, size * 0.84))
        notes = layout(italic, quote, box, exclusions, small, lines[-1][1] + size * 1.65)
        if notes is not None:
            break
    else:
        raise ValueError(f'Rules and flavor do not fit: {text}, {flavor}')
    # Both output sizes draw the same layout at 1350px before downsampling.
    panel = field.resize((width * scale, height * scale))
    reminder = False
    costs = iter(re.search(r'[:：]', p) for p in text.splitlines() if p)
    first = True
    for x, y, tokens, last in lines:
        if first:
            match = next(costs)
            cost = match.start() if match and match.start() < 45 else -1
        for t in tokens:
            if t in ('(', '（'):
                reminder = True
            font.draw(panel, t, x, y + size * 0.94, size, cost > 0 and not reminder,
                      (67, 63, 64) if reminder else ink)
            x += font.width(t) * size
            cost -= len(t)
            if t in (')', '）'):
                reminder = False
        first = last
    first = True
    for x, y, tokens, last in notes:
        if first:
            attribution = tokens[0].startswith('—')
        if attribution:
            _, space = line_area(box, exclusions, y, small)
            x += max(0, space - sum(italic.width(t) for t in tokens) * small)
        for t in tokens:
            italic.draw(panel, t, x, y + small * 0.94, small, False, (65, 55, 53))
            x += italic.width(t) * small
        first = last
    if buzz:
        advance = (width - 44) / len(flavor)
        size = min(21, advance / max(italic.width(c) for c in flavor))
        for i, c in enumerate(flavor):
            y = height - 51 - 23 * math.sin(2.2 * math.pi * i / len(flavor))
            italic.draw(panel, c, 22 + i * advance, y, size, False, ink)
    return panel.resize(field.size, Image.Resampling.LANCZOS)


def label(field, font, text, kind, vertical, east_asian, box):
    w, h = box[2] - box[0], box[3] - box[1]
    if vertical:
        field = field.transpose(Image.Transpose.ROTATE_270)
        w, h = h, w
    tokens = re.findall(r'[♦−→]|[^♦−→]+', text)
    bold = kind == 'type' or east_asian
    width = sum(font.width(t) for t in tokens)
    extents = [font.stamp(t, bold)[2:] for t in tokens]
    top = min(y for y, w, h in extents)
    bottom = max(y + h for y, w, h in extents)
    target = {'type': 17.5, 'title': 22, 'subtitle': 17}[kind]
    size = min(target, (h-2) / (bottom-top), (w-6) / width)
    panel = field.resize((w * scale, h * scale))
    x = 3
    for t in tokens:
        font.draw(panel, t, x, (h - (bottom+top)*size)/2, size, bold, ink)
        x += size * font.width(t)
    out = panel.resize(field.size, Image.Resampling.LANCZOS)
    return out.transpose(Image.Transpose.ROTATE_90) if vertical else out


def prepare(paths, symbols):
    global faces
    masks = {k: glyph(svg) for k, svg in symbols.items()}
    for key, path in icons.items():
        attr = 'fill="none" stroke="black" stroke-width="1.5"' if key == '☆' else ''
        masks[key] = glyph(f'<svg width="96" height="96" viewBox="0 0 24 24"><path {attr} d="{path}"/></svg>')
    # The glitched flavor on 36049 includes a symbol absent from the CJK fonts.
    masks['₰'] = Image.new('L', (em, em))
    ImageDraw.Draw(masks['₰']).text((em/2, em/2), '₰', fill=255, anchor='mm',
                                  font=ImageFont.truetype(str(paths['body']), em))
    faces = {k: Typeface(path, masks) for k, path in paths.items()}


def build_face(job):
    key, card, digest, prints, folder, native = job
    source = here.parents[1] / 'library/art/objects' / digest[:2] / (digest + '.webp')
    if hashlib.sha256(source.read_bytes()).hexdigest() != digest:
        raise ValueError('Changed English source for ' + key)
    with Image.open(source) as source_image:
        image = source_image.convert('RGB')
        if native:
            if image.size != (750, 1050):
                raise ValueError('Unexpected native dimensions for ' + key)
        else:
            image = image.resize((450, 630), Image.Resampling.LANCZOS)
    boxes = dict(headers(card, key), rules=rules_area(card, key))
    excluded = corners(card, key)
    regions = {k: at_resolution(rect, image.width) for k, rect in boxes.items()}
    badges = [at_resolution(rect, image.width) for rect in excluded]
    saved = [(rect, image.crop(rect)) for rect in badges] if native else []
    fields = {k: blank(image, rect, badges if k == 'rules' else []) for k, rect in regions.items()}
    for locale, (title, types, text, flavor) in prints.items():
        body = faces.get(locale, faces['body'])
        head = faces.get(locale, faces['title'])
        labels = {'title': ('♦ ' if card['unique'] else '') + title, 'type': types}
        if 'subtitle' in boxes:
            labels['title'], labels['subtitle'] = re.split(r'\s*[:：]\s*', title, maxsplit=1)
        for k, rect in boxes.items():
            if k == 'rules':
                panel = rules(fields[k], body, text, rect, excluded, locale == 'ja',
                              flavor, faces.get(locale, faces['flavor']), key == '36042')
            else:
                panel = label(fields[k], body if k == 'type' else head, labels[k], k,
                              k == 'type' and card['type'] == 'ice', locale in ('ja', 'ko'), rect)
            image.paste(panel, regions[k])
        for rect, badge in saved:
            image.paste(badge, rect)
        output = folder / locale / (key.replace('/', '-') + '.webp')
        image.save(output, quality=94 if native else 82)
    return key


def flavor_keys():
    # NRDB combines both sides in one field. Méliès U has flavor only on its three backs.
    database = here.parents[1] / 'library/raw/netrunnerdb-cards.json'
    keys = set()
    for row in json.loads(database.read_text())['data']:
        code = row['code']
        text = (row.get('flavor') or '').partition('<strong>Designed by')[0].strip()
        if not text:
            continue
        if code == '36036':
            keys.update(f'{code}/{i}' for i in (1, 2, 3))
        else:
            keys.add(code)
            if code in ('26066', '26120', '35023', '35057'):
                keys.add(code + '/1')
    return keys


def complete(cache, download, manifest, public, locales, native=False):
    """Group by English face so all translations share one prepared frame."""
    published = json.loads((here / 'printedTitles.json').read_text())
    cards = {c['code']: c for c in json.loads((here / 'cards.json').read_text())}
    hashes = json.loads((here / 'cardArt.json').read_text())
    keys = {k + ('/' + str(i) if i else '') for k, hs in hashes.items() for i in range(len(hs))}
    needed = {lang: keys - published[lang].keys() for lang in locales}
    if not any(needed.values()):
        return
    folder = public if native else public / 'translations'
    earlier = set(json.loads((here / 'earlierRules.json').read_text())) if native else set()
    with_flavor = flavor_keys()
    paths = {}
    for family, (url, digest) in fonts.items():
        if family in ('ja', 'ko') and not needed.get(family):
            continue
        paths[family] = cache / url.split('/')[-1]
        download({'sha256': digest, 'url': url}, paths[family])

    prints, symbols = {}, {}
    for locale, missing in needed.items():
        if not missing:
            continue
        data = inspector(locale)
        flavor = json.loads((here / 'printFlavor' / f'{locale}.json').read_text())
        expected = with_flavor & missing
        if flavor.keys() != expected or not all(v.strip() for v in flavor.values()):
            raise ValueError(f'Check {locale} flavor entries: {expected ^ flavor.keys()}')
        missing = {key for key in missing if cards[key[:5]]['id'] not in earlier}
        symbols.update(data['symbols'])
        chars = set()
        for key in sorted(missing):
            row = tuple(data[k][key] for k in ('titles', 'types', 'rules'))
            if not all(row):
                raise ValueError(f'Missing text for {locale} {key}')
            row += (flavor.get(key, ''),)
            chars.update(''.join(row))
            prints.setdefault(key, {})[locale] = row
            manifest[locale][key] = '/translations/' + locale + '/' + key.replace('/', '-') + '.webp'
        for family in ([locale] if locale in ('ja', 'ko') else ['body', 'title', 'flavor']):
            font = pymupdf.Font(fontfile=str(paths[family]))
            unsupported = [c for c in chars if not c.isspace() and c != '₰' and c not in icons
                           and not font.has_glyph(ord(c))]
            if unsupported:
                raise ValueError(f'Missing {locale} glyphs: {unsupported}')
        (folder / locale).mkdir(parents=True, exist_ok=True)
        print(f'{locale}: typesetting {len(missing)} localized faces', flush=True)

    jobs = []
    for key, translations in sorted(prints.items()):
        code, _, index = key.partition('/')
        jobs.append((key, cards[code], hashes[code][int(index or 0)], translations, folder, native))
    with ProcessPoolExecutor(max_workers=4, initializer=prepare, initargs=(paths, symbols)) as pool:
        for _ in pool.map(build_face, jobs):
            pass


if __name__ == '__main__':
    import argparse
    from pathlib import Path

    parser = argparse.ArgumentParser(description='Typeset native 750 × 1050 faces offline')
    parser.add_argument('--native', type=Path, required=True, help='Empty staging folder for localized HD faces')
    parser.add_argument('--cache', type=Path, required=True, help='Folder with the pinned print fonts')
    args = parser.parse_args()
    if args.native.exists() and any(args.native.iterdir()):
        parser.error('Use an empty --native folder to preserve existing printings')

    def verify_font(source, path):
        if hashlib.sha256(path.read_bytes()).hexdigest() != source['sha256']:
            raise ValueError(f'Changed print font {path}')

    languages = json.loads((here / 'printedTitles.json').read_text())
    complete(args.cache, verify_font, {lang: {} for lang in languages}, args.native, languages, native=True)
