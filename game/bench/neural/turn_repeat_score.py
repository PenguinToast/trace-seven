"""Score repeated real choices against the frozen E1202 and E1204 forecasts.

Real continuations are offline outcomes only. No oracle label is trained
on or supplied to the players. Resample physical pairs, including every
future of each game in every resampled copy.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from plans_field import paired
from turn_factor_score import choose, read
from turn_horizon import FIELD, HORIZONS
from turn_repeat import ORIGINAL, verify


CROSSED = {'a': 'd3c0b2e773353c024a13e297abdd08df868512310cbe080ab7163918bf79f26c',
           'b': 'c5948aaf7646d3d0dd97484cc463ad5c7678ab9fc5ae102f3c7b773b8d08aa37'}


def panel(directory, grid, through):
    data, _, pin = read(directory/f'turn-factor-e1204-{grid}', grid)
    require(pin == CROSSED[grid], 'Changed E1204 predictions')
    refs = [ref for ref, _ in data]
    # Lock the rule before opening the three new sets of outcomes.
    decisions = [dict(ref['choices'], **{
        'four_'+h: choose(ref['root'], values[h] if values else None)['four'] for h in HORIZONS})
        for ref, values in data]
    root = directory/f'turn-actual-e1206-{grid}'
    evidence, receipts, futures = None, [], []
    for replica in range(1, through+1):
        raw = (root/f'result-{replica}.json').read_bytes()
        header = json.loads(raw)
        receipts.append(sha256(raw).hexdigest())
        ev = header['evidence']
        require(header['replica'] == replica and ev['original'] == ORIGINAL and ev['pins'] == json.loads(
            (directory/f'turn-factor-e1204-{grid}'/'result.json').read_bytes())['evidence']['pins']
            and ev['seed'] == f'turn-horizon-e1199-repeat-{grid}' and (not evidence or ev == evidence),
            'Changed continuation study')
        evidence = ev
        rows, files = [], {}
        for offset in range(0, 144, 16):
            name = f'{replica}-{offset}.json'
            body = (root/name).read_bytes()
            files[name] = sha256(body).hexdigest()
            chunk = json.loads(body)
            verify(chunk, refs[3*offset:3*offset+48], replica)
            rows.extend(r['actual'] for r in chunk)
        require(files == header['files'] and len(rows) == len(refs), 'Changed outcomes')
        futures.append(rows)
    return [(r, d, [f[i] for f in futures]) for i, (r, d) in enumerate(zip(refs, decisions, strict=True))], \
        receipts, evidence['code']


def signal(d):
    """For independent futures with a shared fixed deal, average ordered
    cross-products estimates squared conditional win advantage. Squaring
    the sample mean would include Monte Carlo noise even at zero signal.
    """
    n = len(d)
    require(n >= 2 and all(x in (-1, 0, 1) for x in d), 'Missing paired outcomes')
    return (sum(d)**2-sum(x*x for x in d))/(n*(n-1))


def score(games):
    rows, by_pair, caps, fixed = [], {}, Counter(), Counter()
    for ref, choices, actuals in games:
        root, index = ref['root'], ref['index']
        a, b = map(str, root['moves']) if root else ('-1', '-1')

        def difference(outcome):
            return int(outcome[b]['winner'] == 'runner')-int(outcome[a]['winner'] == 'runner')

        original = difference(ref['actual'])
        new = [difference(outcome) for outcome in actuals]
        by_pair.setdefault(index, []).append(signal([original, *new]))
        for outcome, d in zip(actuals, new, strict=True):
            for key, item in outcome.items():
                if item['kind'] != 'terminal':
                    caps['sampled' if key == a else 'alternative'] += 1
            if original and all(v['kind'] == 'terminal' for v in (*ref['actual'].values(), *outcome.values())):
                fixed['same' if d == original else 'opposite' if d else 'equal'] += 1
            # A single original winner is a diagnostic, never a playable rule.
            row = {k: outcome[str(move)] for k, move in choices.items()}
            rows.append(dict(row, index=index, alternative=outcome[b], first_winner=outcome[b if original > 0 else a]))
    means = np.array([np.mean(group) for group in by_pair.values()])
    require(len({len(group) for group in by_pair.values()}) == 1, 'Unbalanced pair weights')
    bootstrap = np.random.default_rng(1206).choice(means, (10000, len(means))).mean(1)
    return dict(games=len(games), futures=len(rows), caps=caps, original_split=fixed,
                mean_square=float(means.mean()), interval95=np.quantile(bootstrap, [.025, .975]).tolist(),
                wins={k: sum(r[k]['winner'] == 'runner' for r in rows) for k in rows[0] if k != 'index'},
                changes={k: paired(rows, k, 'sampled') for k in rows[0] if k not in ('sampled', 'index')})


def report(directory, through):
    require(through in (1, 2, 3), 'Wrong repetition count')
    a, left, first = panel(directory, 'a', through)
    b, right, second = panel(directory, 'b', through)
    require(first == second, 'Different workers')
    fields = [('all', FIELD), ('transfer', FIELD[:2]), *((k, (k,)) for k in FIELD)]
    return dict(through=through, complete=through == 3, code=first, a=left, b=right,
                panels={name: score([row for row in a+b if row[0]['corp'] in foes]) for name, foes in fields})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('--through', type=int, default=3, choices=(1, 2, 3))
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
