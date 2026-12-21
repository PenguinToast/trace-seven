"""E1226. Matched changes in the outcomes of complete unaided games."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_robust import families, resample, _summaries
from turn_switch import (ARMS, FIELD, ORIGINS, SHARDS, identity, jobs, offsets,
                         read, regular, require, validate)


def effects(wins):
    """Input has one row per registration and six columns in ARMS order.

    Average each one-factor change over the two settings of the
    complementary factor. The two changes sum to total growth.
    """
    require(wins.ndim == 2 and wins.shape[1] == len(ARMS) and np.isfinite(wins).all()
            and wins.min() >= 0 and wins.max() <= 1, 'Bad arm rates')
    early, late, opening, rest, odd, even = wins.T
    return dict(growth=late-early,
                opening=((opening-early)+(late-rest))/2,
                rest=((rest-early)+(late-opening))/2,
                within=((late-rest)-(opening-early))/2,
                between=((late-even)-(odd-early))/2,
                opening_vs_early=opening-early, rest_vs_early=rest-early,
                odd_vs_early=odd-early, even_vs_early=even-early)


def movement(rows):
    tally = Counter()
    for r in rows:
        tally.update(r['tally'])
    result = {}
    for k in ('first', 'later', 'other'):
        n = tally[k]
        require(n > 0, 'No decisions in stratum')
        result[k] = dict(n=n, tv=tally[k+'_tv']/n, changed=tally[k+'_different']/n)
    return result


def collect(directory):
    results, evidence = {}, {}
    for origin in ORIGINS:
        spec = identity(directory, origin)
        for shard in range(SHARDS):
            folder = directory/f'turn-switch-e1226-{origin}-{shard}'
            raw = regular(folder/'complete.json').read_bytes()
            receipt = json.loads(raw)
            require(receipt['spec'] == spec and receipt['seconds'] > 0
                    and set(receipt['files']) == {f'{i}.json' for i in offsets(shard)},
                    'Unexpected evaluation input')
            total = 0
            for i in offsets(shard):
                name = f'{i}.json'
                batch = read(folder/name, receipt['files'][name])
                total += validate(batch, jobs(spec['seed'], i))
                for r in batch:
                    key = (origin, r['index'], r['corp'], r['arm'])
                    require(key not in results, 'Repeated game')
                    results[key] = r
            require(total == receipt['total'], 'Missing observations')
            evidence[f'{origin}-{shard}'] = dict(sha=sha256(raw).hexdigest(), rows=total,
                                                seconds=receipt['seconds'])
    require(len(results) == len(ORIGINS)*144*len(FIELD)*len(ARMS), 'Wrong coverage')
    return results, evidence


def report(directory):
    results, evidence = collect(directory)
    keys = families()
    draws = resample(keys, draws=10000)
    panels = {}
    for label, origins, rivals in [('all', ORIGINS, FIELD), ('transfer', ORIGINS, FIELD[:2]),
                                   *((f, ORIGINS, (f,)) for f in FIELD),
                                   *((g, (g,), FIELD) for g in ORIGINS)]:
        rows = [[results[g, i, f, k] for k in ARMS]
                for i in range(144) for g in origins for f in rivals]
        wins = np.array([[int(r['winner'] == 'runner') for r in row] for row in rows])
        changes = effects(wins.reshape(144, -1, len(ARMS)).mean(axis=1))
        panels[label] = dict(deals=len(rows), wins=dict(zip(ARMS, wins.sum(axis=0).tolist())),
                             effects=_summaries(keys, draws, changes),
                             movement={k:movement([r[j] for r in rows]) for j,k in enumerate(ARMS[:2])},
                             same_trace=sum(r[0]['trace'] == r[1]['trace'] for r in rows),
                             discordant=int((wins[:, 0] != wins[:, 1]).sum()))
    return dict(files=evidence, games=len(results), panels=panels)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    print(json.dumps(report(cli.parse_args().directory), sort_keys=True, allow_nan=False))
