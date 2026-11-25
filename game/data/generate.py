"""Rebuild the digital card catalog and house lists from the pinned local library."""
import json
import re
import tarfile
from pathlib import Path
from cardArt import index as index_art

here = Path(__file__).resolve().parent
lib = here.parent.parent / 'library'


def read(path):
    return json.loads((lib / path).read_text())


def write(name, data):
    (here / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n')


nsg = read('nsg/index.json')
pools = {k: set(nsg['formats'][k]['eligible_constructed_card_ids'])
         for k in ('system_gateway', 'core', 'startup', 'standard')}
standard = pools['standard'] | set(nsg['formats']['standard']['banned_card_ids'])
images = {(c['printing_id'], c.get('face_index')): c
          for c in read('art/manifest.json')['images'] if c.get('size') == 'large'}
raw = {c['code']: c for c in read('raw/netrunnerdb-cards.json')['data']}
with tarfile.open(lib / 'raw/netrunner-cards-json-dd06164a.tar.gz') as archive:
    defs = {Path(m.name).stem: json.load(archive.extractfile(m))
            for m in archive if '/v2/cards/' in m.name and m.name.endswith('.json')}


def face(code, data, index=None):
    art = images[code, index]['path']
    assert (lib / 'art' / art).is_file()
    return {
        'title': data['title'],
        'text': re.sub('<[^>]*>', '', (data.get('text') or '').replace('<li>', '\n• ')),
        'art': '/art/' + art,
    }


cards = []
for entry in nsg['cards']:
    key = entry['id']
    if entry['designed_by'] != 'null_signal_games' and key not in standard:
        continue
    data = defs[key]
    code = entry['nsg_printing_ids'][-1]
    formats = [fmt for fmt, pool in pools.items() if key in pool]
    if code not in ('30076', '30077'):
        formats.append('open')
    cards.append({
        'id': key, 'code': code, **face(code, data),
        'faces': [face(code, other, index) for index, other in enumerate(data.get('faces', []))],
        'designer': entry['designed_by'],
        'artist': raw[code].get('illustrator') or '',
        'type': raw[code]['type_code'],
        'side': data['side_id'],
        'subtypes': [s.replace('_', ' ') for s in data.get('subtypes', [])],
        'set': images[code, None]['set_id'],
        'faction': data['faction_id'],
        'formats': formats,
        'cost': data.get('cost'),
        'strength': data.get('strength'),
        'link': data.get('base_link', 0),
        'memory': data.get('memory_cost'),
        'trash': data.get('trash_cost'),
        'advancement': data.get('advancement_requirement'),
        'points': data.get('agenda_points'),
        'unique': data['is_unique'],
        'copies': data['deck_limit'],
        'minSize': data.get('minimum_deck_size', 0),
        'limit': data.get('influence_limit'),
        'influence': data.get('influence_cost'),
    })
assert len(cards) == len(set(c['id'] for c in cards)) == 613
write('cards.json', cards)
index_art(cards)

starters = read('learn-to-play/starter-decks.json')['seats']
decks = {}
for side, seat in starters.items():
    for fmt in ['starter', 'boosted']:
        rows = seat['starter'] + (seat['booster_additions'] if fmt == 'boosted' else [])
        decks[fmt + '-' + side] = {
            'name': 'First game' if fmt == 'starter' else 'Gateway with boosters',
            'plan': ('Protect R&D or HQ with cheap ice, then build a remote to score Offworld Office.'
                     if side == 'corp' else
                     'Run unprotected servers early. Save enough for a matching breaker when ice appears.'),
            'identity': seat['identity_card_id'],
            'side': side, 'format': fmt,
            'cards': {r['card_id']: r['copies'] for r in rows},
        }

by_code = {int(c['code']) - 30000: c for c in cards if c['set'] == 'system_gateway'}


def deck(slug, name, plan, identity, rows):
    decks[slug] = {
        'name': name, 'plan': plan, 'identity': by_code[identity]['id'],
        'side': by_code[identity]['side'], 'format': 'system_gateway',
        'cards': {by_code[code]['id']: qty for code, qty in rows.items()},
    }


runner = {16: 3, 26: 2, 15: 3, 11: 3, 32: 2, 12: 3, 28: 3, 30: 3,
          29: 3, 18: 2, 14: 2, 34: 2, 33: 2, 31: 2, 13: 2, 27: 3}
deck('docklands', 'On Foot',
     'Use Telework Contract to fund early HQ runs. Docklands Pass and Jailbreak can show you three cards together.',
     10, runner)
deck('conduit', 'Night Line',
     'Install Conduit early. Use its run ability to reach deeper into R&D on each return trip.',
     10, {**runner, 27: 1, 24: 2})
deck('built', 'Retaining Wall',
     'Build a remote. Weyland pays you back on the first basic advance. Save Seamless Launch for a later turn.',
     59, {67: 3, 69: 2, 70: 3, 68: 2, 71: 3, 64: 3, 75: 3, 40: 3, 56: 2,
          72: 3, 63: 2, 62: 3, 74: 3, 55: 3, 73: 2})
deck('mirror', 'Glass House',
     'Discard facedown with Hansei Review. Advance Urtica Cipher exactly as you would an agenda.',
     43, {67: 3, 69: 3, 70: 3, 45: 3, 71: 3, 75: 3, 48: 3, 40: 3, 49: 1,
          72: 3, 39: 3, 47: 3, 46: 3, 74: 3})
write('decks.json', decks)
