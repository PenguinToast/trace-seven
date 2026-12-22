"""E1329. Does learning the distribution of later values help rank openings?

Run from operator game/ with CPU Torch. Keep the split, optimizer and
pre-action features of E1236. Score preferences on both realized moves
in E1326, with all continuation draws grouped by registration.
"""
from copy import deepcopy
from dataclasses import dataclass
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import draw_adjustment as panel

# Signed value changes lie in [-2,2]. Resolve small changes more finely.
SUPPORT = 2*torch.linspace(-1, 1, 33)**3


def encode(y):
    """Linear interpolation between adjacent atoms preserves the mean."""
    require(y.ndim == 1 and torch.isfinite(y).all() and (y.abs() <= 2).all(), 'Bad signed change')
    hi = torch.searchsorted(SUPPORT, y.contiguous()).clamp(1, len(SUPPORT)-1)
    lo = hi-1
    weight = (y-SUPPORT[lo])/(SUPPORT[hi]-SUPPORT[lo])
    bins = torch.zeros(len(y), len(SUPPORT))
    i = torch.arange(len(y))
    bins[i, lo], bins[i, hi] = 1-weight, weight
    require(torch.allclose(bins@SUPPORT, y, rtol=1e-6, atol=1e-7), 'Interpolation shifted the mean')
    return bins


class Forecast(nn.Module):
    def __init__(self, width, counts):
        super().__init__()
        self.option = nn.Linear(width, 32)
        self.context = nn.Linear(width, 32, bias=False)
        self.output = nn.Linear(32, len(SUPPORT))
        with torch.no_grad():
            self.output.weight.zero_()
            self.output.bias.copy_((counts+.5).log())

    def forward(self, features, mean):
        return self.output(torch.tanh(self.option(features-mean)+self.context(mean)))


def train(chosen, mean, labels, fit, *, factory=Forecast):
    """Both losses see the same initialization, minibatches and logged move."""
    target = encode(labels)
    torch.manual_seed(1329)
    direct = factory(chosen.shape[-1], target[fit].sum(0))
    distribution = deepcopy(direct)
    models = (direct, distribution)
    optim = torch.optim.AdamW([p for net in models for p in net.parameters()], lr=.002)
    scale = labels[fit].var().clamp_min(1e-12)
    for _ in range(3):
        for ix in fit[torch.randperm(len(fit))].split(256):
            expected = direct(chosen[ix], mean[ix]).softmax(-1) @ SUPPORT
            logits = distribution(chosen[ix], mean[ix])
            mse = (expected-labels[ix]).square().mean()/scale
            ce = -(target[ix]*logits.log_softmax(-1)).sum(-1).mean()
            optim.zero_grad()
            (mse+ce).backward()
            optim.step()
    return models


def means(z, p):
    return torch.cat([torch.bmm(mass[:, None], rows).squeeze(1)
                      for rows, mass in zip(z.split(512), p.split(512), strict=True)])


@torch.inference_mode()
def conditional(net, z, p, ix, logged, labels, ids):
    # Do action-specific probabilities say more than the menu mixture
    # about the observed change? The logged action is only a scoring key.
    losses = []
    for rows in ix.split(256):
        mass = p[rows]
        prob = net(z[rows], means(z[rows], mass)[:, None]).softmax(-1)
        played = prob[torch.arange(len(rows)), logged[rows]]
        mixture = torch.bmm(mass[:, None], prob).squeeze(1)
        target = encode(labels[rows])
        advantage = ((played.log()-mixture.log())*target).sum(1)
        require(torch.isfinite(advantage).all(), 'Invalid action score')
        losses.append(advantage)
    draws = np.random.default_rng(1329).multinomial(144, np.full(144, 1/144), 10000)
    return panel.ordinary.summarize(ids[ix.numpy()]//3, torch.cat(losses).double().numpy(), draws)


@torch.inference_mode()
def differences(net, z, p, moves):
    """Expected value for A minus B, in probability rather than signed units."""
    a = z[torch.arange(len(z))[:, None], moves]
    dist = net(a, means(z, p)[:, None]).softmax(-1)
    return ((dist[:, 0]-dist[:, 1]).double() @ SUPPORT.double()).numpy()/2


@dataclass
class Study:
    data: dict
    targets: dict
    z: torch.Tensor
    p: torch.Tensor
    logged: torch.Tensor
    fit: torch.Tensor
    check: torch.Tensor
    entries: list
    moves: torch.Tensor
    query: torch.Tensor
    probabilities: torch.Tensor
    pair: panel.Paired
    eligible: np.ndarray
    gaps: np.ndarray

    def selected(self):
        return self.z[torch.arange(len(self.z)), self.logged], means(self.z, self.p)

    def preference(self, net):
        return differences(net, self.query, self.probabilities, self.moves)

    def compare(self, horizon, a, b):
        return panel.score(self.pair, self.eligible, self.gaps[..., 2], self.gaps[..., horizon], a, b)


def prepare(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data, first, targets, logged, residual = panel.ordinary.dataset(folder)
    fit = torch.from_numpy(np.flatnonzero(data['match'] % 3 != 0))
    check = torch.from_numpy(np.flatnonzero((data['match'] % 3 == 0) & first))
    require(len(fit) == 68420 and len(check) == 8983 and ((logged >= 0) & (logged < data['n'])).all(),
            'Changed E1236 panel')
    logged = torch.from_numpy(logged).long()
    z, p = panel.padded(data)
    entries, moves, features, probabilities = panel.query.queries(folder, panel.paired.visible.PINS)
    index, slot, active, _, scores, _, _ = panel.paired.load(folder, panel.PINS)
    held = index % 3 == 0
    pair = panel.Paired(index[held], slot[held])
    require(entries == list(zip(slot[held & active], index[held & active], strict=True)),
            'Unmatched test proposals')
    gaps = scores[:, held, 0]-scores[:, held, 1]
    return Study(data, dict(targets, terminal=residual), z, p, logged, fit, check, entries,
                 moves, features, probabilities, pair, active[held], gaps)


def report(folder):
    study = prepare(folder)
    chosen, mean = study.selected()
    result = {}
    for j, key in enumerate(panel.NAMES):
        labels = torch.from_numpy(study.targets[key]).float()
        nets = train(chosen, mean, labels, study.fit)
        info = [conditional(net, study.z, study.p, study.check, study.logged, labels, study.data['match']) for net in nets]
        estimators = [study.preference(net) for net in nets]
        comparison = study.compare(j, *estimators)
        for k, name in zip(('raw', 'adjusted'), ('mean', 'distribution'), strict=True):
            comparison[name] = comparison.pop(k)
        result[key] = dict(log_gain=info, comparison=comparison)
    return result


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), allow_nan=False, sort_keys=True))
