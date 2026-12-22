"""Does a four-round training label improve Runner openings over two rounds?

Run long_credit.py from operator game/ with CUDA hidden and one BLAS
thread. Reuse the pinned E1232 fits' inputs and five E1327 scoring draws.
Only the detached action heads are trained. No games or models are saved.
"""
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import draw_adjustment as previous
import fork_race_results as paired
import opening_transfer as query
import opening_value as ordinary
from plan_actions_score import Paired


def credit(game, turn, residual, rounds):
    """Use the first main menu at or beyond t+h, else the actual outcome."""
    require(rounds in (2, 4) and game.ndim == 1 and len(game)
            and game.shape == turn.shape == residual.shape and np.isfinite(residual).all()
            and (np.diff(game) >= 0).all() and ((turn[1:] >= turn[:-1]) | (game[1:] > game[:-1])).all(),
            'Invalid training history')
    # Residual is signed outcome minus current value. Their difference
    # cancels the outcome only if a later main menu exists in this game.
    future = np.zeros(len(game), dtype=bool)
    target = residual.copy()
    starts = np.flatnonzero(np.r_[True, game[1:] != game[:-1]])
    for first, end in zip(starts, np.r_[starts[1:], len(game)], strict=True):
        local = turn[first:end].astype(np.int64)
        at = first + np.searchsorted(local, local + rounds)
        rows = first + np.flatnonzero(at < end)
        future[rows] = True
        target[rows] -= residual[at[at < end]]
    return target, future


def compare(pair, active, wins, two, four):
    """Keep all scheduled games. A tie or a missing opening retains A."""
    require(active.shape == (576,) and active.dtype == bool and active.sum() == 557
            and wins.shape == (5, 576, 2) and np.isin(wins, [0, 1]).all()
            and np.array_equal(wins[:, ~active, 0], wins[:, ~active, 1])
            and two.shape == four.shape == (557,) and np.isfinite([two, four]).all(),
            'Changed held scoring panel')
    all_games = np.ones_like(active)

    def summary(gain):
        # Average the five suffix draws before resampling registrations.
        return dict(net_by_draw=gain.sum(1).astype(int).tolist(),
                    points=pair.estimate(100*gain.mean(0), all_games))

    def choose(preference):
        pick = np.zeros_like(active)
        pick[active] = preference < 0
        gain = pick*(wins[:, :, 1]-wins[:, :, 0])
        return pick, gain, dict(switches=int(pick.sum()), **summary(gain))

    a, first, control = choose(two)
    b, second, longer = choose(four)
    require(control['switches'] == 187 and control['net_by_draw'][0] == 0
            and sum(control['net_by_draw']) == -3, 'Did not reproduce E1240 and E1327')
    delta = second-first
    return dict(two=control, four=longer, changed=int((a != b).sum()),
                four_minus_two=dict(gains=int((delta > 0).sum()), losses=int((delta < 0).sum()),
                                    **summary(delta)))


def study(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data, _, labels, logged, residual = ordinary.dataset(folder)
    train = np.flatnonzero(data['match'] % 3 != 0)
    require(len(train) == 68420 and ((logged >= 0) & (logged < data['n'])).all(),
            'Changed E1236 fit panel')
    z, p = previous.padded(data)
    entries, moves, features, probabilities = query.queries(folder, paired.visible.PINS)
    predictions, fallbacks = [], {}
    for h in (2, 4):
        target, future = credit(data['game'], data['turn'], residual, h)
        if h == 2:
            require(np.array_equal(target, labels['two']), 'Changed E1236 horizon')
        fallbacks[h] = int((~future[train]).sum())
        # Same E1236 seed, order, logged draws and optimizer in both fits.
        head, _ = previous.model(z, p, logged, target, train)
        with torch.inference_mode():
            q = head(features, probabilities).gather(1, moves)
            predictions.append((q[:, 0]-q[:, 1]).numpy())

    index, slot, active, _, scores, _, _ = paired.load(folder, previous.PINS)
    held = index % 3 == 0
    require(entries == list(zip(slot[held & active], index[held & active], strict=True)),
            'Unmatched held proposals')
    pair = Paired(index[held], slot[held])
    result = compare(pair, active[held], scores[..., -1][:, held], *predictions)
    return dict(train=len(train), terminal_fallbacks=fallbacks, held=int(held.sum()),
                eligible=len(entries), **result)


if __name__ == '__main__':
    print(json.dumps(study(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
