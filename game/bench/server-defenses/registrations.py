"""Emit the paired server-defense deck registrations and new shuffle seeds."""
import gzip
import hashlib
import json
from pathlib import Path
import sys

# Give scarce upgrades first choice when several appear in one list.
upgrades = ['old_hollywood_grid', 'ben_musashi', 'strongbox', 'red_herrings', 'ash_2x3zb9cy']
here = Path(__file__).resolve().parent
deals = {}
runners = {}
for panel in ('sequences', 'access-exits'):
    with gzip.open(here.parent / panel / 'deals.jsonl.gz', 'rt') as stream:
        for game in map(json.loads, stream):
            if game['corp'].get('date'):
                deals.setdefault(game['corp']['id'], game)
                runners[game['runner']['id']] = game['runner']
fresh = sys.argv[1:] == ['fresh']
groups = {}
for name in upgrades:
    pool = sorted((d for d in deals if name in deals[d]['corp']['cards']),
                  key=lambda d: (-deals[d]['corp']['cards'][name], d))
    assert pool
    groups[name] = [deals.pop(d) for d in pool]
    for game in groups[name][:36]:
        runners.pop(game['runner']['id'], None)

for name, pool in groups.items():
    if fresh:
        pool = pool[36:] + pool[:36]
    for i in range(18 if fresh else 36):
        game = pool[i % len(pool)]
        corp, runner = game['corp'], game['runner']
        if fresh:
            year = int(corp['date'][:4])
            opponent = min(runners, key=lambda r: (
                abs(int(runners[r]['date'][:4]) - year),
                hashlib.sha256((corp['id'] + r).encode()).digest()))
            runner = runners.pop(opponent)
            # Pair all decks first to preserve the original draw of opponents.
            if i % 3:
                continue
        pair = (corp['id'] + runner['id']).encode()
        prefix = 'server-guard-v2-' if fresh else 'server-guard-v1-'
        seed = prefix + hashlib.sha256(pair).hexdigest()[:16] + '-' + str(i // len(pool))
        print(json.dumps(dict(seed=seed, card=name, corp=corp, runner=runner)))
