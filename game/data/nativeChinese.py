"""Make Chinese HD prints offline. Use the pinned PDFs, WebPs and Noto fonts.

The two packs use different editions. Keep each edition's own illustration,
heading, credits and flavor. Traditional panels and the small number of
hand-corrected panels in both packs use the same text as the inspector.
"""
import argparse
import shutil
from collections import Counter
from pathlib import Path

from PIL import Image

from nativeSheets import check_art, existing_templates, read, sheet_faces, size, verify
from traditionalPrint import Printer, font_source, here
from translatedArt import standalone

fonts = {
    'zh-Hant': font_source,
    'zh-Hans': {
        'url': 'https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Medium.otf',
        'sha256': 'ca094f6b0001fb048ca39ddd797a0cdb0179e1e55c6561e111c49c3e6a61d7b7',
    },
}


def printer(cache, locale, sources):
    font = fonts[locale]
    path = cache / font['url'].rsplit('/', 1)[-1]
    verify(path, font['sha256'])
    panels = read('traditionalPanels.json').copy() if locale == 'zh-Hant' else {}
    corrected = {}
    for _, source in sources:
        for key in source.get('corrections', ()):
            if key in panels:
                raise ValueError('Duplicate correction: ' + key)
            # Reuse the *bounds* of these approved panels, never the 450px ink.
            with Image.open(here / 'printCorrections' / locale / (key.replace('/', '-') + '.png')) as panel:
                panels[key] = panel.getbbox()
                corrected[key] = panel.text['Rules']
    press = Printer(path, locale, panels)
    for key, text in corrected.items():
        if press.rules[key] != text:
            raise ValueError(f'Review panel for {locale}/{key}')
    # Keep the panel's line breaks around the counters and the granted
    # subroutine. U+2028 begins a line without an extra paragraph gap.
    if '33060' in corrected:
        # Leave the rez badge's translucent star points untouched.
        press.boxes['33060'] = (79, 71, *panels['33060'][2:])
        quote = '「' if locale == 'zh-Hant' else '“'
        text = corrected['33060']
        for phrase in ('4枚', '1枚', '指示物，'):
            text = text.replace(phrase, phrase + '\u2028')
        press.rules['33060'] = text.replace(quote, '\u2028' + quote)
    return press


def faces(cache, layout, locale, source):
    if 'faces' not in source:
        for key, image, native in sheet_faces(cache, layout, locale, source):
            yield key, image, native, None
        return
    for key, digest in source['faces'].items():
        path = standalone(cache, locale, key)
        verify(path, digest)
        with Image.open(path) as image:
            check_art(image, locale, key)
            yield key, image, image.size, path


def rebuild(cache, output, locale, set_id=None):
    folder = output / locale
    folder.mkdir(parents=True, exist_ok=True)
    sources = [(layout, layout['sources'][locale]) for layout in read('translatedArtSources.json')
               if locale in layout['sources'] and (not set_id or set_id == layout.get('set', 'individual'))]
    if not sources:
        raise ValueError(f'No source for {locale} {set_id}')
    press = printer(cache, locale, sources)
    programs = {c['code'] for c in read('cards.json') if c['type'] == 'program'}
    done = set()
    for layout, source in sources:
        resolutions = Counter()
        for key, image, native, path in faces(cache, layout, locale, source):
            if key in done:
                raise ValueError(f'Duplicate printing {locale}/{key}')
            if native and (native[0] < 690 or native[1] < 960):
                raise ValueError(f'Low-resolution source for {locale}/{key}: {native}')
            done.add(key)
            resolutions[native] += 1
            if key in existing_templates():
                continue
            dest = folder / (key.replace('/', '-') + '.webp')
            if path and image.size == size and key not in press.boxes:
                # Recompressing native WebP would degrade type and fine lines.
                shutil.copyfile(path, dest)
            else:
                if image.size != size:
                    image = image.resize(size, Image.Resampling.LANCZOS)
                if key in press.boxes:
                    press.render(key, image, key.partition('/')[0] in programs)
                image.save(dest, quality=94)
        print(locale, layout.get('set', 'individual'), dict(resolutions), flush=True)
    if not set_id and (done != read('printedTitles.json')[locale].keys() or press.boxes.keys() - done):
        raise ValueError('Incomplete Chinese pack: ' + locale)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cache', type=Path, required=True)
    parser.add_argument('--out', '--output', dest='output', type=Path, required=True)
    parser.add_argument('--locale', choices=fonts)
    parser.add_argument('--set', help='Limit to one sheet set or "individual" WebPs')
    args = parser.parse_args()
    for locale in [args.locale] if args.locale else fonts:
        rebuild(args.cache, args.output, locale, args.set)
