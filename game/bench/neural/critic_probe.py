"""Compare signed MSE and .81 * 2 * BCEWithLogits(2z, (1+y)/2) offline.

Run from game/ with python -B bench/neural/critic_probe.py. Only the five
SHA-pinned CPU FP32 forecasts in actor_mix_probe are read. E273 has both
seats, E351 only Runner. Keep the ordinary .8 actor and .95 critic clock.

These are per-real-row derivatives at the input of tanh, before reduction
or the common PPO multiplier .25. They omit gradient cancellation, clipping
and optimization. Brier is the existing prediction against the terminal
outcome, not a prediction of the effect of training with another loss.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
from typing import NamedTuple

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_mix_probe import CALIBRATION, HOLDOUT, INPUTS
from paired_credit import histories
from runner_horizon import GAMES, measure, require


SCALE = .81
DRAWS = 2500
SEED = 95


class Rows(NamedTuple):
    value: np.ndarray
    target: np.ndarray
    outcome: np.ndarray
    later: np.ndarray
    voluntary: np.ndarray


def trajectory(values, menus, result):
    """One seat. Match learning.credit's FP32 storage and unrounded recurrence."""
    v, menu = np.asarray(values, dtype=float), np.asarray(menus)
    require(type(result) is int and result in (-1, 1) and v.ndim == 1 and v.size
            and (abs(v) <= 1).all() and menu.shape == v.shape
            and np.isfinite(menu).all() and (menu == np.floor(menu)).all()
            and (menu >= 1).all() and (menu > 1).any(), 'Invalid seat observations')
    active = menu > 1
    y = np.empty_like(v, dtype=np.float32)
    future = result
    for i in reversed(range(len(v))):
        y[i] = future
        if active[i]:
            future = v[i] + .95 * (future-v[i])
    return Rows(v, y, np.full_like(v, result), active.sum()-active.cumsum(), active)


def read_block(root, key):
    require(key in INPUTS, 'Unknown rotation')
    path = root/key
    require(path.is_file() and not path.is_symlink() and path.resolve().is_relative_to(root.resolve()),
            'Expected a local forecast file')
    with path.open('rb') as stream:
        raw = stream.read(16 << 20)
        require(not stream.read(1) and sha256(raw).hexdigest() == INPUTS[key], 'Changed forecasts '+key)
    if key in (CALIBRATION, HOLDOUT):
        data = json.loads(raw)
        proof = data['proof']
        games = data['games']
        require(data['fields'] == ['seat', 'actions', 'value', 'logit_score_squared', 'max_probability']
                and proof['complete'] == proof['games'] == len(games) == GAMES
                and proof['rows'] == sum(len(g['rows']) for g in games)
                and not any(proof[k] for k in ('unsupported', 'mismatched', 'regressions')),
                'Incomplete E273 replay')
        seats = {'corp': [], 'runner': []}
        for game in games:
            histories(game)  # Validate both seats, including singleton forecasts.
            seat, menu, v = np.asarray(game['rows']).T[:3]
            for s, dest in enumerate(seats.values()):
                dest.append(trajectory(v[seat == s], menu[seat == s], 1 if game['win'] == s else -1))
        # Pair by game for resampling. Each seat's targets were formed privately.
        seats['both'] = [join(pair) for pair in zip(*seats.values(), strict=True)]
        return seats
    games = []
    for i, line in enumerate(raw.splitlines()):
        game = json.loads(line)
        require(game['i'] == i, 'Changed E351 game order')
        measure(game)  # Validates archived .95 and .98 returns independently.
        seat, menu = np.asarray(game['events']).T
        rows = trajectory(game['values'], menu[seat == 1], game['result'])
        require(np.array_equal(rows.target, game['control']), 'Different .95 target')
        games.append(rows)
    require(len(games) == GAMES, 'Incomplete E351 rotation')
    return {'runner': games}


def join(games):
    return Rows(*(np.concatenate(xs) for xs in zip(*games, strict=True)))


def derivatives(v, y):
    # sigmoid(2z) = (1+tanh(z))/2. Never invert a saturated forecast.
    d = 2 * (v-y)
    return d * (1-v*v), SCALE * d


def describe(games, draws):
    v, y, result, later, voluntary = join(games)
    a, b = derivatives(v, y)
    old, new = a*a, b*b
    strength = abs(v)
    brier = (v-result)**2 / 4
    u, w = old.sum(), new.sum()
    require(u > 0 and w > 0, 'No usable critic signal')
    sizes = np.array([len(g.value) for g in games])
    offsets = sizes.cumsum()-sizes
    before, after = (np.add.reduceat(x, offsets) for x in (old, new))
    denom = before[draws].sum(1)
    require((denom > 0).all(), 'Undefined paired interval')
    boot = np.sqrt(after[draws].sum(1)/denom)

    def group(mask):
        n = int(mask.sum())
        if not n:
            return dict(rows=0)
        x, z = old[mask].sum(), new[mask].sum()
        return dict(rows=n, brier=float(brier[mask].mean()),
                    mse_rms=float(np.sqrt(x/n)), bce_rms=float(np.sqrt(z/n)),
                    rms_ratio=float(np.sqrt(z/x)) if x else None,
                    mse_energy_share=float(x/u), bce_energy_share=float(z/w))

    return dict(games=len(games), **group(np.ones_like(voluntary)),
                rms_ratio95=np.percentile(boot, [2.5, 97.5]).tolist(),
                equal_game_rms_ratio=float(np.sqrt((after/sizes).mean()/(before/sizes).mean())),
                equal_game_brier=float((np.add.reduceat(brier, offsets)/sizes).mean()),
                matching_scale=float(SCALE*np.sqrt(u/w)), cosine=float((a*b).sum()/np.sqrt(u*w)),
                voluntary=group(voluntary), forced=group(~voluntary),
                by_abs_value={'[0,.2)': group(strength < .2),
                              '[.2,.5)': group((strength >= .2) & (strength < .5)),
                              '[.5,.8)': group((strength >= .5) & (strength < .8)),
                              '[.8,1]': group(strength >= .8)},
                confident_wrong=group((strength >= .8) & (v*result < 0)),
                by_later_choices={'0-19': group(later < 20),
                                  '20-79': group((later >= 20) & (later < 80)),
                                  '80+': group(later >= 80)})


def report(root):
    rng = np.random.default_rng(SEED)
    blocks = {}
    for key in INPUTS:
        draws = rng.integers(GAMES, size=(DRAWS, GAMES))
        blocks[key] = {side: describe(games, draws) for side, games in read_block(root, key).items()}
    return dict(inputs=INPUTS, scale=SCALE, critic_lambda=.95, actor_lambda=.8, blocks=blocks,
                seed=SEED, draws=DRAWS, note='All real rows including forced. Paired game bootstrap '
                'within each fixed rotation at fixed scale. E351 contains Runner only.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    print(json.dumps(report(parser.parse_args().root), allow_nan=False, indent=2))
