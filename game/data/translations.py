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


# A printed name takes precedence even if it is unchanged from English.
# Keep different archive spellings for deck search and import.
printed_names = json.loads((here / 'printedTitles.json').read_text())
# Decklists can still use names from before the Simplified Chinese reprints.
chinese_aliases = json.loads((here / 'zhHansAliases.json').read_text())

# These archived rules use an older title in the body. Transcribe the
# corresponding print wording so it agrees with the title on the image.
printed_text = {
    ('it', '26094'): 'Quando installi questa risorsa, carica 8[credit] su di essa. Quando è scarica, eliminala.\nQuando il tuo turno inizia, prendi 2[credit] da questa risorsa.',
    ('ko', '26094'): '이 리소스가 설치될 때 8[credit]을 이 위에 놓는다. 남은 크레딧이 없을 경우 폐기한다.\n당신의 차례가 시작될 때, 이 리소스로부터 2[credit]을 가져간다.',
    ('pl', '26094'): 'Po zainstalowaniu tego zasobu załaduj go 8[credit]. Kiedy będzie pusty, skasuj go.\nNa początku twojej tury zabierz 2[credit] z tej karty.',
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
        # The archived Japanese Self-modifying Code says deck where the
        # current rules specify the stack. Use the reviewed language pack.
        if locale == 'ja' and card['code'] == '26090':
            text = ''
        # Some translated v2 records for Colossus contain the old English rules.
        if key == 'colossus' and text.startswith('Colossus can be advanced'):
            text = ''
        fields = {}
        printed = printed_names.get(locale, {}).get(card['code'])
        if name and not printed:
            fields['title'] = name
        elif name and name != printed and name != card['title']:
            fields['alias'] = name
        if locale == 'zh-Hans':
            alias = chinese_aliases.get(card['code'])
            if alias:
                assert printed and printed != alias and fields.get('alias', alias) == alias
                fields['alias'] = alias
            # The Ashes archive predates the remaster. Use the reviewed
            # current rules in the language pack for these printings.
            if card['code'].startswith('26'):
                text = ''
        text = printed_text.get((locale, card['code']), text)
        if locale == 'ja' and card['code'] == '26099' and printed:
            text = text.replace('大脳の上書き', printed)
        if printed and name and name != printed:
            text = text.replace(name, printed)
        if text and text != card['text']:
            fields['text'] = text
        if fields:
            translations[card['code']] = fields
    result[locale] = dict(sorted(translations.items()))

(here / 'translations.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
