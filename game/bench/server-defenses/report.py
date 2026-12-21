"""Compare the archived pairs, or two JSONL files from play.mjs."""
from collections import Counter
import gzip
import json
from pathlib import Path
import subprocess
import sys

folder = Path(__file__).resolve().parent
fresh = sys.argv[1:2] == ['fresh']
deals = subprocess.check_output([sys.executable, folder / 'registrations.py', *(['fresh'] if fresh else [])])
games = {r['seed']: r for r in map(json.loads, deals.splitlines())}
assert len(games) == (30 if fresh else 180)


def results(path):
    with (gzip.open if str(path).endswith('.gz') else open)(path, 'rt') as stream:
        data = list(map(json.loads, stream))
    by_seed = {d['seed']: d for d in data}
    assert len(data) == len(by_seed) and by_seed.keys() == games.keys()
    assert all(games[k]['card'] == d['card'] for k, d in by_seed.items())
    return by_seed


inputs = sys.argv[2:] if fresh else sys.argv[1:]
prefix = 'fresh-' if fresh else ''
a, b = map(results, inputs or [folder / (prefix + arm + '.jsonl.gz') for arm in ('before', 'after')])
upgrades = list(dict.fromkeys(r['card'] for r in games.values()))
print('Group | finished pairs | changed action sequences | wins before | wins after | gained | lost')
for card in [*upgrades, 'all']:
    pairs = [(a[s], b[s]) for s, d in games.items() if card in (d['card'], 'all')]
    done = [(x, y) for x, y in pairs if x['winner'] and y['winner']]
    counts = Counter((x['winner'] == 'runner', y['winner'] == 'runner') for x, y in done)
    won, gained, lost = counts[True, True], counts[False, True], counts[True, False]
    print(card, len(done), sum(x['actions'] != y['actions'] for x, y in done),
          won + lost, won + gained, gained, lost, sep=' | ')

for name, rows in [('before', a.values()), ('after', b.values())]:
    print(name, 'stalls', [d['seed'] for d in rows if d['winner'] is None])
    print('Upgrade | installed games | rezzed games | games with effect | effects | steals or traces beaten')
    for card in upgrades:
        effects = []
        for d in rows:
            outcomes = ([not t['blocked'] for t in d['traces']] if card == 'ash_2x3zb9cy'
                        else [t['stolen'] for t in d['taxes'] if card in t['sources']])
            effects.append(outcomes)
        print(card, sum(card in d['installed'] for d in rows), sum(card in d['rezzed'] for d in rows),
              sum(bool(es) for es in effects), sum(map(len, effects)), sum(map(sum, effects)), sep=' | ')
    print('games with any effect', sum(bool(d['taxes'] or d['traces']) for d in rows))
    print('steals', sum(d['steals'] for d in rows))
    print('installed upgrades trashed', Counter(card for d in rows for card in d['trashed']))
    print('games showing a persistent upgrade', sum(d['persistentViews'] > 0 for d in rows))
    print('agenda accesses with a persistent upgrade', sum(bool(t['persistent']) for d in rows for t in d['taxes']))
    if fresh:
        print('psi games', Counter(t['id'] for d in rows for t in d['psi']))
    print('Ash at initiation | traces | beaten | blocked and trashed | blocked and left in place')
    for known, title in [(True, 'known'), (False, 'unknown'), (None, 'unclassified')]:
        runs = [t for d in rows for t in d['traces'] if t['known'] == known]
        blocked = [t for t in runs if t['blocked']]
        removed = sum(t['removed'] for t in blocked)
        print(title, len(runs), len(runs) - len(blocked), removed, len(blocked) - removed, sep=' | ')
