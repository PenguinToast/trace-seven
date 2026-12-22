"""E1349. Size one- and two-round targets on the pinned E1279 histories.

Use all ordinary training deals and the four archived parent policies.
Reported variation is empirical dispersion, not a gradient noise estimate.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import opening_delay as saved
from opening_advantage import choose


def games(slot):
    raw = regular(saved.destination(slot).absolute()).read_bytes()
    require(sha256(raw).hexdigest() == saved.PINS[slot], 'Changed E1279 replay')
    with np.load(BytesIO(raw), allow_pickle=False) as z:
        lengths, data, outcomes = z['lengths'], z['data'], z['outcomes']
    require(len(lengths) == len(outcomes) == saved.ORDINARY and data.shape == (sum(map(int, lengths)), 6)
            and np.isfinite(data).all() and np.isin(outcomes, (-1, 1)).all(), 'Bad captured histories')
    for rows, end in zip(np.split(data, lengths.cumsum()[:-1]), outcomes, strict=True):
        turns = rows[:, 1].astype(np.int64)
        require((turns == rows[:, 1]).all(), 'Invalid round id')
        yield turns, rows[:, 2] == saved.MAIN, np.append(rows[:, 3].astype(float), end), rows[:, 4].astype(float)


def score(samples, rounds, scope):
    parts = []
    for turns, main, values, adv in samples:
        roots, future = choose(turns, main, rounds, scope)
        parts.append(np.column_stack((adv[roots], values[future]-values[roots],
                                     future == len(turns), future-roots-1)))
    old, new, terminal, gap = np.concatenate(parts).T
    original = sum(x @ x for *_, x in samples)
    require(original > 0 and old @ old > 0 and new @ new > 0, 'Empty actor')
    # Exact label pressure on the same Runner history with unselected terms unchanged.
    def energy(share):
        changed = old*(1-share)+new*share
        return 1+(changed @ changed-old @ old)/original

    return dict(rows=len(old), terminal=int(terminal.sum()), median_gap=float(np.median(gap)),
                rms=[float(np.sqrt(np.mean(x*x))) for x in (old, new)],
                sd=[float(x.std()) for x in (old, new)], opposite=float(np.mean(old*new < 0)),
                energy=[energy(share) for share in (.25, .5, 1.)])


def report():
    matched = [list(games(i)) for i in range(4)]
    all_games = sum(matched, [])
    total = sum(len(t) for t, *_ in all_games)
    require(len(all_games) == 1720 and total == 513607, 'Different cohort')
    result = dict(games=len(all_games), voluntary=total)
    for scope in ('opening', 'main'):
        for rounds in (1, 2):
            row = score(all_games, rounds, scope)
            energy = [score(group, rounds, scope)['energy'][-1] for group in matched]
            result[f'{scope}-{rounds}'] = dict(**row, learner_range=[min(energy), max(energy)])
    return result


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
