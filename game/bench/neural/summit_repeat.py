"""E1433. Separate training progress from variation at identical Runner weights.

Run summit_repeat.py from operator game/ in the E1420 environment. Only the
first two panels have matched early and late policies. The third supplies
another unchanged late baseline, never an unmatched growth observation.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import turn_blocks_score as blocks
import turn_parts_score as parts
import turn_trend_score as trend
from turn_robust import families, resample, _summaries

DRIVER = '894f09a56dbee37caae53a23f2fc9a24293c41167de9307803bd5d40f2384214'
ORIGINS, FIELD = trend.ORIGINS, trend.FIELD
ARMS = (('early', 'late'), ('000', '111'), ('base',))


def matched(x):
    """One row per registration, then learner, opponent, and unmixed arm."""
    require(x.shape == (144, 4, 3, 5) and np.isin(x, [0, 1]).all(), 'Missing Runner games')
    a, b, c, d, e = np.moveaxis(x.astype(float), -1, 0)
    return dict(growth=((b-a)+(d-c))/2, summit=(b+d+e)/3, trend_minus_parts=e-d,
                trend_minus_blocks=e-b, parts_minus_blocks=d-b)


def read():
    checks = [blocks.collect(False), parts.collect(False), trend.collect(DRIVER)]
    drivers = [blocks.b, parts.study, trend.study]
    x = np.full((144, 4, 3, 5), -1, np.int8)
    seeds = set()
    for j, origin in enumerate(ORIGINS):
        versions = [driver.identity(origin) for driver in drivers]
        for key in ('pins', 'origin', 'chain', 'reference', 'runtime', 'torch'):
            require(all(s[key] == versions[0][key] for s in versions), 'Unmatched '+key)
        for panel, (driver, report, arms, spec) in enumerate(zip(drivers, checks, ARMS, versions, strict=True)):
            require(tuple(driver.FIELD) == FIELD and tuple(driver.ORIGINS) == ORIGINS, 'Changed order')
            seeds.add(spec['seed'])
            for shard in range(driver.SHARDS):
                name = f'{origin}-{shard}'
                folder = driver.OUTPUT/name
                raw = regular(folder/'complete.json').read_bytes()
                require(sha256(raw).hexdigest() == report['complete'][name], 'Changed receipt')
                for start, pin in json.loads(raw)['batches'].items():
                    doc, actual = driver.checked(folder, spec, int(start))
                    require(pin == actual, 'Changed game records')
                    for row in doc['games']:
                        if row['arm'] not in arms:
                            continue
                        key = row['index'], j, FIELD.index(row['corp']), 2*panel+arms.index(row['arm'])
                        require(x[key] == -1 and row['winner'] in ('runner', 'corp'), 'Bad outcome')
                        x[key] = int(row['winner'] == 'runner')
    require(len(seeds) == 6, 'Repeated or missing shuffles')
    return x


def report(x):
    by_deal = matched(x)
    keys = families()
    weights = resample(keys, draws=10000)
    result = {}
    for group, rivals in trend.GROUPS.items():
        ids = [FIELD.index(r) for r in rivals]
        field = x[:, :, ids]
        effects = {k: v[:, :, ids].mean(axis=2) for k, v in by_deal.items()}
        summary = _summaries(keys, weights, {k: v.mean(1) for k, v in effects.items()})
        for k, v in effects.items():
            summary[k]['by_learner_pp'] = (100*v.mean(0)).tolist()
        result[group] = dict(wins=field.sum(axis=(0, 1, 2)).tolist(), n_each=field[..., 0].size,
                             effects=summary)
    return dict(digest=sha256(x.tobytes()).hexdigest(), panels=result)


if __name__ == '__main__':
    print(json.dumps(report(read()), sort_keys=True, allow_nan=False))
