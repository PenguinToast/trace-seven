"""E571. Estimate the local effect of sampling more sharply on two-choice menus.

The reference trajectories were sampled at temperature 1. Treat .6 and .3
as alternative interventions, each applied independently with probability
epsilon at eligible prompts. The reported difference of derivatives is at
epsilon=0. No multi-step importance weights or win forecasts at epsilon=1.
"""
from pathlib import Path
import argparse
import json
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from paired_credit import advantage
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load


def weight(p):
    """(q_.3(a)-q_.6(a))/p(a), on the sampled action. Stable at either endpoint."""
    p = np.asarray(p, dtype=float)
    require(np.all((p > 0) & (p <= 1)), 'Invalid action probability')
    def density(beta):
        return p**(beta-1)/(p**beta+(1-p)**beta)
    return density(1/.3)-density(1/.6)


def game(rows, side):
    voluntary = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    require(len(voluntary) and voluntary[0, 4] in (-1, 1) and (voluntary[:, 4] == voluntary[0, 4]).all()
            and (np.abs(voluntary[:, 5]) <= 1).all(), 'Inconsistent history')
    # Keep longer menus for the ordinary credit calculation, then mask.
    is_pair = voluntary[:, 2] == 2
    v, z = voluntary[:, 5], voluntary[0, 4]
    a = advantage(v, z)[is_pair]
    p = voluntary[is_pair, 6]
    w = weight(p)
    score = np.stack([np.ones(len(p)), w, w*(z-v[is_pair]), w*a, w*z, np.abs(w)], axis=1)
    # Symmetric in the two options, so this partition is known before the action.
    confident = np.maximum(p, 1-p) >= .9
    return np.stack([score.sum(axis=0), score[~confident].sum(axis=0), score[confident].sum(axis=0)])


def summarize(data, weights):
    """Cluster at registration position across learners with different draws."""
    require(data.ndim == 3 and data.shape[1:] == (GAMES, 6) and np.isfinite(data).all()
            and weights.shape[1] == GAMES and (weights.sum(axis=1) == GAMES).all(),
            'Expected matching full registration rotations')
    total = data.sum(axis=0)
    draws = np.vstack((total.sum(axis=0), weights @ total))
    require((draws[:, 0] > 0).all(), 'No binary decisions')
    def stats(series):
        return dict(point=series[0], paired95=np.quantile(series[1:], [.025,.975]).tolist())
    # z is signed. Dividing by two converts a signed score difference to a win difference.
    scale = 50/(GAMES*len(data))
    result = dict(choices=int(draws[0, 0]), mean_weight=stats(draws[:, 1]/draws[:, 0]),
                  absolute_weight=draws[0, 5]/draws[0, 0])
    for name, col in [('terminal', 2), ('actor', 3), ('uncentered_terminal', 4)]:
        result[name] = stats(scale*draws[:, col])
        result[name]['lanes'] = (50*data[:, :, col].mean(1)).tolist()
    return result


def report(folder):
    weights = np.random.default_rng(571).multinomial(GAMES, np.full(GAMES, 1/GAMES), size=4000)
    groups = [load(folder, jobs, measure=game) for jobs in (ORDERED, SOURCES['cloud-curve-e398'])]
    pooled = np.concatenate(groups, axis=0)
    require(tuple(pooled[:, :, :, 0, 0].sum(axis=(0, 1))) == (140699, 425668), 'Changed binary menu coverage')
    return {key: {side: {bucket: summarize(cohort[:, :, s, i], weights)
                         for i, bucket in enumerate(('all', 'below90', 'atleast90'))}
                  for s, side in enumerate(SIDES)}
            for key, cohort in zip(('E510', 'E516', 'pooled'), [*groups, pooled], strict=True)}


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    print(json.dumps(report(p.parse_args().folder), allow_nan=False))
