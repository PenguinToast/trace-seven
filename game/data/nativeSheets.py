"""Render HD faces from an offline copy of the indexed print-and-play sheets.

Only slots already registered to the same localized printing are eligible.
Coordinates are PDF points. Rasterize the print page (including its color
profiles, masks and clipping paths), not a detached PDF image object.
"""
import argparse
import hashlib
import json
import statistics
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path

import pymupdf
from PIL import Image

from translatedArt import art_sample, grid, here, pdf_file, public


size = (750, 1050)


@lru_cache(None)
def read(name):
    return json.loads((here / name).read_text())


@lru_cache(None)
def ice_codes():
    return {c['code'] for c in read('cards.json') if c['type'] == 'ice'}


@lru_cache(None)
def existing_templates():
    corrected = set(read('earlierRules.json'))
    return {c['code'] for c in read('cards.json') if c['id'] in corrected}


def verify(path, sha256):
    with path.open('rb') as f:
        if hashlib.file_digest(f, 'sha256').hexdigest() != sha256:
            raise ValueError(f'Review changed print source {path}')


def check_art(image, locale, key):
    # Use the same translated edition, including its registered compact
    # crop. Original and remastered English crops can differ considerably.
    if key not in read('printedTitles.json')[locale]:
        raise ValueError(f'Unregistered printing {locale}/{key}')
    path = read('translatedArt.json')[locale][key]
    ice = key.partition('/')[0] in ice_codes()
    with Image.open(public / path.lstrip('/')) as compact:
        old = art_sample(compact, ice)
    new = art_sample(image, ice)
    similarity = statistics.correlation(old, new)
    error = sum(abs(a - b) for a, b in zip(old, new)) / len(new)
    if similarity < .97 or error > 9:
        raise ValueError(f'Review {locale}/{key} (similarity {similarity:.4f}, color error {error:.2f})')


def _native_size(images, box):
    # A sheet may contain nine images, or a single full-page raster.
    for info in images:
        region = pymupdf.Rect(info['bbox'])
        if (region & box).get_area() >= .97 * box.get_area():
            return (round(info['width'] * box.width / region.width),
                    round(info['height'] * box.height / region.height))
    return None


def _devil_charm(cache, layout, doc, number, slot, step):
    from devilCharm import typeset

    # Only the Catalan card has bleed within the trim marks. Its German
    # peer provides the full-resolution stock. Recover typefaces from
    # pinned sheets, including the Catalan Minion Pro accent glyphs.
    peer = pdf_file(cache, layout, 'de')
    verify(peer, layout['sources']['de']['sha256'])
    fonts = next(row for row in read('translatedArtSources.json')
                 if row['set'] == 'rebellion_without_rehearsal' and 'ca' in row['sources'])
    source = pdf_file(cache, fonts, 'ca')
    verify(source, fonts['sources']['ca']['sha256'])
    with pymupdf.open(peer) as german, pymupdf.open(source) as rebellion:
        page = german[number]

        def stock(offset):
            rect = slot + (offset, 0, offset, 0)
            matrix = rect.torect(pymupdf.Rect(0, 0, *size))
            pix = page.get_pixmap(matrix=matrix, clip=rect, colorspace=pymupdf.csRGB)
            if (pix.width, pix.height) != size:
                raise ValueError('Check German Devil Charm trim')
            return Image.frombytes('RGB', size, pix.samples)

        image = typeset(stock(0), [stock(step), stock(2 * step)], doc, german, rebellion)
        return image, _native_size(page.get_image_info(), slot)


def sheet_faces(cache, layout, locale, source):
    """Yield the printing key, HD face, and effective source resolution."""
    original = layout.get('original', False)
    native = source.get('native')
    pdf = pdf_file(cache, layout, locale, bool(native))
    verify(pdf, (native or source)['sha256'])
    x, y, w, h, step_x, step_y = grid(layout['set'], original)
    if native:
        # Catalan Midnight Sun uses the same slots on Letter and A4. The
        # Letter sheet retains 751 pixels per card where A4 has only 481.
        x, y = native['origin']
    with pymupdf.open(pdf) as doc:
        for number, row in layout['pages'].items():
            page = doc[int(number) - 1]
            images = page.get_image_info()
            display = page.get_displaylist()
            for slot, key in zip(range(9), row.split(), strict=True):
                if key == '-' or key in source.get('omit', ()):
                    continue
                left = x + (slot % 3) * step_x
                top = y + (slot // 3) * step_y
                box = pymupdf.Rect(left, top, left + w, top + h)
                if (locale, key) == ('ca', '26068'):
                    image, native_size = _devil_charm(cache, layout, doc, page.number, box, step_x)
                    check_art(image, locale, key)
                    yield key, image, native_size
                    continue
                sx, sy = size[0] / box.width, size[1] / box.height
                matrix = pymupdf.Matrix(sx, 0, 0, sy, -box.x0 * sx, -box.y0 * sy)
                pix = display.get_pixmap(matrix=matrix, clip=box, colorspace=pymupdf.csRGB)
                if (pix.width, pix.height) != size:
                    raise ValueError(f'Unexpected trim on {locale}/{key}')
                image = Image.frombytes('RGB', size, pix.samples)
                check_art(image, locale, key)
                yield key, image, _native_size(images, box)


def correct(image, cache, locale, key):
    """Typeset only the audited correction panel, using the stock game template."""
    import localPrint

    data = localPrint.inspector(locale)
    text = data['rules'][key]
    patch = here / 'printCorrections' / locale / (key.replace('/', '-') + '.png')
    with Image.open(patch) as panel:
        if panel.text.get('Rules') != text or panel.size != (450, 630):
            raise ValueError(f'Review the corrected rules for {locale}/{key}')
        box = panel.getbbox()
    url, digest = localPrint.fonts['body']
    font = cache / url.rsplit('/', 1)[1]
    verify(font, digest)
    localPrint.prepare({'body': font}, data['symbols'])
    # The lower right corner of Letheia Nisei is reserved for the trash badge.
    exclusions = [(385, 542, 407, 579)] if key == '26046' else []
    rect = localPrint.at_resolution(box, image.width)
    paper = localPrint.blank(image, rect, [localPrint.at_resolution(v, image.width) for v in exclusions])
    corrected = localPrint.rules(paper, localPrint.faces['body'], text, box, exclusions, False, '', None)
    image.paste(corrected, rect)


def extract(task):
    cache, out, layout, locale, source = task
    folder = out / locale
    folder.mkdir(exist_ok=True, parents=True)
    resolutions = {}
    corrections = set(source.get('corrections', ()))
    for key, image, native in sheet_faces(cache, layout, locale, source):
        if key in existing_templates():
            continue  # The historical renderer supplies current text at both sizes.
        if key in corrections:
            correct(image, cache, locale, key)
        image.save(folder / (key.replace('/', '-') + '.webp'), quality=94)
        resolutions[key] = native
    if corrections - resolutions.keys():
        raise ValueError(f'Unused corrections in {layout["set"]} {locale}')
    print(f'{layout["set"]} {locale}: {len(resolutions)}', flush=True)
    return locale, resolutions


def tasks(cache, out, locale=None, set_id=None):
    for row in read('translatedArtSources.json'):
        for lang, source in row['sources'].items():
            if 'faces' in source or lang.startswith('zh-'):
                continue
            if (not locale or locale == lang) and (not set_id or set_id == row['set']):
                yield cache, out, row, lang, source


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cache', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--locale')
    parser.add_argument('--set')
    parser.add_argument('--report', type=Path, help='Optional native resolution index')
    args = parser.parse_args()
    export = list(tasks(args.cache, args.out, args.locale, args.set))
    if not export:
        raise SystemExit('No matching printings')
    report = {}
    with ProcessPoolExecutor(max_workers=3) as pool:
        for lang, resolutions in pool.map(extract, export):
            prior = report.setdefault(lang, {})
            if resolutions.keys() & prior.keys():
                raise ValueError(f'Duplicate sheet printing in {lang}')
            prior.update(resolutions)
    if args.report:
        args.report.write_text(json.dumps(report, sort_keys=True) + '\n')
