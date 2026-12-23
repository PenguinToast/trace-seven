"""E1528. Is a second-turn plan worth following after observing the reply?

Use one frozen rule on all development starts. Predict endorsement from
the closest forecast Runner value at the new turn. Break ties in
expectation. The placebo permutes the simulated landmark values within
the same start, averaging every assignment, preserving world support.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reply_value as replay
from reply_value import study, first, require
from two_round_score import SCOPES, DEALS, check
from response_grid import resample, _summaries
from turn_robust import families


def closest(visible, values, supports):
    """Return expected follow rates under nearest and shuffled labels."""
    values, supports = np.asarray(values), np.asarray(supports)
    require(values.shape == supports.shape == (4,) and (np.abs(values) <= 1).all()
            and supports.dtype == bool, 'Expected four world votes')
    valid = np.abs(values) < 1  # Exclude terminal substitutions conservatively.
    if visible is None or not valid.any():
        return 0., 0.
    require(-1 <= visible <= 1, 'Invalid visible value')
    d = np.abs(values[valid]-visible)
    return float(supports[valid][d == d.min()].mean()), float(supports[valid].mean())


def gate(visible, row, opening, extended):
    if row['issue']:
        require(row['issue'] == 'no-root' and visible is None, 'Bad fallback')
        return 0., 0.
    code = row['choices']['both']
    anchor = code >> 4
    i = row['starts'].index(anchor)
    j = study.EXTEND.index(code & 15)
    two = np.asarray(extended['two']).reshape(2, 8, 4)
    require(np.max(np.abs(two[:, 0]-np.asarray(opening['two'])[row['starts']])) <= 1e-5,
            'Original ordinary extensions differ')
    require(row['choices']['release'] == anchor << 4, 'Changed first turn')
    return closest(visible, opening['one'][anchor], two[i, j] > two[i, 0])


def score(near, random, both, release):
    d = both-release
    return dict(near_vs_shuffled=(near-random)*d, near_vs_release=near*d,
                near_vs_both=(near-1)*d, shuffled_vs_release=random*d,
                both_vs_release=d)


def report():
    header = replay.inputs()
    n, digest = replay.pin(replay.OUTPUT)
    require(n == 144, 'Incomplete reply-value archive')
    rows = {}
    drift = repairs = 0
    for g in 'ab':
        evidence, _, _ = first.pins(g)
        for start in range(0, DEALS, first.WIDTH):
            prefix = f'{g}-{start}'
            data = json.loads((replay.OUTPUT/(prefix+'.json')).read_bytes())
            require(data['meta'] == dict(**header, grid=g, start=start), 'Changed replay')
            tag = prefix+'.preview.json'
            one = json.loads((first.OUTPUT/tag).read_bytes())['rows']
            pre = json.loads((study.OUTPUT/tag).read_bytes())
            result = data['result']
            drift += result['drift']
            repairs += int(bool(result['drift']))
            # Freeze the rule's probabilities before joining game results.
            rates = [gate(v, r, o, t) for v, r, o, t in zip(
                result['values'], pre['rows'], one, pre['previews'], strict=True)]
            batch = study.verify(study.OUTPUT, g, start, first.OUTPUT, evidence, 'click-dev-e1517-'+g)
            replay.check(batch, result)
            for row, (q, p), value in zip(batch, rates, result['values'], strict=True):
                check(row)
                a, b = row['both'], row['release']
                require(a['winner'] and b['winner'], 'Unexpected cap')
                key = row['index'], g, row['corp']
                require(key not in rows, 'Duplicate')
                rows[key] = q, p, a['winner']=='runner', b['winner']=='runner', value is not None
    require(len(rows) == 864 and replay.pin(replay.OUTPUT) == (n, digest), 'Replay changed')
    keys = families()
    draws = resample(keys, draws=10000)

    def summarize(foes, grids='ab'):
        group = [rows[i, g, f] for i in range(DEALS) for g in grids for f in foes]
        q, p, a, b, seen = np.asarray(group, dtype=float).T
        contrasts = score(q, p, a, b)
        effects = _summaries(keys, draws, {k: v.reshape(DEALS, -1).mean(1) for k, v in contrasts.items()})
        for effect in effects.values():
            del effect['leave_one_family_pp']
        return dict(starts=len(group), seen=int(seen.sum()), informative=int((q != p).sum()),
                    near_follows=float(q.sum()), random_follows=float(p.sum()), release=int(b.sum()),
                    both=int(a.sum()), near_wins=float((b+q*(a-b)).sum()),
                    shuffled_wins=float((b+p*(a-b)).sum()),
                    added=float(q[a>b].sum()), lost=float(q[b>a].sum()), effects=effects)

    return dict(digest=digest, drift=drift, repaired_batches=repairs,
                **{k: summarize(foes) for k, foes in SCOPES.items()},
                grids={g: summarize(SCOPES['transfer'], g) for g in 'ab'})


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
