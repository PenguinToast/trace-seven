"""E1411. Keep clock-qualified devices after a restart.

A missing timed selection excludes that device's two siblings for
that method. Never substitute the untimed endpoint. Each difference
uses only its intersection of devices and reports the denominator.
"""
import numpy as np

from checkpoint_window import require
import fork_strength as s


def eligible(windows, jobs):
    require(set(windows) == set(jobs), 'Missing clock record')
    kept = []
    for job in jobs:
        row = windows[job]
        chosen = row['chosen']
        if chosen is None:
            continue
        require(not row['resumed'] and row['limit'] is not None
                and set(chosen['updates']) == set(chosen['checkpoints']) == set(s.LANES),
                'Ineligible or incomplete device selection')
        kept.append(job)
    return tuple(kept)


def join(stages):
    """Keep the crossover keyed by physical device. Reject partial lanes or mismatched controls."""
    require(tuple(stages) in (('parent', 'ordinary'), ('parent', 'ordinary', 'wave0', 'wave1'))
            and all(tuple(stages[k]) == s.JOBS for k in ('parent', 'ordinary'))
            and all(set(x) <= set(s.JOBS) for x in stages.values()), 'Unmatched stages')
    groups = {key: {} for key in ('parent', *s.ARMS)}
    seen = set()
    for job in s.JOBS:
        first = stages['parent'][job][s.LANES[0], 0]['games']
        require(len(first) == 144, 'Incomplete openings')
        for stage, table in stages.items():
            if job not in table:
                continue
            age = 0 if stage == 'parent' else s.ROUNDS
            method = s.fork_receipt.ORDER[job][int(stage[-1])] if stage.startswith('wave') else stage
            require(job not in groups[method] and set(table[job]) == {(lane, age) for lane in s.LANES},
                    'Partial or repeated device')
            group = groups[method][job] = {}
            for lane in s.LANES:
                row = table[job][lane, age]
                require(row['sha'] not in seen, 'Repeated comparison checkpoint')
                seen.add(row['sha'])
                for a, b in zip(first, row['games'], strict=True):
                    require((a.labels, a.identities, a.lists) == (b.labels, b.identities, b.lists)
                            and {k: v for k, v in a.winners.items() if 'net' not in k}
                            == {k: v for k, v in b.winners.items() if 'net' not in k},
                            'Unmatched opening or control')
                group[lane, 0] = row
    return groups


def contrast(left, right, cells, crossed):
    """Both siblings of a deal stay together. Report two-learner results separately."""
    common = tuple(j for j in s.JOBS if j in left and j in right)
    if not common:
        return None
    a, b = (np.concatenate([arm[j] for j in common]) for arm in (left, right))
    require(a.shape == b.shape == (2*len(common), 144), 'Missing timed siblings')
    delta = a-b
    report = dict(devices=list(common), learners=len(delta), openings=144*len(common),
                  left_pct=100*float(a.mean()), right_pct=100*float(b.mean()))
    if common == s.JOBS:
        return dict(**report, **s.effect(delta, crossed))
    points = 100*delta.mean(0)
    require(np.isfinite(points).all(), 'Nonfinite matched scores')
    seeds = s.SEEDS[common[0]]
    return dict(**report, pp=float(points.mean()),
                paired95=np.quantile(cells@points, [.025, .975]).tolist(),
                family95=np.quantile(crossed@points, [.025, .975]).tolist(),
                by_seed={str(seed): 100*float(row.mean()) for seed, row in zip(seeds, delta, strict=True)},
                by_rate={str(s.rate(common[0], i)): 100*float(row.mean()) for i, row in enumerate(delta)})


def analyze(groups):
    keys, fields = {}, {}
    for job in s.JOBS:
        keys[job], fields[job] = s.aligned({k: {job: rows[job]} for k, rows in groups.items() if job in rows})
    first, second = s.JOBS
    require(keys[first] == keys[second], 'Mismatched time grids')
    weights = s.cache_strength.resample(keys[first], draws=8000)
    comparisons = [(arm, base) for arm in s.ARMS for base in ('parent', 'hard_control')]
    comparisons += [('paired', 'ordinary'), ('paired', 'single'), ('single', 'ordinary')]
    result = {}
    for side in s.SIDES:
        result[side] = {}
        for label, rivals in s.METRICS.items():
            indices = [s.FINAL.index(r) for r in rivals]
            wins, rates = {}, {}
            for job, arms in fields.items():
                for name, table in arms.items():
                    matrix = table[side][:, :, indices]
                    rates.setdefault(name, {})[job] = matrix.mean(2)
                    if name == 'hard_control':
                        require(np.array_equal(*matrix), 'Different same-seat controls')
                        matrix = matrix[:1]
                    wins.setdefault(name, {})[job] = dict(wins=int(matrix.sum()), n=matrix.size)
            pairs = {a+'_minus_'+b: contrast(rates.get(a, {}), rates.get(b, {}), *weights)
                     for a, b in comparisons}
            result[side][label] = dict(totals_by_device=wins, changes_pp=pairs)
    return result
