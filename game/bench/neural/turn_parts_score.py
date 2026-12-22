"""E1394. Attribute the growth in Runner wins across three decision classes.

Use turn_parts_score.py --progress to check route records without scoring.
Omit the flag only after all eight shards publish their receipts.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from itertools import permutations
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require, regular
from turn_robust import families, resample, _summaries
import turn_parts as study


DRIVER = '32843fbf37170dc12ae295e25ad4eb1cd59d2fdcba747de5714b3efc9ab8bac1'
PHASES = ('first', 'later', 'other')
GROUPS = {'transfer': ('medium', 'guarded'), **{r: (r,) for r in study.FIELD}, 'all': study.FIELD}


def effects(wins):
    """Three-player Shapley decomposition per deal, on win probabilities."""
    x = np.asarray(wins, dtype=np.float64)
    require(study.ARMS == tuple(f'{i:03b}' for i in range(8))
            and x.ndim == 2 and x.shape[1] == 8 and ((0 <= x) & (x <= 1)).all(), 'Invalid win array')
    parts = np.zeros((3, len(x)))
    for order in permutations(range(3)):
        old = 0
        for phase in order:
            new = old | (4 >> phase)
            parts[phase] += x[:, new] - x[:, old]
            old = new
    first, later, other = parts/6
    growth = x[:, 7]-x[:, 0]
    require(np.allclose(first+later+other, growth, rtol=0, atol=1e-12), 'Attribution mismatch')
    # Compare main-menu decisions while marginalizing over both possible
    # nonmain controllers. Keep the interaction separate from the sum.
    y = x.reshape(len(x), 2, 2, 2).mean(axis=3)
    interaction = y[:, 1, 1]-y[:, 1, 0]-y[:, 0, 1]+y[:, 0, 0]
    return dict(later_minus_first=later-first, growth=growth, first=first,
                later=later, other=other, main_interaction=interaction)


def exposure(row):
    arm, log, tally = row['arm'], row['phases'], Counter(row['tally'])
    require(arm in study.ARMS and set(log) <= set('0123') and len(log) <= row['steps'],
            'Bad observation sequence')
    counts = Counter(log)
    for i, name in enumerate((*PHASES, 'forced')):
        require(counts[str(i)] == tally[name], 'Phase count changed')
    # Independent of the driver's lookup table, including a zero on
    # forced rows even in the pure late arm.
    bits = int(arm, 2)
    assignment = bytes(int(bool(bits & (4 >> int(d)))) for d in log)
    require(sum(assignment) == tally['late_rows'] and sha256(assignment).hexdigest() == row['route'],
            'Wrong controller for phase')
    return Counter(games=1, rows=len(log), late=sum(assignment), no_opening=int(not tally['first']),
                   **{k: tally[k] for k in (*PHASES, 'forced')})


def swaps(field, weights):
    """Replace one class of the late policy everywhere. Keep all paired games."""
    require(field.ndim == 4 and field.shape[-1] == 8 and np.isin(field, (0,1)).all(),
            'Bad assignment grid')
    late = field[..., 7].astype(bool)
    changed = {}
    rescued = np.zeros_like(late)
    lost = np.zeros_like(late)
    for phase, mask in zip(PHASES, (3, 5, 6), strict=True):
        other = field[..., mask].astype(bool)
        gain = other & ~late
        harm = late & ~other
        rescued |= gain
        lost |= harm
        net = gain.astype(float)-harm
        effect = net.mean(axis=(1, 2))
        # Three prespecified single-phase replacements on Medium + Guarded.
        # Apply the same conservative bounds descriptively to the other panels.
        bounds = [np.quantile(100*(w @ effect), [.025/3, 1-.025/3]).tolist() for w in weights]
        changed[phase] = dict(mask=study.ARMS[mask], rescued=int(gain.sum()), lost=int(harm.sum()),
                              net_pp=100*float(net.mean()), paired_adjusted_pp=bounds[0],
                              family_adjusted_pp=bounds[1],
                              by_origin=dict(zip(study.ORIGINS, (100*net.mean(axis=(0,2))).tolist(), strict=True)))
    return dict(games=late.size, late_wins=int(late.sum()), any_rescue=int(rescued.sum()),
                any_loss=int(lost.sum()), replacements=changed)


def analyze(wins, keys):
    require(wins.shape == (144, 4, 3, 8) and np.isin(wins, (0, 1)).all()
            and len(keys) == 144, 'Incomplete outcome panel')
    weights = resample(keys, draws=10000)
    origins = {**{g: [i] for i, g in enumerate(study.ORIGINS)}, 'a': [0, 1], 'b': [2, 3]}
    require(tuple(study.ORIGINS) == ('a0','a1','b0','b1'), 'Wrong grid pairing')
    result = {}
    for label, rivals in GROUPS.items():
        field = np.take(wins, [study.FIELD.index(r) for r in rivals], axis=2)
        per_origin = field.mean(axis=2)
        estimates = _summaries(keys, weights, effects(per_origin.mean(axis=1)))
        for group, indices in origins.items():
            for key, value in effects(per_origin[:, indices].mean(axis=1)).items():
                estimates[key].setdefault('by_origin', {})[group] = 100*float(value.mean())
        counts = dict(zip(study.ARMS, field.sum(axis=(0,1,2)).tolist(), strict=True))
        result[label] = dict(n_each=field.size//8, wins=counts, effects=estimates, swaps=swaps(field, weights))
    return result


def collect(progress):
    rows, receipts = {}, {}
    totals = Counter()
    usage = {arm: Counter() for arm in study.ARMS}
    specs = [study.identity(origin) for origin in study.ORIGINS]
    for k in ('runtime', 'torch', 'code', 'reference', 'chain'):
        require(all(s[k] == specs[0][k] for s in specs), 'Different input versions')
    require(specs[0]['code']['turn_parts.py'] == DRIVER, 'Driver changed after pilot')
    for spec in specs:
        origin = spec['origin']
        for shard in range(study.SHARDS):
            tag = f'{origin}-{shard}'
            folder = study.OUTPUT/tag
            final = folder/'complete.json'
            receipt = None
            if not progress or final.exists():
                raw = regular(final).read_bytes()
                receipt = json.loads(raw)
                require(receipt['spec'] == spec and
                        set(receipt['batches']) == {str(i) for i in study.offsets(shard)}, 'Stale receipt')
                receipts[tag] = sha256(raw).hexdigest()
            for start in study.offsets(shard):
                if receipt is None and not (folder/f'{start}.json').exists():
                    continue
                doc, pin = study.checked(folder, spec, start)
                if receipt is not None:
                    require(receipt['batches'][str(start)] == pin, 'Changed batch')
                totals.update(batches=1, seconds=doc['seconds'], observations=doc['rows'])
                for r in doc['games']:
                    key = (origin, r['index'], r['corp'], r['arm'])
                    require(key not in rows, 'Repeated game')
                    usage[r['arm']].update(exposure(r))
                    rows[key] = r['winner'] == 'runner'
    require(sum(v['rows'] for v in usage.values()) == totals['observations'], 'Incomplete exposure')
    summary = dict(**totals, games=len(rows), complete=receipts)
    if progress:
        return summary
    require(len(rows) == 144*4*3*8, 'Incomplete field')
    wins = np.array([[[[rows[g, i, r, k] for k in study.ARMS] for r in study.FIELD]
                      for g in study.ORIGINS] for i in range(144)], dtype=np.int8)
    return dict(**summary, exposure=usage, panels=analyze(wins, families()))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--progress', action='store_true')
    print(json.dumps(collect(cli.parse_args().progress), sort_keys=True, allow_nan=False))
