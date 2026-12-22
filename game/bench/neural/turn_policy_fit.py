"""E1458. Does learning later Runner choices improve two-round action selection?

Use from the operator game directory with CUDA hidden and one CPU thread.
Fit only on ordinary E1232 play. Evaluate on recorded E1238 alternatives,
E1264 and E1323–24. No new games or model publication.
"""
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_policy_targets as source
from turn_policy_targets import N, VOCAB, menu, require


SEEDS = (1458, 2458, 3458)
ARMS = ('control', 'observed', 'expected', 'corrected', 'shuffled')


class Forecast(menu.Context):
    """Two-round signed value change and a separate prediction for each turn."""
    def __init__(self, counts):
        super().__init__(192+menu.WIDTH, counts)
        self.plays = nn.Linear(32, 2*len(VOCAB))
        nn.init.zeros_(self.plays.weight)
        nn.init.zeros_(self.plays.bias)

    def forward(self, x, mean):
        hidden = self.hidden(x, mean)
        return self.output(hidden), self.plays(hidden).unflatten(-1, (2, len(VOCAB)))


def labels(t, fit, arm, seed):
    key = 'corrected' if arm in ('control', 'shuffled') else arm
    # Keep absolute targets, output centering and loss denominator comparable.
    actual = torch.from_numpy(t['observed'][fit]).float()
    offset = actual.mean(0)
    scale = (actual-offset).square().mean((0, 2)).sqrt().clamp_min(.1)[:, None]
    y = torch.from_numpy(t[key][fit]).float()
    if arm == 'shuffled':
        y = y[torch.randperm(len(y), generator=torch.Generator().manual_seed(seed+1))]
    return (y-offset)/scale, scale


def train(t, q, fit, held, arm, seed):
    """Use a fixed target, candidate set and batch order for each seed."""
    require(arm in ARMS, 'Unknown prediction arm')
    torch.manual_seed(seed)
    bins = menu.atoms.encode(t['two'][fit])
    auxiliary, scale = labels(t, fit, arm, seed)
    net = Forecast(bins.sum(0))
    optimizer = torch.optim.AdamW(net.parameters(), lr=.002)
    order = torch.Generator().manual_seed(seed+2)
    for _ in range(3):
        for pos in torch.randperm(len(fit), generator=order).split(256):
            rows = fit[pos.numpy()]
            logits, counts = net(t['x'][rows], t['mean'][rows])
            loss = -(bins[pos]*logits.log_softmax(-1)).sum(-1).mean()
            if arm != 'control':
                loss = loss + (counts-auxiliary[pos]).square().mean()
            optimizer.zero_grad(set_to_none=True)
            loss.backward()
            optimizer.step()
    with torch.no_grad():
        logits, counts = net(q['x'][held], q['mean'][held])
        value = logits.softmax(-1).double() @ menu.atoms.SUPPORT.double()
        gap = (value[:, 0]-value[:, 1])/2
        following = (counts[:, 0]-counts[:, 1])*scale
        require(torch.isfinite(gap).all() and torch.isfinite(following).all(), 'Nonfinite forecasts')
        return gap.numpy(), following.double().numpy()


def summarize(index, registrations, wins, changes, kind, predictions):
    """One resampling unit contains all learners, continuations and seeds."""
    require(len(registrations) and np.isin(index, registrations).all()
            and np.array_equal(np.unique(registrations), registrations)
            and wins.shape == (5, len(index)) and np.isin(wins, (-1, 0, 1)).all()
            and changes.shape == (5, len(index), 2, len(VOCAB))
            and kind.shape == (len(index), 2) and np.isin(kind, VOCAB).all(),
            'Different scoring panel')
    n = len(registrations)
    groups = np.searchsorted(registrations, index)
    sizes = np.bincount(groups, minlength=n)
    require(sizes.max() <= 4, 'Repeated checkpoint')
    draws = np.random.default_rng(1458).multinomial(n, np.full(n, 1/n), 10000)

    def estimate(x, all_games):
        totals = np.bincount(groups, weights=x, minlength=n)
        count = np.full(n, 4) if all_games else sizes
        ci = np.quantile((draws@totals)/(draws@count), [.025, .975])
        return [float(totals.sum()/count.sum()), *ci.tolist()]

    # Ties and absent proposals keep A. A minus B is the recorded win gap.
    def played(gap):
        return -100.*(gap < 0)*wins.mean(0)

    other = (kind[..., None] != VOCAB).all(1)
    scores, losses, arms = {}, {}, {}
    for name in ARMS:
        values, counts = map(np.stack, zip(*predictions[name], strict=True))
        require(values.shape == (len(SEEDS), len(index))
                and counts.shape == (len(SEEDS), *changes.shape[1:]), 'Missing forecasts')
        gap = values.mean(0)
        scores[name] = played(gap)
        error = ((changes-counts.mean(0))**2).mean(0)
        losses[name] = np.column_stack((error.sum(-1), (error*other[:, None]).sum(-1)))
        arms[name] = dict(switches=int((gap < 0).sum()), vs_favorite=estimate(scores[name], True),
                          seed_pp=(played(values).sum(1)/(4*n)).tolist(),
                          net_by_draw=(-(wins[:, gap < 0].sum(1))).astype(int).tolist())

    def contrast(a, b):
        delta = scores[a]-scores[b]
        error_gain = losses[b]-losses[a]
        return dict(wins_pp=estimate(delta, True),
                    counts_gain=[estimate(x, False) for x in error_gain.T])

    comparisons = {a+'_minus_'+b: contrast(a, b) for a, b in (
        ('corrected', 'control'), ('observed', 'control'), ('expected', 'control'),
        ('corrected', 'observed'), ('expected', 'observed'), ('corrected', 'shuffled'))}
    return dict(games=4*n, eligible=len(index), arms=arms, comparisons=comparisons)


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data, layout, mismatch = source.training(folder)
    query = source.paired(folder, layout)
    ids = query['ids']
    results = []
    for fold in range(3):
        registrations = np.arange(fold, N, 3)
        fit = np.flatnonzero(data['match']%3 != fold)
        held = np.flatnonzero(ids%N%3 == fold)
        index = ids[held]%N
        require(len(fit) == (68420, 67957, 67255)[fold] and len(held) == (557, 553, 565)[fold]
                and not np.isin(data['match'][fit], registrations).any(), 'Unexpected split')
        predictions = {k: [] for k in ARMS}
        for seed in SEEDS:
            for arm in ARMS:
                predictions[arm].append(train(data, query, fit, held, arm, seed))
            print('Verified finite forecasts', fold, seed, file=sys.stderr, flush=True)
        results.append(summarize(index, registrations, query['wins'][:, held], query['changes'][:, held],
                                 query['kind'][held], predictions))
    return dict(mismatch=mismatch, seeds=SEEDS, folds=results)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
