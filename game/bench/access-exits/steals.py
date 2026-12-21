"""Compare actual steals on separate runs or extract receipts from play.mjs JSONL."""
import argparse
import csv
import gzip
import json
import sys
from collections import Counter
from itertools import combinations
from pathlib import Path

here = Path(__file__).resolve().parent
arms = ('B', 'Final')


def extract(game, arm):
    runs = Counter((r['turn'], r['decision']) for r in game['runs'])
    receipts = []
    for s in game['steals']:
        turn, run = s['turn'], s.get('run')
        assert run is None or runs[turn, run] == 1
        receipts.append((turn, run, s['site']))
    return dict(arm=arm, seed=game['seed'], receipts=receipts)


def turns(receipts):
    linked = (r for r in receipts if r[1] is not None and r[2])
    return {t for (t, r, s), (u, a, b) in combinations(linked, 2)
            if t == u and r != a and s != b}


def compare():
    with gzip.open(here / 'deals.jsonl.gz', 'rt') as f:
        deals = {d['seed']: d for d in map(json.loads, f)}
    panels = {name: {k for k, d in deals.items() if d['panel'] == name}
              for name in ('nrdb', 'reboot', 'new', 'oldr', 'adam')}
    panels['primary'] = panels['nrdb'] | panels['reboot']
    adam = {deals[k]['runner']['id'] for k in panels['adam']}
    panels['all Adam'] = panels['adam'] | {k for k in panels['reboot'] if deals[k]['runner']['id'] in adam}
    counts = {a: {} for a in arms}
    with gzip.open(here / 'results.csv.gz', 'rt') as f:
        totals = {(r['seed'], r['arm']): int(r['steals']) for r in csv.DictReader(f)}
    with gzip.open(here / 'steals.jsonl.gz', 'rt') as f:
        for r in map(json.loads, f):
            games = counts[r['arm']]
            assert r['seed'] not in games
            key = (r['seed'], 'before' if r['arm'] == 'B' else 'after')
            assert len(r['receipts']) == totals.pop(key)
            games[r['seed']] = len(turns(r['receipts']))
    assert not totals and all(c.keys() == deals.keys() for c in counts.values())
    print('panel,deals,original turns,final turns,original games,final games,original %,final %,final only,original only')
    for panel, keys in panels.items():
        before, after = ({k for k in keys if counts[arm][k]} for arm in arms)
        print(panel, len(keys), *(sum(counts[a][k] for k in keys) for a in arms),
              len(before), len(after), *(f'{100 * len(g) / len(keys):.2f}' for g in (before, after)),
              len(after - before), len(before - after), sep=',')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--arm', choices=arms, help='extract from full games on stdin')
    args = parser.parse_args()
    if args.arm:
        for game in map(json.loads, sys.stdin):
            print(json.dumps(extract(game, args.arm), separators=(',', ':')))
    else:
        compare()
