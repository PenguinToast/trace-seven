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
# Keep the constructed pools intact. catalog.ts applies the current list by
# card ID, so tournament bans never change Gateway, Core or Open eligibility.
pools = {k: set(nsg['formats'][k]['eligible_constructed_card_ids']) | set(nsg['formats'][k]['banned_card_ids'])
         for k in ('system_gateway', 'core', 'startup', 'standard')}
standard = pools['standard']
images = {(c['printing_id'], c.get('face_index')): c
          for c in read('art/manifest.json')['images'] if c.get('size') == 'large'}
raw = {c['code']: c for c in read('raw/netrunnerdb-cards.json')['data']}
with tarfile.open(lib / 'raw/netrunner-cards-json-dd06164a.tar.gz') as archive:
    defs = {Path(m.name).stem: json.load(archive.extractfile(m))
            for m in archive if '/v2/cards/' in m.name and m.name.endswith('.json')}
    restrictions = {Path(m.name).stem: json.load(archive.extractfile(m))
                    for m in archive.getmembers() if '/v2/restrictions/' in m.name and m.name.endswith('.json')}
    printings = {row['id']: row['card_id']
                 for m in archive.getmembers() if '/v2/printings/' in m.name and m.name.endswith('.json')
                 for row in json.load(archive.extractfile(m))}

ban_lists = {}
for fmt in ('startup', 'standard'):
    snapshot = nsg['formats'][fmt]
    row = restrictions[snapshot['repository_restriction_id']]
    assert row['format_id'] == fmt and row['date_start'] == snapshot['restriction_start_date']
    assert sorted(row['banned']) == sorted(snapshot['banned_card_ids'])
    assert not (set(row) - {'id', 'format_id', 'date_start', 'name', 'banned', 'max_3_point_agendas'})
    cap = snapshot.get('format_deck_rules', {}).get('corp_maximum_agenda_copies_with_printed_value_at_least_3')
    assert row.get('max_3_point_agendas') == cap
    ban_lists[fmt] = {
        'id': row['id'],
        'name': row['name'].replace('Standard Balance Update', 'Standard Ban List'),
        'effective': row['date_start'],
        'source': snapshot['source_urls'][0],
        'banned': sorted(row['banned']),
        'maxBigAgendas': cap,
    }


def face(code, data, index=None):
    art = images[code, index]['path']
    assert (lib / 'art' / art).is_file()
    return {
        'title': data['title'],
        'text': re.sub('<[^>]*>', '', (data.get('text') or '').replace('<li>', '\n• ')),
        'art': '/art/' + art,
    }


def card_record(key, code, designer, formats):
    data = defs[key]
    return {
        'id': key, 'code': code, **face(code, data),
        'faces': [face(code, {'title': data['title'], **other}, index) for index, other in enumerate(data.get('faces', []))],
        'designer': designer,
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
    cards.append(card_record(key, code, entry['designed_by'], formats))
assert len(cards) == len(set(c['id'] for c in cards)) == 613
for fmt, pool in pools.items():
    assert {c['id'] for c in cards if fmt in c['formats']} == pool
write('banLists.json', ban_lists)
write('cards.json', cards)
# NetrunnerDB decklists can reference any printing, including older reprints
# of a supported card. The main catalog already carries the preferred codes.
preferred = {c['id']: c['code'] for c in cards}
assert all(printings[code] == key for key, code in preferred.items())
reference = json.loads((lib.parent / 'reference/catalog.json').read_text())
sets = {row['id']: row for row in reference['card_sets']}
archive_cards = []
membership = {}
for row in sorted(reference['printings'], key=lambda p: (sets[p['card_set_id']]['date_release'], p['id'])):
    code, key = row['id'], row['card_id']
    membership.setdefault(key, set()).add(row['card_set_id'])
    if key not in preferred:
        preferred[key] = code
        archive_cards.append(card_record(key, code, row['released_by'], []))
assert set(preferred) == set(defs)
write('historicalCards.json', archive_cards)
write('setIndex.json', {'names': {k: v['name'] for k, v in sets.items()},
                        'reprints': {k: sorted(v) for k, v in membership.items() if len(v) > 1}})
write('olderPrintings.json', {code: key for code, key in sorted(printings.items())
                              if key in preferred and code != preferred[key]})
index_art(cards)

# Original box lists use one faction and all the neutral cards on its
# side, in their physical quantities. Reprints resolve to live designs.
box = [row for row in raw.values() if row['pack_code'] == 'core']
original_decks = {}
for row in box:
    if row['type_code'] != 'identity':
        continue
    faction, side = row['faction_code'], row['side_code']
    original_decks['original-' + faction] = {
        'name': '2012 · ' + row['title'], 'format': 'unlimited', 'side': side,
        'identity': printings[row['code']],
        'cards': {printings[c['code']]: c['quantity'] for c in box
                  if c['type_code'] != 'identity' and c['faction_code'] in (faction, 'neutral-' + side)},
    }
assert len(original_decks) == 7
write('originalDecks.json', original_decks)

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
