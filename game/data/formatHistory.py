"""Freeze release pools and deck construction lists from the pinned local archive.

Run independently of generate.py. See ../FORMATS.md for the exceptions and sources.
"""
import json
import sys
import tarfile
from pathlib import Path

here = Path(__file__).resolve().parent
lib = here.parent.parent / 'library'
target = here / 'formatHistory.json'
families = ['standard', 'startup', 'eternal']
index = json.loads((lib / 'nsg/index.json').read_text())['formats']

with tarfile.open(lib / 'raw/netrunner-cards-json-dd06164a.tar.gz') as archive:
    root = archive.getnames()[0] + '/v2/'

    def read(path):
        return json.load(archive.extractfile(root + path + '.json'))

    products = {s['id']: s for s in read('card_sets')}
    pools = {f: {p['id']: set(p['card_set_ids']) for p in read('card_pools/' + f)} for f in families}
    snapshots = {f: read('formats/' + f)['snapshots'] for f in families}
    exclusions = index['eternal']['constructed_exclusions']
    sets = {s: sorted({p['card_id'] for p in read('printings/' + s)} - exclusions.keys())
            for s in sorted(pools['eternal']['eternal'])}
    sets = {s: ids for s, ids in sets.items() if ids}
    designs = set().union(*sets.values())
    restrictions = []
    for path in archive.getnames():
        if not path.startswith(root + 'restrictions/') or not path.endswith('.json'):
            continue
        rule = json.load(archive.extractfile(path))
        # Older clients received aliases for Startup under 'standard' with fake dates.
        if rule['format_id'] in families and 'ignore active date' not in rule['name']:
            restrictions.append(rule)

# NISEI's Eternal MWLs predate the points lists and are absent from v2.
removals = {'friends_in_high_places', 'hired_help', 'museum_of_history', 'faust', 'rumor_mill',
            'salvaged_vanadis_armory', 'sifr', 'watch_the_world_burn'}
for i, date in enumerate(['2018-11-16', '2019-02-22', '2019-04-29']):
    if i == 1:
        removals.remove('museum_of_history')
        removals.update(['24_7_news_cycle', 'aaron_marron', 'temujin_contract'])
    if i == 2:
        removals.add('bloo_moose')
    restrictions.append(dict(id=f'eternal_mwl_1_{i}', name=f'Eternal MWL 1.{i}', date_start=date,
                             format_id='eternal', banned=sorted(removals)))

def costs(groups):
    return {card: int(cost) for cost, ids in groups.items() for card in ids}

def restriction(row):
    assert set(row) <= {'id', 'name', 'format_id', 'date_start', 'banned', 'restricted', 'global_penalty',
                        'universal_faction_cost', 'points', 'point_limit', 'subtypes', 'max_3_point_agendas'}
    assert set(row.get('subtypes', {})) <= {'banned'}
    key, date = row['id'], row['date_start']
    kind = next(k for k in ('sunset', 'mwl', 'points', 'balance', 'ban') if k in key)
    if kind == 'sunset':
        date = '2023-12-31'
    if key == 'standard_ban_list_25_04':
        date = '2025-05-10'
    result = dict(
        id=key, family=row['format_id'], name=row['name'], date=date, kind=kind,
        version=row['name'].split()[-1], banned=sorted(row.get('banned', [])),
        restricted=sorted(row.get('restricted', [])), bannedSubtypes=row.get('subtypes', {}).get('banned', []),
        points=costs(row.get('points', {})), penalty=costs(row.get('global_penalty', {})),
        universal=costs(row.get('universal_faction_cost', {})), copyLimits={})
    # NSG explicitly corrected the NetrunnerDB name. Retain the source ID.
    if key == 'startup_balance_update_26_05':
        result.update(name='Startup Balance Update 26.04', date='2026-04-17', version='26.04')
    if 'point_limit' in row:
        result['pointLimit'] = row['point_limit']
    if 'max_3_point_agendas' in row:
        result['maxBigAgendas'] = row['max_3_point_agendas']
    if key == 'eternal_points_list_26_03':
        result['points']['ritual'] = 1
    if row['format_id'] == 'eternal':
        result['copyLimits']['astroscript_pilot_program'] = 1 if date < '2025-04-04' else 3
    if key in ('napd_mwl_1_1', 'napd_mwl_1_2'):
        result['copyLimits']['astroscript_pilot_program'] = 1
    for field in ('banned', 'restricted', 'points', 'penalty', 'universal', 'copyLimits'):
        assert not set(result[field]) - designs, (key, field, set(result[field]) - designs)
    return result

lists = sorted(map(restriction, restrictions), key=lambda x: (x['date'], x['id']), reverse=True)
assert len(lists) == len({x['id'] for x in lists})

# Use competitive Standard cutoffs where known. Standard retains a pool
# across multiple releases; v2 sometimes omits those interim products.
pools['standard']['rotation_2018'].update(['downfall', 'uprising_booster_pack'])
pools['standard']['rotation_2021'].add('midnight_sun_booster_pack')
standard = dict(revised_core_set='2017-10-01', downfall='2019-03-29', uprising_booster_pack='2019-09-20',
                uprising='2019-12-27', system_gateway='2021-04-09', system_update_2021='2021-04-09',
                midnight_sun='2022-08-05', parhelion='2022-12-16', the_automata_initiative='2023-08-11',
                rebellion_without_rehearsal='2024-03-30', elevation='2025-05-10', vantage_point='2026-03-13')
casual = dict(midnight_sun_booster_pack='2022-03-04', uprising='2019-12-16')
startup = dict(startup_ashes='2021-03-28', startup_borealis_plus_the_automata_initiative='2023-07-31',
               startup_liberation='2024-03-18')

def releases(family):
    changes = {}
    for snap in snapshots[family]:
        pool, date = snap['card_pool_id'], snap['date_start']
        if pool not in changes:
            if family == 'startup':
                date = startup.get(pool, date)
            if pool == 'rotation_2025':
                date = standard['elevation']
            if family == 'eternal':
                date = '2018-11-16'
            changes[pool] = date
    dates = {s: (standard if family == 'standard' else casual).get(s, products[s]['date_release']) for s in sets}
    # The cycle (or later reprint) alone cannot make a design legal early.
    prior = []
    for date in sorted(set(dates.values()) | set(changes.values())):
        active = [key for key, start in changes.items() if start <= date]
        if not active:
            continue
        source = pools[family][max(active, key=changes.get)]
        legal = sorted(s for s in source if s in sets and dates[s] <= date)
        if legal == prior:
            continue
        new = set(legal) - set(prior)
        assert new, (family, date)
        # Gateway and Update were released together. This also chooses Magnum
        # Opus as the latest release when Eternal was introduced.
        anchor = max(new, key=lambda s: (dates[s], s == 'system_gateway', s))
        yield dict(id=family + '-' + anchor, family=family, name=products[anchor]['name'],
                   date=date, sets=legal, count=len(set().union(*(sets[s] for s in legal))))
        prior = legal

rows = []
for family in families:
    end = '9999-12-31'
    for row in reversed(list(releases(family))):
        # The first list in force on opening day and any subsequent updates
        # up to the next release. Sunset coexisted with Standard.
        applicable = []
        for item in lists:
            if item['family'] != family or item['date'] >= end:
                continue
            if item['kind'] == 'sunset':
                if row['date'] <= item['date']:
                    applicable.append(item)
                continue
            # Both 24.01 bans rotated out of Startup in March. There was
            # no applicable restriction until the September update.
            if row['id'] == 'startup-rebellion_without_rehearsal' and item['id'] == 'startup_ban_list_24_01':
                applicable.append(dict(id='', kind='other'))
                break
            applicable.append(item)
            if item['date'] <= row['date']:
                break
        else:
            applicable.append(dict(id='', kind='other'))
        row['list'] = next(item['id'] for item in applicable if item['kind'] != 'sunset')
        row['lists'] = [item['id'] for item in applicable]
        end = row['date']
        rows.append(row)

assert len(rows) == len({row['id'] for row in rows})
assert {item['id'] for item in lists} == {s for row in rows for s in row['lists'] if s}
for family in families:
    current = next(row for row in rows if row['family'] == family)
    pinned = index[family]
    assert current['list'] == pinned['repository_restriction_id']
    assert set().union(*(sets[s] for s in current['sets'])) == set(pinned['eligible_constructed_card_ids'] + pinned['banned_card_ids'])
    rules = next(item for item in lists if item['id'] == current['list'])
    assert rules['banned'] == sorted(pinned['banned_card_ids'])
    if family == 'eternal':
        assert rules['points'] == pinned['format_deck_rules']['points_by_card_id']
        assert rules['copyLimits'] == pinned['format_deck_rules']['deck_limit_overrides']

# Existing IDs are durable references in saved decks. A change in a source
# must never quietly rewrite a list or the set membership of a saved pool.
if target.exists():
    previous = json.loads(target.read_text())
    for key, members in previous['sets'].items():
        assert sets[key] == members, key
    by_pool = {p['id']: p for p in rows}
    for row in previous['pools']:
        assert by_pool[row['id']]['sets'] == row['sets'], row['id']
        assert set(row['lists']) <= set(by_pool[row['id']]['lists']), row['id']
    by_list = {r['id']: r for r in lists}
    for rule in previous['lists']:
        assert by_list[rule['id']] == rule, rule['id']

def compact(value):
    return json.dumps(value, ensure_ascii=False, separators=(',', ':'))

def array(items):
    return '[\n' + ',\n'.join(map(compact, items)) + '\n]'

data = ('{\n"sets":{\n' + ',\n'.join(compact(k) + ':' + compact(v) for k, v in sets.items()) +
        '\n},\n"pools":' + array(rows) + ',\n"lists":' + array(lists) + '\n}\n')
if '--check' in sys.argv:
    assert data == target.read_text(), 'Stale formatHistory.json'
else:
    target.write_text(data)
print(f'{len(rows)} pools, {len(lists)} lists and {len(designs)} constructed designs')
