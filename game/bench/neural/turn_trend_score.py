"""E1420. Compare forward and backward tilts of Runner main decisions.

Run from operator game/ with --driver-sha SHA, the trusted LF-normalized
turn_trend.py digest. Add --progress for coverage only. Full scoring
requires all eight final receipts before it reads the game outcomes.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require, regular
from turn_robust import families, resample, _summaries
import turn_trend as study


ARMS = ('base', 'further', 'back', 'first', 'later')
ORIGINS = ('a0', 'a1', 'b0', 'b1')
FIELD = ('medium', 'guarded', 'hard')
GROUPS = {'transfer': FIELD[:2], **{r: (r,) for r in FIELD}, 'all': FIELD}
PAIRS = [(a, 'base') for a in ARMS[1:]] + [('further', 'back')]


def effects(wins):
    """Differences on the same registrations. First and later are separate tilts."""
    x = np.asarray(wins, dtype=np.float64)
    require(x.ndim == 2 and x.shape[1] == len(ARMS) and ((0 <= x) & (x <= 1)).all(),
            'Bad trend comparison')
    arms = dict(zip(ARMS, x.T, strict=True))
    result = {a+'_minus_'+b: arms[a]-arms[b] for a, b in PAIRS}
    result['main_interaction'] = arms['further']-arms['first']-arms['later']+arms['base']
    return result


def counts(field):
    by_arm = dict(zip(ARMS, np.moveaxis(field, -1, 0), strict=True))
    wins = {k: int(v.sum()) for k, v in by_arm.items()}
    flips = {a+'_minus_'+b: dict(gained=int((by_arm[a] > by_arm[b]).sum()),
                                 lost=int((by_arm[a] < by_arm[b]).sum())) for a, b in PAIRS}
    return dict(n_each=by_arm['base'].size, wins=wins, flips=flips)


def analyze(wins, keys):
    """Keep all learners, shuffles, rivals and assignments paired on each draw."""
    require(wins.shape == (144, 4, 3, 5) and np.isin(wins, (0, 1)).all() and len(keys) == 144,
            'Incomplete trend panel')
    weights = resample(keys, draws=10000)
    origins = {**{g: [i] for i, g in enumerate(ORIGINS)}, 'a': [0, 1], 'b': [2, 3]}
    panels = {}
    for group, rivals in GROUPS.items():
        field = np.take(wins, [FIELD.index(r) for r in rivals], axis=2)
        estimates = _summaries(keys, weights, effects(field.mean(axis=(1, 2))))
        subsets = {}
        for key, indices in origins.items():
            subset = field[:, indices]
            subsets[key] = counts(subset)
            for name, value in effects(subset.mean(axis=(1, 2))).items():
                estimates[name].setdefault('by_origin', {})[key] = 100*float(value.mean())
        panels[group] = dict(**counts(field), by_origin=subsets, effects=estimates)
    return panels


def exposure(row):
    """Count actual changes separately from disagreements on ineligible menus."""
    tally = Counter(row['tally'])
    detail = Counter(games=1, changed=tally['changed'], games_changed=int(tally['changed'] > 0),
                     no_opening=int(not tally['first']))
    for phase in ('first', 'later', 'other', 'forced'):
        detail['rows'] += tally[phase]
        for suffix in ('', '_different', '_tv'):
            key = phase+suffix
            detail[key] = tally[key]
    active = {'base': (), 'further': ('first', 'later'), 'back': ('first', 'later'),
              'first': ('first',), 'later': ('later',)}[row['arm']]
    detail['eligible'] = sum(tally[k] for k in active)
    detail['eligible_tv'] = sum(tally[k+'_tv'] for k in active)
    require(0 <= tally['changed'] <= detail['eligible'], 'Impossible changes')
    return detail


def inventory(driver_sha, progress):
    require(re.fullmatch('[0-9a-f]{64}', driver_sha) and study.ARMS == ARMS and study.FIELD == FIELD
            and study.ORIGINS == ORIGINS and study.SHARDS == 2 and study.WIDTH == 3,
            'Changed trend design')
    specs = [study.identity(origin) for origin in ORIGINS]
    for key in ('runtime', 'torch', 'code', 'reference', 'chain'):
        require(all(s[key] == specs[0][key] for s in specs), 'Different input versions')
    require(specs[0]['code']['turn_trend.py'] == driver_sha, 'Driver changed after pilot')
    batches, receipts = [], {}
    for origin, spec in zip(ORIGINS, specs, strict=True):
        require(spec['origin'] == origin and spec['seed'] == 'trend-dev-e1420-'+origin[0],
                'Unexpected seed or origin')
        for shard in range(study.SHARDS):
            tag = f'{origin}-{shard}'
            folder = study.OUTPUT/tag
            final = folder/'complete.json'
            starts = list(study.offsets(shard))
            require(starts == list(range(shard*3, 144, 6)), 'Wrong shard offsets')
            pins = None
            if not progress or final.exists():
                raw = regular(final).read_bytes()
                receipt = json.loads(raw)
                pins = receipt['batches']
                require(receipt['spec'] == spec and set(pins) == set(map(str, starts))
                        and all(re.fullmatch('[0-9a-f]{64}', v) for v in pins.values()), 'Stale receipt')
                receipts[tag] = sha256(raw).hexdigest()
            for start in starts:
                if pins is not None or (folder/f'{start}.json').exists():
                    batches.append((folder, spec, start, pins[str(start)] if pins is not None else None))
    return batches, receipts


def collect(driver_sha, progress=False):
    batches, receipts = inventory(driver_sha, progress)
    totals = dict(games=0, observations=0, seconds=0.)
    usage = {arm: Counter() for arm in ARMS}
    wins = np.full((144, len(ORIGINS), len(FIELD), len(ARMS)), -1, dtype=np.int8)
    for folder, spec, start, expected in batches:
        if progress:
            # Check only publication coverage. Never call the outcome validator
            # on an incomplete field or accumulate provisional win comparisons.
            raw = regular(folder/f'{start}.json').read_bytes()
            doc, pin = json.loads(raw), sha256(raw).hexdigest()
        else:
            doc, pin = study.checked(folder, spec, start)
        require(expected is None or pin == expected, 'Changed batch')
        require(doc['spec'] == spec and len(doc['games']) == study.WIDTH*len(FIELD)*len(ARMS)
                and doc['rows'] >= 0 and doc['seconds'] > 0, 'Wrong batch coverage')
        totals['games'] += len(doc['games'])
        totals['observations'] += doc['rows']
        totals['seconds'] += doc['seconds']
        if not progress:
            for r in doc['games']:
                key = (r['index'], ORIGINS.index(spec['origin']), FIELD.index(r['corp']), ARMS.index(r['arm']))
                require(wins[key] == -1, 'Repeated game')
                usage[r['arm']].update(exposure(r))
                wins[key] = r['winner'] == 'runner'
    summary = dict(**totals, batches=len(batches), complete=receipts, driver=driver_sha)
    if progress:
        return summary
    require(sum(v['rows'] for v in usage.values()) == totals['observations']
            and len(receipts) == 8 and totals['games'] == wins.size, 'Incomplete field')
    return dict(**summary, exposure=usage, panels=analyze(wins, families()))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--driver-sha', required=True)
    cli.add_argument('--progress', action='store_true')
    print(json.dumps(collect(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
