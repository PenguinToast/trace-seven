"""Index constructed reprints from the same pinned archive as formatHistory.py.

Only designs with multiple printings need entries. Codes are permanent, even
when NetrunnerDB publishes the very same scan for two different products.
"""
import hashlib
import html
import json
import re
import sys
import tarfile
from collections import defaultdict
from pathlib import Path

here = Path(__file__).resolve().parent
lib = here.parent.parent / 'library'


def read(path):
    return json.loads(path.read_text())


images = {}
for i in read(lib / 'art/manifest.json')['images']:
    suffix = '/' + str(i['face_index'] + 1) if i['face'] == 'extra' else ''
    if i['face'] in ('front', 'extra'):
        images[i['printing_id'] + suffix, i['size']] = i
corrections = set(read(here / 'earlierRules.json'))
cards = {c['id']: c for c in read(here / 'cards.json') + read(here / 'historicalCards.json')}
metadata = {p['code']: p for p in read(lib / 'raw/netrunnerdb-cards.json')['data']}
badges = dict(cost='cost', strength='strength', influence='faction_cost', points='agenda_points',
              advancement='advancement_cost', limit='influence_limit', minSize='minimum_deck_size',
              link='base_link', memory='memory_cost', trash='trash_cost')
designs = defaultdict(list)
with tarfile.open(lib / 'raw/netrunner-cards-json-dd06164a.tar.gz') as archive:
    root = archive.getnames()[0] + '/v2/'
    dates = {s['id']: s['date_release'] for s in json.load(archive.extractfile(root + 'card_sets.json'))}
    for product, members in read(here / 'formatHistory.json')['sets'].items():
        for p in json.load(archive.extractfile(root + 'printings/' + product + '.json')):
            if p['card_id'] in members:
                designs[p['card_id']].append(p)
                # A copy layout (e.g. Matryoshka) has alternate fronts.
                # All other extra scans are mechanical faces, never choices.
                if p.get('layout_id') == 'copy':
                    metadata[p['id']]['flavor'] = p.get('flavor')
                    for i, face in enumerate(p['faces'], start=1):
                        assert set(face) <= {'copy_quantity', 'flavor', 'illustrator'}
                        code = p['id'] + '/' + str(i)
                        metadata[code] = dict(metadata[p['id']], flavor=face.get('flavor'))
                        designs[p['card_id']].append({**p, **face, 'id': code, 'copy': i})


def scan(code, size):
    row = images[code, size]
    file = lib / 'art' / row['path']
    if hashlib.sha256(file.read_bytes()).hexdigest() != row['sha256']:
        raise ValueError('Unexpected image for ' + code)
    return '/art/' + row['path']


choices, sources = {}, {}
for design, printings in sorted(designs.items()):
    if len(printings) <= 1 and design not in corrections:
        continue
    c = cards[design]
    primary = c['code']
    assert primary in {p['id'] for p in printings}
    assert not c['faces'], 'Add reverse-face mappings before enabling ' + design
    assert scan(primary, 'large') == c['art']
    seen = {c['art']: primary}
    choices[design] = []
    for p in sorted(printings, key=lambda p: (dates[p['card_set_id']], p['id'][:5], -p.get('copy', 0))):
        code = p['id']
        assert images[code, 'large']['card_id'] == design
        for field, name in badges.items():
            before, after = metadata[code].get(name), c[field]
            if field in ('minSize', 'link', 'influence') and not before and not after:
                continue
            if before != after:
                raise ValueError(f'Review changed {name} badge for {code}')
        path = scan(code, 'large')
        if path not in seen or (code == primary and design in corrections):
            seen[path] = code
            source = sources[code] = dict(id=design, art=path)
            if (code, 'xlarge') in images:
                source['large'] = scan(code, 'xlarge')
        choices[design].insert(0, dict(code=code, imageCode=seen[path], set=p['card_set_id'],
                                       artist=p.get('illustrator', '')))


# Flavor belongs to the printing. Match stock captions only when the
# original lines agree, and ignore translations which just copy English.
def caption(value):
    return html.unescape(re.sub(r'<[^>]*>|\{/?i\}', '', value or '')).strip()


def letters(text):
    return re.sub(r'\W', '', text.casefold())


captions = read(here / 'historicalCaptions.json')
copies = read(here / 'copyCaptions.json')
locales = {'en'} | {p.stem for p in (here / 'languages').glob('*.json')}
for group in choices.values():
    for choice in group:
        code = choice['code']
        if '/' in code or code in copies:
            assert code.split('/')[0] in copies
            assert copies[code]['en'] == caption(metadata[code].get('flavor'))
            assert all(copies[code][locale].strip() for locale in locales)
stock_flavor = {p.stem: read(p) for p in (here / 'printFlavor').glob('*.json')}
extra = defaultdict(dict)
with tarfile.open(lib / 'raw/netrunner-cards-json-dd06164a.tar.gz', 'r|gz') as archive:
    for entry in archive:
        match = re.fullmatch(r'[^/]+/translations/([^/]+)/pack/[^/]+\.json', entry.name)
        if not match:
            continue
        locale = match[1].replace('zh-hans', 'zh-Hans')
        for row in json.load(archive.extractfile(entry)):
            code = row['code']
            if code not in sources:
                continue
            english, text = caption(metadata[code].get('flavor')), caption(row.get('flavor'))
            if english and text and letters(text) != letters(english):
                extra[(sources[code]['id'], english)][locale] = text

previous = read(here / 'reprintSources.json')
for code, source in sources.items():
    if code in copies:
        continue
    text = caption(metadata[code].get('flavor'))
    if not text or text.startswith('Designed by '):
        continue
    stock = captions.get(cards[source['id']]['code'], {})
    if stock.get('en') == text:
        source['stockCaption'] = True
    else:
        translated = dict(extra[(source['id'], text)])
        for locale, lines in sorted(stock_flavor.items()):
            if lines.get(code):
                translated[locale] = caption(lines[code])
        # Retain reviewed translations only for the same design and quote.
        old = previous.get(code, {})
        if old.get('id') == source['id'] and old.get('flavor', {}).get('en') == text:
            translated.update(old['flavor'])
        translated['en'] = text
        if any(not translated.get(locale, '').strip() for locale in locales):
            raise ValueError('Review flavor translations: ' + code)
        source['flavor'] = {locale: translated[locale] for locale in ['en', *sorted(locales - {'en'})]}


def write(name, rows):
    path = here / (name + '.json')
    def compact(value):
        return json.dumps(value, ensure_ascii=False, separators=(',', ':'))
    text = '{\n' + ',\n'.join('  ' + compact(k) + ': ' + compact(v) for k, v in sorted(rows.items())) + '\n}\n'
    if '--check' in sys.argv:
        if path.read_text() != text:
            raise ValueError('Regenerate ' + path.name)
    else:
        path.write_text(text)


write('poolPrintings', choices)
write('reprintSources', sources)
assert corrections <= choices.keys()
print(f'{len(choices)} designs with reprints and {len(sources)} distinct scans to typeset')
