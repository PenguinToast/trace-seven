"""Calibrate the frozen joint proposal scores using disjoint self-play deals.

Use the first floor(n/2) deal indices for one global temperature per ancestry.
The objective is card-identity Brier, averaged over locations within each
game, then equally over games. Agenda, zone and age never select a model.
The remaining deals estimate calibration on the eight proposed worlds
before search draws any of them. These scores do not measure policy wins.
"""
import argparse
from collections import defaultdict
from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import sys

if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    for key in ('OMP_NUM_THREADS', 'OPENBLAS_NUM_THREADS', 'MKL_NUM_THREADS'):
        os.environ[key] = '1'

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from generative import AGENDA, Generative, batch, check_split, load_data, slices


GRID = np.arange(41) / 40  # uniform to raw, ties prefer the flatter weights
AGENDA_ZONES = {'hq', 'rd', 'remote'}


def split(rows, info):
    # The collector writes each deal only after a win. Keep every decision
    # from both seats together, even if the input order has been shuffled.
    games = info['games']
    ids = [f"{info['seed']}/{i}" for i in range(games)]
    if games < 2 or set(ids) != {row.game for row in rows}:
        raise ValueError('Expected observations from all registered validation deals')
    fit = set(ids[:games // 2])
    return [r for r in rows if r.game in fit], [r for r in rows if r.game not in fit]


def validate(model, info, lane):
    check_split(model['training'], info)
    if (model['validation'] != info or info['teacher_free'] is not (lane == 'scratch')
            or model['training']['reference'] != info['reference']
            or info['inconsistent'] or model['training']['inconsistent']):
        raise ValueError('Wrong ancestry, inconsistent labels or unverified validation set')


@torch.inference_mode()
def scores(net, rows):
    for i in range(0, len(rows), 256):
        chunk = rows[i:i+256]
        # Remove the dealt assignment before batching. Duplicates among
        # independently proposed worlds are legal and retain their mass.
        public = [replace(row, assignments=row.assignments[1:]) for row in chunk]
        logits, _ = net(*batch(public, 'cpu'))
        if not torch.isfinite(logits).all():
            raise ValueError('Nonfinite joint scores')
        yield from zip(chunk, logits.double().numpy(), strict=True)


def weights(logits, beta):
    mass = np.exp((logits - logits.max()) * beta[:, None])
    return mass / mass.sum(1, keepdims=True)


def brier(values, mass):
    # A hand is a multiset. Each entry of this small Gram matrix is the
    # chance that a random copy from each of two worlds has the same ID.
    # This avoids constructing a dense catalog vector for every temperature.
    match = (values[:, None, :, None] == values[None, :, None, :]).mean((2, 3))
    card = 1 + ((mass @ match[1:, 1:]) * mass).sum(1) - 2 * (mass @ match[1:, 0])
    agenda = AGENDA[values].any(1)
    return card, (mass @ agenda[1:] - float(agenda[0])) ** 2


class Means:
    """Pool related decisions before comparing methods on the same deals."""
    def __init__(self):
        self.total = {}
        self.count = defaultdict(int)

    def add(self, game, values):
        self.total[game] = self.total.get(game, 0.) + values
        self.count[game] += 1

    def games(self):
        return np.stack([self.total[g] / self.count[g] for g in sorted(self.total)])


def fit(net, rows):
    objective = Means()
    for row, logits in scores(net, rows):
        mass = weights(logits, GRID)
        for _, indices in slices(row):
            card, _ = brier(row.assignments[:, indices], mass)
            objective.add(row.game, card)
    losses = objective.games().mean(0)
    index = losses.argmin()
    return dict(beta=float(GRID[index]), games=len(objective.total), observations=len(rows),
                card_brier=float(losses[index]))


def paired(metric, third='calibrated'):
    """Approximate paired 95% intervals across independent game means."""
    games = metric.games()
    n = len(games)
    uniform, raw, fitted = games.T
    result = dict(games=n, observations=sum(metric.count.values()), uniform=uniform.mean(),
                  raw=raw.mean())
    result[third] = fitted.mean()
    for key, delta in [('raw_uniform', raw - uniform), (third + '_uniform', fitted - uniform),
                       (third + '_raw', fitted - raw)]:
        mean = delta.mean()
        ci = None
        if n > 1:
            width = 1.96 * delta.std(ddof=1) / np.sqrt(n)
            ci = [mean - width, mean + width]
        result[key] = dict(delta=mean, ci95=ci)
    return result


def evaluate(net, rows, beta):
    metrics = defaultdict(Means)
    for row, logits in scores(net, rows):
        mass = weights(logits, np.array([0., 1., beta]))
        ess = 1 / (mass * mass).sum(1)
        metrics['all', 'ess'].add(row.game, ess)  # once per decision
        for zone, indices in slices(row):
            card, agenda = brier(row.assignments[:, indices], mass)
            zones = [zone]
            if zone in ('ice', 'remote', 'central_root'):
                age = 'new' if row.slots[indices[0], 5] == 0 else 'older'
                zones.append(f'{age}_{zone}')
            for key in ('all', *zones):
                metrics[key, 'card'].add(row.game, card)
                if zone in AGENDA_ZONES:
                    metrics[key, 'agenda'].add(row.game, agenda)
                if key != 'all':
                    metrics[key, 'ess'].add(row.game, ess)
    result = defaultdict(dict)
    for (zone, name), metric in sorted(metrics.items()):
        result[zone][name] = paired(metric)
    return dict(result)


def study(lane, models, worlds):
    source = (models / f'{lane}.json').read_bytes()
    model = json.loads(source)
    rows, info = load_data(worlds / f'{lane}-validation.jsonl')
    validate(model, info, lane)
    calibration, heldout = split(rows, info)
    net = Generative.restore(model).cpu()
    selected = fit(net, calibration)
    report = evaluate(net, heldout, selected['beta'])
    return dict(lane=lane, model_sha256=hashlib.sha256(source).hexdigest(), validation=info,
                fit=selected, heldout=report)


def display(result):
    fit = result['fit']
    print(f"{result['lane']}  fit games={fit['games']}  beta={fit['beta']:.3f}")
    print('zone           metric games     n uniform    raw  calib  calibrated-uniform [95%]   calibrated-raw [95%]')
    for zone, scores in result['heldout'].items():
        for name, m in scores.items():
            def diff(key):
                delta, ci = m[key]['delta'], m[key]['ci95']
                interval = f'[{ci[0]:+.5f},{ci[1]:+.5f}]' if ci else 'n/a'
                return f'{delta:+.5f} {interval}'
            print(f"{zone:15} {name:6} {m['games']:4} {m['observations']:6} "
                  f"{m['uniform']:.5f} {m['raw']:.5f} {m['calibrated']:.5f} "
                  f"{diff('calibrated_uniform')} {diff('calibrated_raw')}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('models', type=Path, nargs='?', default=Path('.neural/search-a'))
    parser.add_argument('--worlds', type=Path, default=Path('.neural/worlds-a'))
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    results = [study(lane, args.models, args.worlds) for lane in ('scratch', 'imitation')]
    if args.json:
        print(json.dumps(results, allow_nan=False))
    else:
        for result in results:
            display(result)


if __name__ == '__main__':
    main()
