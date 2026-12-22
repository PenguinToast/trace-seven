"""E1235. Does the E1077 scaling trend persist over the next three courses?

Run scaling_extension.py on the CPU operator. Rebuild historical development
scores only. No game generation, model files, or confirmation access.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from course_trend import (FIELDS, FINAL, SIDES, assemble, interval, panels,
                          require, resample, slope)
from scored_history import PINS


COURSES = ('relay', 'stride', 'credit', 'cache', 'sweep', 'sustain', 'grow')
GAMES = 240 * 432


def fit(panel):
    """Change in points across this span, keeping both reassessments at each boundary."""
    n, learners, ages, pairs = panel.shape
    require((learners, ages) == (4, 3), 'Expected four learners and three scores per course')
    x = [2*k+t for k in range(n) for t in range(ages)]
    y = panel.transpose(0, 2, 1, 3).reshape(n*ages, learners, pairs)
    return np.einsum('i,ijk->jk', slope(x), y)


def compare(table, draws):
    """Resample a registration across courses, seats, shuffles, policies and opponents."""
    require(table.ndim == 6 and table.shape[:3] == (7, 4, 3) and table.shape[4:] == (2, 4)
            and np.isin(table, [0, 1]).all(), 'Incomplete seven-course grid')
    control = table[..., 1, :]
    require((control == control[:, :, :1]).all() and (control[:, ::2] == control[:, 1::2]).all(),
            'Changed shared reference')

    def stats(values):
        v = values.mean(0)
        return {k: interval(v.mean(), weights@v) for k, weights in zip(('cell', 'family'), draws, strict=True)}

    result = {}
    for label, rivals in FIELDS.items():
        panel = 100*table[..., 0, list(rivals)].mean(-1)
        reference = 100*control[..., list(rivals)].mean(-1)
        early, recent, total = fit(panel[:4]), fit(panel[4:]), fit(panel)
        # Same game budget at every step. Compare equal units without
        # projecting any slope beyond the observed checkpoints.
        delta = (recent/3 - early/4) * (100_000/GAMES)
        result[label] = dict(first_four=stats(early), next_three=stats(recent), all_seven=stats(total),
                             rate_change_per_100k=stats(delta),
                             recent_vs_control=stats(fit((panel-reference)[4:])),
                             all_vs_control=stats(fit(panel-reference)),
                             recent_by_learner=recent.mean(1).tolist(),
                             by_learner=total.mean(1).tolist(),
                             rates=panel.mean((1, 3)).tolist(),
                             controls=reference[:, :, 0].mean((1, 2)).tolist())
    return result


def report():
    series = [(panels.study(**{name: True}), PINS[name+'.verified.json'][2]) for name in COURSES]
    keys, hours, data = assemble(series, scores_only=True)
    draws = resample(keys, draws=8000)
    return dict(hours=hours, courses=COURSES, opponents=FINAL,
                results={s: compare(data[s], draws) for s in SIDES})


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
