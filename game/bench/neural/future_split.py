"""E908. Can the learner separate general menu features from the move it took?

Use the same two-pass offline procedure, parents, games and 128 targets as
E906. Both fits have the same width. The second feature block is zero in
the control. Replacing that block by zero after fitting the treatment
measures how much it uses the selected action, with all weights held fixed.
"""
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import future_signal as probe


def inputs(chosen, mean):
    probe.require(chosen.ndim == 2 and chosen.shape == mean.shape, 'Mismatched actions')
    return torch.cat((mean, chosen-mean), 1), torch.cat((mean, torch.zeros_like(mean)), 1)


def evaluate(job):
    game, side, chosen, mean, target = probe.load(job)
    split, control = inputs(chosen, mean)
    del chosen, mean
    heads = probe.fit(game, side, split, control, target)
    held = np.flatnonzero(game % 5 == 4)
    # errors also evaluates the first head using the second feature matrix.
    loss = probe.errors(heads, split[held], control[held], target[held])
    draws = np.random.default_rng(probe.SEED+1).integers(len(probe.HELD), size=(probe.DRAWS, len(probe.HELD)))
    stats = {}
    for s, label in enumerate(probe.SIDES):
        at = side[held] == s
        paired = probe.summarize(game[held][at], loss[at], draws)
        values, delta = paired['menu_error'], paired['reduction']
        stats[label] = dict(games=paired['games'], rows=paired['rows'], split=values['chosen'],
                            mean=values['fitted_mean'], removed=values['substitute_mean'],
                            vs_mean=delta['fitted_mean'], vs_removed=delta['substitute_mean'])
    return dict(steps=heads[0].steps, seats=stats)


if __name__ == '__main__':
    probe.require(not torch.cuda.is_available() and sorted(probe.PINS) == ['relay-a', 'relay-b'],
                  'Expect CPU and both parents')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    for job in probe.PINS:
        print(job, json.dumps(evaluate(job), allow_nan=False), flush=True)
