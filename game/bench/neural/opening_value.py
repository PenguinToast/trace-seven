"""E1236. Fit detached first-click action values on frozen teacher-free games.

Run opening_value.py .neural with one CPU thread after plan_features.py.
Evaluate local action preferences only, never feed targets to a live actor.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from plan_fit import PINS, require, sources


SEED = 1236


def landmarks(game, turn, residual, horizon):
    """V at a later main menu minus V now, or the signed terminal residual.

    Select the first main decision at least h turns later in the same game.
    A skipped turn can make that interval longer. No later features are inputs.
    """
    require(horizon in (1, 2) and len(game) and game.ndim == 1 and
            game.shape == turn.shape == residual.shape and np.isfinite(residual).all() and
            (np.diff(game) >= 0).all() and ((np.diff(turn) >= 0) | (np.diff(game) > 0)).all(),
            'Invalid training histories')
    target = residual.copy()
    start = np.flatnonzero(np.r_[True, np.diff(game) != 0])
    for first, end in zip(start, np.r_[start[1:], len(game)], strict=True):
        local = turn[first:end].astype(np.int64)
        at = first + np.searchsorted(local, local + horizon)
        valid = at < end
        target[first:end][valid] -= residual[at[valid]]
    return target


def dataset(folder):
    data, _ = sources(folder)
    logged, residual = [], []
    for i, pin in enumerate(PINS):
        raw = (folder/f'plan-features-e1232-{i}.npz').read_bytes()
        require(sha256(raw).hexdigest() == pin, 'Unexpected recorded choice')
        with np.load(BytesIO(raw), allow_pickle=False) as z:
            logged.append(z['logged'])
            residual.append(z['terminal'])
    game, turn = data['game'], data['turn']
    outcome = np.concatenate(residual)
    first = np.r_[True, (np.diff(game) != 0) | (np.diff(turn) != 0)]
    targets = dict(gae=data['adv'], one=landmarks(game, turn, outcome, 1),
                   two=landmarks(game, turn, outcome, 2))
    return data, first, targets, np.concatenate(logged), outcome


def centered(score, p):
    require(p.shape == score.shape and p.ndim == 2, 'Inconsistent menus')
    return score - (score*p).sum(1, keepdim=True)


class Values(nn.Module):
    def __init__(self, width):
        super().__init__()
        self.option = nn.Linear(width, 32)
        self.context = nn.Linear(width, 32, bias=False)
        self.value = nn.Linear(32, 1, bias=False)

    def forward(self, z, p):
        mean = torch.bmm(p[:, None], z)
        hidden = torch.tanh(self.option(z-mean) + self.context(mean))
        return centered(self.value(hidden).squeeze(-1), p)


def fit(z, p, logged, target, train):
    """Identical optimizer, initialization and order for each horizon."""
    torch.manual_seed(SEED)
    head = Values(z.shape[2])
    optim = torch.optim.AdamW(head.parameters(), lr=.002)
    y = target / target[train].std().clamp_min(1e-6)
    for _ in range(3):
        for ix in train[torch.randperm(len(train))].split(256):
            q = head(z[ix], p[ix])
            score = q.gather(1, logged[ix, None]).squeeze(1)
            loss = (score - y[ix]).square().mean()
            optim.zero_grad()
            loss.backward()
            optim.step()
    return head


def learn(z, p, logged, target, train, check):
    head = fit(z, p, logged, target, train)
    with torch.no_grad():
        return torch.cat([head(z[ix], p[ix]) for ix in check.split(256)])


def tilt(q, p):
    """A bounded relative reweighting, at the same local scale for each readout."""
    scale = (q.square()*p).sum(1).mean().sqrt()
    require(torch.isfinite(scale) and scale > 0, 'Degenerate direction')
    delta = centered((.10*q/scale).clamp(-.25, .25), p)
    require((delta.abs() <= .50001).all() and
            torch.allclose((p*delta).sum(1), torch.zeros(len(p)), atol=1e-6), 'Unnormalized test')
    return delta


def summarize(index, rows, samples):
    """Per-decision means. Resample all four policies at each registration together."""
    size = np.bincount(index)
    require(len(size) == samples.shape[1] and size.min() > 0, 'Missing registration')
    totals = np.bincount(index, weights=rows)
    draws = (samples@totals)/(samples@size)
    return [float(totals.sum()/size.sum()), *np.quantile(draws, [.025, .975]).tolist()]


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU operator only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data, first, targets, logged, residual = dataset(folder)
    n = data['n']
    require(((logged >= 0) & (logged < n)).all(), 'Invalid recorded action')
    active = torch.arange(int(n.max())) < torch.from_numpy(n[:, None])
    z = torch.zeros(*active.shape, 192)
    z[active] = torch.from_numpy(data['z']).float()
    p = torch.zeros(active.shape)
    p[active] = torch.from_numpy(data['p'])
    require(torch.equal(p.sum(1), torch.ones(len(n))) and (p >= 0).all() and torch.isfinite(z).all(),
            'Changed training distribution')
    held = data['match'] % 3 == 0
    train = torch.from_numpy(np.flatnonzero(~held))
    test = torch.from_numpy(np.flatnonzero(held & first))
    actual = torch.from_numpy(logged).long()
    cpu = torch.from_numpy(data['chosen']).long()
    actions = dict(logged=actual[test], reconstructed=cpu[test])
    menu = p[test]
    scores = {k: learn(z, p, actual, torch.from_numpy(y).float(), train, test) for k, y in targets.items()}
    scores['sharper'] = centered(menu.clamp_min(2**-24).log(), menu)
    _, index = np.unique(data['match'][test.numpy()], return_inverse=True)
    require(index.max() == 143, 'Incomplete first clicks')
    draws = np.random.default_rng(SEED).multinomial(144, np.full(144, 1/144), size=10000)
    changes = {k: tilt(v, menu) for k, v in scores.items()}
    rms = {k: float((menu*v.square()).sum(1).mean().sqrt()) for k, v in changes.items()}
    cosine = {k: float((menu*v*changes['sharper']).sum(1).mean()) / (rms[k]*rms['sharper'])
              for k, v in changes.items() if k != 'sharper'}
    result = {}
    for choice, selected in actions.items():
        local = {k: v.gather(1, selected[:, None]).numpy().ravel() for k, v in changes.items()}
        local.update(gae_minus_sharper=local['gae']-local['sharper'],
                     two_minus_gae=local['two']-local['gae'], two_minus_one=local['two']-local['one'],
                     two_minus_sharper=local['two']-local['sharper'])
        result[choice] = {k: summarize(index, 50*residual[test.numpy()]*v, draws) for k, v in local.items()}
    return dict(train=len(train), check=len(test), registrations=144, games=len(np.unique(data['game'][test.numpy()])),
                mismatches=int((actions['logged'] != actions['reconstructed']).sum()), diagnostic=result,
                realized_rms=rms, cosine_with_sharper=cosine)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), sort_keys=True, allow_nan=False))
