"""Extract the playable translations from NSG's pinned netrunner-cards-json archive."""
import json
import re
import tarfile
from pathlib import Path

here = Path(__file__).resolve().parent
source = here.parents[1] / 'library/raw/netrunner-cards-json-dd06164a.tar.gz'
cards = json.loads((here / 'cards.json').read_text())
codes = {c['code']: c['id'] for c in cards}
ids = set(codes.values())
packs = {}
designs = {}
with tarfile.open(source) as archive:
    for entry in archive:
        if not entry.isfile() or not entry.name.endswith('.json'):
            continue
        path = entry.name.split('/', 1)[1]
        if path.startswith('v2/printings/'):
            # A few designs use a different printing in play (e.g. Uprising Booster).
            for row in json.load(archive.extractfile(entry)):
                if row['card_id'] in ids:
                    codes[row['id']] = row['card_id']
        elif match := re.fullmatch(r'translations/([^/]+)/pack/.+', path):
            rows = packs.setdefault(match[1], {})
            for row in json.load(archive.extractfile(entry)):
                rows[row['code']] = row
        elif match := re.fullmatch(r'v2/translations/([^/]+)/cards/(.+)\.json', path):
            lang, key = match.groups()
            if key in ids:
                row = json.load(archive.extractfile(entry))
                assert key == row['id']
                designs.setdefault(lang, {})[key] = row


def clean(value):
    return re.sub(r'<[^>]*>|\{/?i\}', '', (value or '').replace('<li>', '\n• ')).strip()


# Match the actual print-and-play faces in translatedArtSources.json.
# NSG normalized these names in netrunner-cards-json commit c0460d70124f.
# Retain the newer title for search and import as well.
printed_names = {
    ('es', '30075'): 'Fondos de Riesgo',
    ('it', '30030'): 'Scommessa Sicura',
    ('fr', '26094'): 'Flux Quotidien',
}

result = {}
for lang, rows in sorted(packs.items()):
    locale = {'zh-hans': 'zh-Hans', 'zh-hant': 'zh-Hant'}.get(lang, lang)
    by_id = designs.get(lang, {})
    # The printing files include titles unchanged from English and designs
    # which have no v2 translation record. Prefer the exact printing.
    other = {codes[k]: r for k, r in sorted(rows.items()) if k in codes and r.get('title')}
    translations = {}
    for card in cards:
        key = card['id']
        direct = rows.get(card['code'], {})
        design = by_id.get(key, {})
        name = clean(direct.get('title') or design.get('title') or other.get(key, {}).get('title'))
        text = clean(direct.get('text') or design.get('text'))
        # Some translated v2 records for Colossus contain the old English rules.
        if key == 'colossus' and text.startswith('Colossus can be advanced'):
            text = ''
        fields = {}
        if name and name != card['title']:
            fields['title'] = name
        printed = printed_names.get((locale, card['code']))
        if printed and name != printed:
            fields.update(title=printed, alias=name)
        if text and text != card['text']:
            fields['text'] = text
        if fields:
            translations[card['code']] = fields
    result[locale] = dict(sorted(translations.items()))

(here / 'translations.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
