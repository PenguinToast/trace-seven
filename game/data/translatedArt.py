"""Rebuild localized faces from print-and-play sheets and individual WebPs.

Run with --cache /path/outside/the/repo to keep downloaded sources for later runs.
The source index records 1-based PDF pages, in reading order across each 3x3 grid.
A dash skips an insert, duplicate, or blank. /1, /2, etc. select alternate faces.
Individual WebPs are keyed by the same printing and face, with one digest per file.
Sheets can omit superseded faces for a particular language.
Local rules panels cover outdated text without replacing the illustration.
"""
import argparse
import hashlib
import json
import shutil
import statistics
import tempfile
import urllib.request
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import pymupdf
from PIL import Image

import traditionalPrint

here = Path(__file__).resolve().parent
library = here.parents[1] / 'library'
public = here.parent / 'public'


def download(source, path):
    if not path.is_file():
        with urllib.request.urlopen(source['url'], timeout=180) as response, \
                path.with_suffix('.part').open('wb') as output:
            shutil.copyfileobj(response, output)
        path.with_suffix('.part').replace(path)
    with path.open('rb') as file:
        if hashlib.file_digest(file, 'sha256').hexdigest() != source['sha256']:
            raise ValueError(f'Changed source, review the printing before updating {path}')


def grid(set_id, original):
    # Print dimensions in PDF points. Midnight Sun leaves gutters between cards.
    x, y, width, height, step_x, step_y = 29.78, 49.90, 178.56, 247.37, 178.56, 247.37
    if set_id == 'midnight_sun':
        x, y, width, height, step_x, step_y = 24.17, 42.16, 180.24, 251.04, 182.22, 252.42
    elif original and set_id == 'system_gateway':
        y, height, step_y = 46.91, 249.36, 249.36
    elif original:
        y, height, step_y = 47.26, 249.12, 249.12
    return x, y, width, height, step_x, step_y


def crops(page, set_id, original, origin=None):
    x, y, width, height, step_x, step_y = grid(set_id, original)
    if origin:
        x, y = origin
    scale = 460 / width
    raster = page.get_pixmap(matrix=pymupdf.Matrix(scale, scale))
    sheet = Image.frombytes('RGB', (raster.width, raster.height), raster.samples)
    for slot in range(9):
        left = x + (slot % 3) * step_x
        top = y + (slot // 3) * step_y
        box = (left, top, left + width, top + height)
        yield sheet.crop(tuple(round(v * scale) for v in box)).resize((450, 630), Image.Resampling.LANCZOS)


def art_sample(image, ice):
    # Compare the shared illustration, excluding translated text and frames.
    small = image.convert('RGB').resize((36, 50), Image.Resampling.BILINEAR)
    return small.crop((6, 28, 31, 46) if ice else (5, 8, 31, 23)).tobytes()


def pdf_file(cache, layout, locale, native=False):
    edition = '-original' if layout.get('original') else ''
    suffix = '-hd' if native else ''
    return cache / f'{layout["set"]}{edition}-{locale}{suffix}.pdf'


def standalone(cache, locale, key):
    # Sneakdoor Beta numbers the first alternate face -0.
    code, _, face = key.partition('/')
    suffix = f'-{int(face) - 1}' if face else ''
    return cache / locale / f'{code}{suffix}.webp'


def source_faces(cache, layout, locale, source):
    if 'faces' in source:
        folder = cache / locale
        folder.mkdir(exist_ok=True)
        for key, digest in source['faces'].items():
            path = standalone(cache, locale, key)
            download({'url': source['url'] + path.name, 'sha256': digest}, path)
            with Image.open(path) as image:
                yield key, image.resize((450, 630), Image.Resampling.LANCZOS)
        return
    set_id = layout['set']
    original = layout.get('original', False)
    # Keep the A4 stock except for updated slots on the Catalan Letter
    # sheet, including the revised illustration and flavor on Mestnichestvo.
    native = source.get('native', {})
    replaced = set(native.get('replaces', ()))
    slots = set(' '.join(layout['pages'].values()).split()) - {'-'} - set(source.get('omit', ()))
    if not replaced <= slots:
        raise ValueError(f'Unknown replacement for {locale}: {replaced - slots}')
    for sheet, keys, hd in [(source, slots - replaced, False), (native, replaced, True)]:
        if not keys:
            continue
        pdf = pdf_file(cache, layout, locale, hd)
        download(sheet, pdf)
        with pymupdf.open(pdf) as doc:
            for page, row in layout['pages'].items():
                if not keys.intersection(row.split()):
                    continue
                images = crops(doc[int(page) - 1], set_id, original, sheet.get('origin'))
                for key, image in zip(row.split(), images, strict=True):
                    if key in keys:
                        yield key, image


def extract(task):
    cache, layout, locale, source = task
    cards = {c['code']: c for c in json.loads((here / 'cards.json').read_text())}
    folder = public / 'translations' / locale
    folder.mkdir(parents=True, exist_ok=True)
    corrections = set(source.get('corrections', ()))
    printer = traditionalPrint.printer(cache) if locale == 'zh-Hant' else None
    if corrections:
        pack = json.loads((here / 'languages' / f'{locale}.json').read_text())
    paths = {}
    for key, image in source_faces(cache, layout, locale, source):
        code, _, face = key.partition('/')
        card = cards[code]
        printed = card['faces'][int(face) - 1] if face else card
        ice = card['type'] == 'ice'
        with Image.open(library / printed['art'].lstrip('/')) as english:
            similarity = statistics.correlation(art_sample(english, ice), art_sample(image, ice))
        # These reviewed slots use a different art crop or illustration.
        reviewed = layout.get('original') and key in ('26008', '26010', '26019', '30025', '30053')
        if key in paths or (similarity < 0.63 and not reviewed):
            raise ValueError(f'Check {key} in {source["url"]}: {similarity:.3f}')
        if printer and key in printer.boxes:
            if key in corrections:
                raise ValueError(f'Two rules panels for {locale} {key}')
            printer.render(key, image, card['type'] == 'program')
        elif key in corrections:
            rules = '\n'.join(pack[line] for line in printed['text'].splitlines())
            patch = here / 'printCorrections' / locale / (key.replace('/', '-') + '.png')
            with Image.open(patch) as panel:
                if panel.size != image.size or panel.text.get('Rules') != rules:
                    raise ValueError(f'Review the rules panel for {locale} {key}')
                overlay = panel.convert('RGBA')
                image.paste(overlay, mask=overlay.getchannel('A'))
        output = folder / (key.replace('/', '-') + '.webp')
        image.save(output, quality=80)
        paths[key] = '/' + output.relative_to(public).as_posix()
    if corrections - paths.keys():
        raise ValueError(f'Unused corrections for {locale}: {corrections - paths.keys()}')
    print(f'{source["url"]}: {len(paths)} faces', flush=True)
    return locale, paths


def rebuild(cache, locale=None, local_only=False):
    layouts = json.loads((here / 'translatedArtSources.json').read_text())
    tasks = [(cache, layout, lang, source) for layout in layouts for lang, source in layout['sources'].items()
             if locale is None or lang == locale]
    if not tasks:
        raise ValueError(f'No print sources for {locale}')
    locales = sorted({lang for _, _, lang, _ in tasks})
    if local_only:
        tasks = []
    elif 'zh-Hant' in locales:
        download(traditionalPrint.font_source, cache / traditionalPrint.font_file)
    index = here / 'translatedArt.json'
    manifest = json.loads(index.read_text()) if locale or local_only else {}
    if not local_only:
        manifest.pop(locale, None)
    with ProcessPoolExecutor(max_workers=3) as pool:
        for lang, paths in pool.map(extract, tasks):
            localized = manifest.setdefault(lang, {})
            if localized.keys() & paths.keys():
                raise ValueError(f'Duplicate printing for {lang}')
            localized.update(paths)
    if 'zh-Hant' in locales and not local_only:
        missing = traditionalPrint.printer(cache).boxes.keys() - manifest['zh-Hant'].keys()
        if missing:
            raise ValueError(f'Missing Traditional printings: {missing}')
    published = json.loads((here / 'printedTitles.json').read_text())
    for lang in locales:
        if not local_only and published[lang].keys() != manifest[lang].keys():
            raise ValueError('Review the printed title index for ' + lang)
        manifest[lang] = {key: manifest[lang][key] for key in published[lang]}
    import localPrint
    localPrint.complete(cache, download, manifest, public, locales)
    index.write_text(json.dumps(manifest, sort_keys=True, indent=2) + '\n')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cache', type=Path)
    parser.add_argument('--locale', help='Rebuild a single language, e.g. zh-Hant')
    parser.add_argument('--local-only', action='store_true', help='Only typeset faces without a translated printing')
    args = parser.parse_args()
    if args.cache:
        args.cache.mkdir(parents=True, exist_ok=True)
        rebuild(args.cache, args.locale, args.local_only)
    else:
        with tempfile.TemporaryDirectory() as temp:
            rebuild(Path(temp), args.locale, args.local_only)
