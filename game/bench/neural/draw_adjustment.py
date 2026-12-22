"""E1327. Subtract estimated future draw noise from first-click learning.

Use CPU Python with CUDA hidden from operator game/. Recreate the four
pinned E1232 files with plan_features.py. The prediction inputs stop at
the current menu. Only the training label uses later actions.
"""
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_race_results as paired
import opening_transfer as query
import opening_value as ordinary
from plan_actions_score import Paired

PINS = (
    'ecc8cd04efadc158b21e87618c26649f9386bbe729ad9bdc9f976f2cedf57e3e',
    '9e7490ad81a64500744df1145275bd371580aa2fc8a0abcb80599dc9bab13a72',
    '6f2f5fec7cd6064f57815b6667084fae3c4f266e4baba1b6434943ece4f698a8',
    'f55b9daa437f829131039485b45b1fac85d51b9ca108e65748da4dbdb9966457',
    '72bd70397023cdacf3a859c463959af39c3ef5d6668e1d0db6c6ad025202f8fa',
    '1a0474ffd1a60b8c852b0818f448f856078f28785ea3bcd1cfdfdc35ca765229',
    '492b3d9f7edfc8295f614195d3d1725dc77691e98fec4ee62db0c78aae046ae3',
    'd6cd30b5ef014604bffec1a92be1b4a0c4a7a7731255e17ecb88e62f046d99b7',
)
NAMES = ('one', 'two', 'terminal')


def controls(game, turn, increment):
    """Predictable windows. Each row is a voluntary Runner main menu.

    For the two-turn target, a later choice now has two rounds left to
    predict. A choice next round has one. The target menu itself and
    the opening action never enter its correction.
    """
    game, turn = np.asarray(game), np.asarray(turn)
    require(game.ndim == 1 and len(game) and turn.shape == game.shape
            and np.all(np.diff(game) >= 0) and np.all((np.diff(turn) >= 0) | (np.diff(game) > 0))
            and increment.shape == (len(game), 3) and np.isfinite(increment).all(),
            'Unordered or incomplete control stream')
    result = np.zeros_like(increment, dtype=np.float64)
    tail = np.zeros(3)
    later = 0.
    for j in reversed(range(len(game))):
        if j+1 == len(game) or game[j+1] != game[j]:
            tail[:] = 0.
            later = 0.
        elif turn[j+1] != turn[j]:
            later = tail[0] if turn[j+1] == turn[j]+1 else 0.
            tail[:2] = 0.
        result[j] = tail
        result[j, 1] += later
        tail += increment[j]
    return result


def folds(match):
    """Keep all learners and turns of one registration on the same side."""
    fold = np.asarray(match) % 3
    for target in (1, 2, 0):
        train = (fold != 0) & (fold != target)
        test = fold == target
        require(train.any() and test.any() and not (train & test).any(), 'Invalid fit split')
        yield np.flatnonzero(train), np.flatnonzero(test)


def center(scores, mass, selected):
    """Use the 24-bit reconstructed draw even if GPU arithmetic chose differently."""
    require(scores.ndim == 2 and scores.shape == mass.shape and len(scores) == len(selected)
            and np.isfinite(scores).all() and (mass >= 0).all()
            and np.array_equal(mass.sum(1), np.ones(len(mass)))
            and ((selected >= 0) & (selected < scores.shape[1])).all(), 'Unnormalized draw')
    rows = np.arange(len(scores))
    require((mass[rows, selected] > 0).all(), 'Empty draw bin')
    return scores[rows, selected] - (mass*scores).sum(1)


def padded(data):
    n = data['n']
    active = torch.arange(int(n.max())) < torch.from_numpy(n[:, None])
    z = torch.zeros(*active.shape, 192)
    z[active] = torch.from_numpy(data['z']).float()
    p = torch.zeros(active.shape)
    p[active] = torch.from_numpy(data['p'])
    return z, p


def model(z, p, logged, label, train):
    y = torch.from_numpy(label).float()
    ix = torch.from_numpy(train)
    head = ordinary.fit(z, p, torch.from_numpy(logged).long(), y, ix)
    return head.eval(), y[ix].std().clamp_min(1e-6).item()


def generate(data, z, p, labels):
    draws = data['chosen']
    step = np.full(labels.shape, np.nan, dtype=np.float64)
    for train, held in folds(data['match']):
        for k in range(3):
            head, scale = model(z, p, draws, labels[:, k], train)
            with torch.inference_mode():
                for ix in torch.from_numpy(held).split(256):
                    scores = head(z[ix], p[ix]).double().numpy()*scale
                    step[ix.numpy(), k] = center(scores, p[ix].double().numpy(), draws[ix.numpy()])
    return controls(data['game'], data['turn'], step)


def reduction(ids, y, correction):
    """Raw second moments, paired by registration including the four policies."""
    raw, adjusted = y*y, (y-correction)**2
    keys, group = np.unique(ids, return_inverse=True)
    require(np.array_equal(keys, np.arange(0, 430, 3)), 'Missing held group')
    multiplicity = np.random.default_rng(1327).multinomial(144, np.full(144, 1/144), 10000)
    count = multiplicity @ np.bincount(group)

    def boot(rows):
        return (multiplicity @ np.bincount(group, weights=rows))/count

    def summary(point, draws):
        require(np.isfinite(draws).all(), 'Unstable denominator')
        return [float(point), *np.quantile(draws, [.025, .975]).tolist()]

    return dict(raw=float(raw.mean()), adjusted=float(adjusted.mean()),
                reduction=summary(1-adjusted.sum()/raw.sum(), 1-boot(adjusted)/boot(raw)),
                removed=summary(correction.mean(), boot(correction)),
                cross=float(np.mean(y*correction)), energy=float(np.mean(correction**2)), affected=int(np.count_nonzero(correction)))


def score(pair, eligible, wins, gaps, raw, adjusted):
    require(raw.shape == adjusted.shape == (int(eligible.sum()),)
            and wins.shape == gaps.shape == (5, 576) and np.isfinite([raw, adjusted]).all(),
            'Invalid matched scoring')
    outcomes, losses, estimates = [], [], {}
    all_games = np.ones_like(eligible)
    for key, preference in (('raw', raw), ('adjusted', adjusted)):
        predicted = np.zeros(len(eligible))
        predicted[eligible] = preference
        pick = predicted < 0
        gain = -pick.astype(float)*wins
        error = ((gaps-predicted)**2).mean(0)
        estimates[key] = dict(switches=int(pick.sum()), net=gain.sum(1).astype(int).tolist(),
                              win_points=pair.estimate(100*gain.mean(0), all_games),
                              mse=pair.estimate(error, eligible))
        outcomes.append(gain)
        losses.append(error)
    return dict(**estimates, disagree=int(((raw < 0) != (adjusted < 0)).sum()),
                win_change=pair.estimate(100*(outcomes[1]-outcomes[0]).mean(0), all_games),
                mse_reduction=pair.estimate(losses[0]-losses[1], eligible))


def study(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data, first, targets, logged, residual = ordinary.dataset(folder)
    labels = np.column_stack([targets['one'], targets['two'], residual]).astype(np.float64)
    z, p = padded(data)
    train = np.flatnonzero(data['match'] % 3 != 0)
    test = (data['match'] % 3 == 0) & first
    require(len(train) == 68420 and test.sum() == 8983 and ((logged >= 0) & (logged < data['n'])).all(),
            'Changed E1236 training panel')
    correction = generate(data, z, p, labels)
    entries, moves, features, probabilities = query.queries(folder, paired.visible.PINS)
    index, slot, active, _, scores, _, _ = paired.load(folder, PINS)
    held = index % 3 == 0
    pair = Paired(index[held], slot[held])
    require(entries == list(zip(slot[held & active], index[held & active], strict=True)),
            'Unmatched test proposals')
    gaps = scores[:, held, 0]-scores[:, held, 1]
    result = {}
    for j, key in enumerate(NAMES):
        y, control = labels[:, j], correction[:, j]
        forecasts = []
        for label in (y, y-control):
            head, scale = model(z, p, logged, label, train)
            with torch.inference_mode():
                q = head(features, probabilities).gather(1, moves)
                # Signed returns to win-probability units.
                forecasts.append((q[:, 0]-q[:, 1]).double().numpy()*(scale/2))
        comparison = score(pair, active[held], gaps[..., 2], gaps[..., j], *forecasts)
        if j < 2:
            raw = comparison['raw']
            require((raw['switches'], raw['net'][0]) == ((118, -3), (187, 0))[j],
                    'Failed to reproduce the E1240 choice')
        result[key] = dict(held=reduction(data['match'][test], y[test], control[test]),
                           choice=comparison)
    return dict(roots=int(test.sum()), train=len(train), scoring=int(held.sum()),
                mismatches=int((data['chosen'][test] != logged[test]).sum()), results=result)


if __name__ == '__main__':
    print(json.dumps(study(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
