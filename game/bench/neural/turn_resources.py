"""E1331. Learn the consequences of a choice over two future Runner turns.

Same environment, training rows, features and test data as E1330. Compare
joint supervision with a detached prediction head at each horizon. Only
the value distribution can rank actions. Resource levels are training
and offline evaluation targets, never an instruction to prefer a move.
"""
from copy import deepcopy
import json
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import delayed_state
from delayed_value import CAPTURES
import menu_context_value as menu
from menu_context_value import atoms

FIELDS = [menu.capture.STATES.index(k) for k in delayed_state.CHANGES]


def successors(game, turn):
    """Index the first voluntary main on the next two distinct played rounds."""
    game, turn = np.asarray(game), np.asarray(turn)
    require(len(game) and game.ndim == 1 and game.shape == turn.shape and (np.diff(game) >= 0).all()
            and ((np.diff(game) > 0) | (np.diff(turn) >= 0)).all(), 'Disordered game')
    starts = np.flatnonzero(np.r_[True, (np.diff(game) != 0) | (np.diff(turn) != 0)])
    here = np.repeat(np.arange(len(starts)), np.diff(np.r_[starts, len(game)]))
    at = here[:, None]+np.array([1, 2])
    later = starts[at.clip(max=len(starts)-1)]
    later[(at >= len(starts)) | (game[later] != game[:, None])] = -1
    return later


def targets(game, turn, levels, fit):
    later = torch.from_numpy(successors(game, turn))
    seen = later >= 0
    change = levels[later.clamp_min(0)].asinh()-levels[:, None].asinh()
    valid = seen[fit]
    require(valid.any(0).all() and torch.isfinite(change).all(), 'Missing observations')
    rms = ((change[fit].square()*valid[..., None]).sum(0)/valid.sum(0)[:, None]).sqrt().clamp_min(.1)
    return (change/rms)*seen[..., None], seen, rms


class Resources(menu.Context):
    def __init__(self, width, counts):
        super().__init__(width, counts)
        self.resources = nn.Parameter(torch.zeros(32, 2*len(FIELDS)))
        self.offset = nn.Parameter(torch.zeros(2, len(FIELDS)))

    def forecast(self, hidden):
        return (hidden @ self.resources).unflatten(-1, (2, len(FIELDS))) + self.offset


def objective(net, chosen, mean, bins, delta, seen, share):
    hidden = net.hidden(chosen, mean)
    ce = -(bins*net.output(hidden).log_softmax(-1)).sum(-1).mean()
    predicted = net.forecast(hidden if share else hidden.detach())
    error = (predicted-delta).square().mean(-1)*seen
    return ce + error.sum()/seen.sum().clamp_min(1)


def learn(chosen, mean, labels, fit, delta, seen):
    bins = atoms.encode(labels)
    torch.manual_seed(1329)
    detached = Resources(chosen.size(1), bins[fit].sum(0))
    shared = deepcopy(detached)
    models = (detached, shared)
    optim = torch.optim.AdamW([p for net in models for p in net.parameters()], lr=.002)
    for _ in range(3):
        for ix in fit[torch.randperm(len(fit))].split(256):
            losses = [objective(net, chosen[ix], mean[ix], bins[ix], delta[ix], seen[ix], bool(k))
                      for k, net in enumerate(models)]
            optim.zero_grad()
            sum(losses).backward()
            optim.step()
    return models


def observed(folder, eligible):
    parts = [delayed_state.read(folder, i, pin) for i, pin in enumerate(CAPTURES)]
    keep = np.tile(np.arange(430) % 3 == 0, 4)
    require(np.array_equal(np.concatenate([p['active'] for p in parts])[keep], eligible),
            'Unmatched test opportunities')
    seen, states = (np.concatenate([p[k] for p in parts], axis=1)[:, keep] for k in ('seen', 'states'))
    levels = np.arcsinh(states.astype(float))
    return seen[:, :, :, 1:].all((0, 2)), levels[:, :, 0, 1:]-levels[:, :, 1, 1:]


@torch.inference_mode()
def effects(net, query, probabilities, moves, rms):
    options = query[torch.arange(len(query))[:, None], moves]
    hidden = net.hidden(options, atoms.means(query, probabilities)[:, None])
    predicted = net.forecast(hidden)*rms
    return (predicted[:, 0]-predicted[:, 1]).double().numpy()


def quality(pair, eligible, evidence, estimates):
    seen, contrast = evidence
    results = {}
    for j, horizon in enumerate(('one', 'two')):
        mask = seen[:, j] & eligible
        y = contrast[:, :, j]
        gains = []
        for prediction in estimates:
            diff = np.zeros_like(y[0])
            diff[eligible] = prediction[:, j]
            gains.append((y*y-(y-diff)**2).sum(-1).mean(0))
        results[horizon] = dict(n=int(mask.sum()), zero=pair.estimate((y*y).sum(-1).mean(0), mask),
                                detached=pair.estimate(gains[0], mask), shared=pair.estimate(gains[1], mask),
                                gain=pair.estimate(gains[1]-gains[0], mask))
    return results


def report(folder):
    study = menu.prepare(folder)
    levels = study.z[:, 0, 192:192+menu.STATE][:, FIELDS]
    delta, seen, rms = targets(study.data['game'], study.data['turn'], levels, study.fit)
    evidence = observed(folder, study.eligible)
    chosen, mean = study.selected()
    results = {}
    for j, key in enumerate(('one', 'two')):
        labels = torch.from_numpy(study.targets[key]).float()
        nets = learn(chosen, mean, labels, study.fit, delta, seen)
        scores = study.compare(j, *map(study.preference, nets))
        require(scores['raw']['net'] == ([-2, -2, 3, -2, 2], [-1, 1, -9, -8, 0])[j]
                and scores['raw']['switches'] == (121, 182)[j], 'Detached control changed E1330 choices')
        predictions = [effects(net, study.query, study.probabilities, study.moves, rms) for net in nets]
        results[key] = dict(comparison=scores, resources=quality(study.pair, study.eligible, evidence, predictions))
    return dict(training=seen[study.fit].sum(0).tolist(), results=results)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
