"""E1295. Do frozen opening features encode repeatable multi-turn effects?

From the operator game directory, CPU only, one BLAS thread, run
delayed_fit.py .neural SHA0 SHA1 SHA2 SHA3. Each SHA pins one complete
delayed_state capture. E1262 supplies the types, split and fixed ridge rule.

The timeline is in observed voluntary Runner openings on distinct later
rounds. The state outcome is conditional on both branches surviving to
that opening in each draw. Score ending before the opening separately on
all active pairs. Individual decks can recur across the registration split.
Repeatability is conditional on the original deal, including hidden state.
Neither a repeatable change nor a predictive one demonstrates planning.
"""
from argparse import ArgumentParser
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import plan_actions_score as original
from plan_order import forecasts
import plan_repeat_score as repeat


def contrasts(states, seen):
    """Use encoded levels so immediate and later changes add exactly.

    Both moves share the root. Its subtraction cancels in their difference.
    Zeroes for absent pairs are storage only and never enter a state fit.
    """
    require(states.ndim == 5 and states.shape[0] == 3 and states.shape[2:] == (2, 3, 14)
            and seen.shape == states.shape[:-1] and seen.dtype == bool
            and np.issubdtype(states.dtype, np.integer) and not states[~seen].any()
            and not (seen[..., 1:] & ~seen[..., :-1]).any(), 'Invalid observation sequence')
    valid = seen.all(axis=2)
    values = np.arcsinh(states.astype(float))
    gap = values[:, :, 0] - values[:, :, 1]
    immediate = np.where(valid[..., :1], gap[:, :, 0], 0.)
    later = np.where(valid[..., 1:, None], gap[:, :, 1:] - immediate[:, :, None], 0.)
    return valid, immediate, later


def adjust(immediate, later, train):
    """A diagnostic target with the linear immediate effect projected out.

    Fit on draw 0 of the training registrations alone. No realized state
    enters the prediction inputs. This statistical adjustment cannot
    identify a causal effect through a particular mediator.
    """
    beta = np.linalg.pinv(immediate[0, train], rcond=1e-10) @ later[0, train]
    return later - immediate @ beta


def summarize(index, slot, active, kinds, features, states, seen, terminal, wins):
    n = 4*430
    require(np.array_equal(index, np.tile(np.arange(430), 4))
            and np.array_equal(slot, np.repeat(np.arange(4), 430))
            and active.shape == (n,) and active.dtype == bool
            and kinds.shape == (n, 2) and (kinds[active] > 0).all() and not kinds[~active].any()
            and features.shape == (n, 192) and features.dtype == np.float64
            and np.isfinite(features).all() and not features[~active].any()
            and terminal.shape == seen.shape == (3, n, 2, 3) and terminal.dtype == bool
            and not (terminal & seen).any() and ((terminal | seen) == active[None, :, None, None]).all()
            and wins.shape == (3, n, 2) and np.isin(wins, (0, 1)).all()
            and np.array_equal(wins[:, ~active, 0], wins[:, ~active, 1]), 'Wrong paired cohort')
    valid, immediate, later = contrasts(states, seen)
    held = index % 3 == 0
    train, keep = ~held & active, active[held]
    require(train.sum() == 1118 and keep.sum() == 557, 'Changed registration split')
    pair = original.Paired(index[held], slot[held])
    types = original.contrast(kinds, 128)
    common = valid[:, held, 2].all(0)
    require(all((common & (slot[held] == s)).any() for s in range(4)), 'Missing learner in survivor sample')

    # An end is an event on each eligible branch, even if neither branch
    # produced a later state. Do not use terminal winner as a state proxy.
    stops = terminal[:, :, 0, 1:].astype(float)-terminal[:, :, 1, 1:]
    ref, full = forecasts(features, types, stops, train, held)
    result, common_gains = {}, {}
    for j, name in enumerate(('one', 'two')):
        reached = valid[:, :, j+1]
        fit = train & reached[0]
        use = reached[:, held].all(0)
        require(all((fit & (slot == s)).any() for s in range(4)), 'Missing learner in fit')
        stopped = terminal[..., j+1][:, held]
        report = result[name] = dict(
            fit=int(fit.sum()), held_registrations=int(np.unique(pair.groups[use]).size),
            paired_by_draw=reached[:, held].sum(1).tolist(),
            ended_by_draw=stopped.sum(1).tolist(),
            ended_runner_wins_by_draw=(stopped & (wins[:, held] == 1)).sum(1).tolist(),
            terminal=repeat.horizon(pair, keep, stops[:, held, j:j+1], ref[:, j:j+1], full[:, j:j+1]))
        response = later[:, :, j]
        # The two forecasts share the same training support and penalty.
        # Future labels on held roots are used only to evaluate predictions.
        targets = np.stack([response, adjust(immediate, response, fit)], axis=2)
        base, ext = forecasts(features, types, targets, fit, held)
        for k, key in enumerate(('delayed', 'adjusted')):
            y, a, b = targets[:, held, k], base[:, k], ext[:, k]
            report[key] = repeat.horizon(pair, use, y, a, b)
            common_gains.setdefault(key, []).append((y, a, b))
    comparisons = {}
    for key, horizons in common_gains.items():
        # Compute both gains before resampling to preserve within-root dependence.
        gains = []
        for y, a, b in horizons:
            gains.append(((y[1:]-a)**2 - (y[1:]-b)**2).sum(-1).mean(0))
        comparisons[key] = dict(one=pair.estimate(gains[0], common),
                                two=pair.estimate(gains[1], common),
                                two_minus_one=pair.estimate(gains[1]-gains[0], common))
    return dict(fit=int(train.sum()), eligible=int(keep.sum()), registered=int(held.sum()),
                registrations=144, common=dict(n=int(common.sum()), **comparisons), **result)


def report(folder, pins):
    import delayed_state
    import opening_pairs_score as source
    import plan_actions as visible
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and len(set(pins)) == len(pins) == 4,
            'Expected four CPU captures')
    rows, samples = [], []
    for slot, pin in enumerate(pins):
        data = delayed_state.read(folder, slot, pin)
        first = visible.read(folder, slot, repeat.PINS[slot])
        cohort = source.sample(folder, slot, visible.PINS[slot])
        require(np.array_equal(data['active'], [r[3] for r in cohort])
                and np.array_equal(data['wins'][0], [r[2] for r in cohort])
                and np.array_equal(data['active'], first['active'])
                and np.array_equal(data['kinds'], first['kinds']) and not first['before'].any(),
                'Changed opening or outcome')
        rows.extend(cohort)
        samples.append(data)
    index, slot, _, active, _, _, features, _ = map(np.asarray, zip(*rows, strict=True))
    kinds = np.concatenate([s['kinds'] for s in samples])
    arrays = [np.concatenate([s[key] for s in samples], axis=1)
              for key in ('states', 'seen', 'terminal', 'wins')]
    return dict(pins=list(pins), **summarize(index, slot, active, kinds, features, *arrays))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=4)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
