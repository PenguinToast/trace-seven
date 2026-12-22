"""E1296. Does a later observed state distinguish openings with different outcomes?

Offline diagnostic only. A realized branch of the same private deal is
privileged at the decision point. No trajectory, training update, search
or choice consumes these forecasts. Run delayed_value.py from operator
game/ with CUDA hidden and one BLAS thread.
"""
from pathlib import Path
import json
import os
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import delayed_state
from plan_actions_score import Paired, ridge


CAPTURES = (
    '10232d279a499bcdd32756f698babc134e354c3e84b430678bd82a9633c423f8',
    'f6d93cf6d8d1d64eda7cc2015a70f29d7e934c33134e8e41ea96309f103e51d6',
    '1d38f64f8661fb33d789609f41179ea1870869f854f90ac9d772a35aa2d38445',
    'aaf39314ba57896eb235b3fdf7c8a79c58bcefae7cae18011f45bfd063b62c04',
)
WINDOWS = ('immediate', 'one', 'two')


def evidence(states, seen, terminal, wins):
    """Only the designated probe draw. Use the same 16 columns at every horizon."""
    n = len(states)
    require(states.shape == (n, 2, 3, 14) and seen.shape == terminal.shape == (n, 2, 3)
            and wins.shape == (n, 2) and np.isin(wins, (0, 1)).all()
            and seen.dtype == terminal.dtype == bool and not (seen & terminal).any()
            and not (seen[:, :, 1:] & ~seen[:, :, :-1]).any()
            and not states[~seen].any(), 'Invalid branch evidence')
    active = (seen | terminal)[:, 0, 0]
    require(((seen | terminal) == active[:, None, None]).all(), 'Missing branch')
    # If a branch has already ended, do not invent a subsequent board or
    # subtract an absent state from a real one. Keep the known outcome.
    paired = seen.all(1)
    levels = np.arcsinh(states.astype(float))
    signed = terminal * (2.*wins[:, :, None]-1.)
    features = np.concatenate(((levels[:, 0]-levels[:, 1])*paired[..., None],
                               (terminal[:, 0].astype(float)-terminal[:, 1])[..., None],
                               (signed[:, 0]-signed[:, 1])[..., None]), axis=-1)
    return active, paired, features


def forecasts(train, held, x, outcomes):
    """Learn whether the observed contrast persists on other continuations."""
    require(train.shape == held.shape == (len(x),) and x.shape[1:] == (3, 16)
            and outcomes.shape == (2, train.sum(), 2) and not (train & held).any()
            and np.isin(outcomes, (0, 1)).all(), 'Unexpected fit outcomes')
    y = (outcomes[:, :, 0].astype(float)-outcomes[:, :, 1]).mean(0)
    return {name: x[held, j] @ ridge(x[train, j], y) for j, name in enumerate(WINDOWS)}


def score(pair, active, surviving, predicted, observed):
    """Score each repeat separately. Keep A on ties and when no opening exists."""
    require(active.shape == surviving.shape == (576,) and observed.shape == (2, 576, 2)
            and np.isin(observed, (0, 1)).all() and not (surviving & ~active).any()
            and (observed[:, ~active, 0] == observed[:, ~active, 1]).all(), 'Wrong evaluation grid')
    a, b = observed.astype(float).transpose(2, 0, 1)
    all_games = np.ones_like(active)
    baseline = ((a-b)**2).mean(0)
    results, losses, picked = {}, {}, {}
    for name, gap in predicted.items():
        require(gap.shape == (576,) and not gap[~active].any() and np.isfinite(gap).all(),
                'Bad contrast or invented decision')
        choose = active & (gap < 0)
        selected = picked[name] = np.where(choose, b, a)
        loss = losses[name] = ((a-b-gap)**2).mean(0)
        results[name] = dict(gain=pair.estimate(baseline-loss, active), switches=int(choose.sum()),
                             wins=int(selected.sum()), by_draw=selected.sum(1).astype(int).tolist(),
                             vs_a=pair.estimate(100*(selected-a).mean(0), all_games))
    changes = {}
    for later, before in (('two', 'one'), ('one', 'immediate'), ('two', 'immediate')):
        diff = losses[before]-losses[later]
        changes[later+'_minus_'+before] = dict(gain=pair.estimate(diff, active),
            paired_states=pair.estimate(diff, surviving),
            win_pp=pair.estimate(100*(picked[later]-picked[before]).mean(0), all_games))
    return dict(scheduled=int(a.size), eligible=int(active.sum()), both_states=int(surviving.sum()),
                a=int(a.sum()), b=int(b.sum()), scores=results, changes=changes)


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Offline only')
    data = [delayed_state.read(folder, i, pin) for i, pin in enumerate(CAPTURES)]
    states, seen, terminal, wins = [np.concatenate([row[k] for row in data], axis=1)
                                     for k in ('states', 'seen', 'terminal', 'wins')]
    index, slot = np.tile(np.arange(430), 4), np.repeat(np.arange(4), 430)
    active, paired, x = evidence(states[0], seen[0], terminal[0], wins[0])
    held = index % 3 == 0
    train = active & ~held
    require(train.sum() == 1118 and active[held].sum() == 557
            and np.array_equal(active, np.concatenate([d['active'] for d in data])), 'Changed support')
    pred = forecasts(train, held, x, wins[1:, train])
    # Secondary calibration. If even finishing both probe games fails to
    # distinguish the repeats, a single sampled pair is a noisy teacher.
    pred['finished'] = wins[0, held, 0].astype(float)-wins[0, held, 1]
    result = score(Paired(index[held], slot[held]), active[held], paired[held, 2], pred, wins[1:, held])
    return dict(captures=CAPTURES, **result)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), sort_keys=True, allow_nan=False))
