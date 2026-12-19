"""Screen Runner actor credit on authenticated E273 and E351 recordings.

Run python -B bench/neural/response_clock.py from game/ with one BLAS
thread. The only input from the other seat is voluntary decision timing.
Use it for training diagnostics only. Neither alternative changes rewards.
"""
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_mix_probe import CALIBRATION, HOLDOUT, INPUTS
from critic_probe import read_block
from runner_horizon import GAMES, require


ORDINARY = (.8, .8)
RESPONSE = (.9, .6)
HORIZON = 16


def streaks(events, seat):
    """Count later own voluntary decisions before the next voluntary reply or end."""
    rows = np.asarray(events)
    require(seat in (0, 1) and rows.ndim == 2 and rows.shape[1] == 2
            and np.isin(rows[:, 0], (0, 1)).all() and np.isfinite(rows).all()
            and (rows[:, 1] >= 1).all() and (rows[:, 1] == np.floor(rows[:, 1])).all(),
            'Invalid chronological menus')
    voluntary = rows[rows[:, 1] > 1, 0]
    positions = np.flatnonzero(voluntary == seat)
    require(positions.size > 0, 'No voluntary choices')
    ends = np.flatnonzero(np.r_[np.diff(positions) > 1, True])
    last = np.repeat(ends, np.diff(np.r_[-1, ends]))
    return last - np.arange(len(positions)), positions[last] + 1 < len(voluntary)


@dataclass
class Game:
    values: np.ndarray
    result: int
    weights: np.ndarray
    gap: np.ndarray
    replied: np.ndarray


def load(root, key):
    # Validate the games, both E351 return series and all input fingerprints.
    checked = read_block(root, key)
    raw = (root/key).read_bytes()
    require(sha256(raw).hexdigest() == INPUTS[key], 'Changed menus or forecasts')
    scored = key in (CALIBRATION, HOLDOUT)
    events = ([np.asarray(g['rows']) for g in json.loads(raw)['games']] if scored
              else [np.asarray(json.loads(line)['events']) for line in raw.splitlines()])
    by_seat = {}
    for seat, name in enumerate(('corp', 'runner')):
        if name not in checked:
            continue
        games = []
        for record, rows in zip(checked[name], events, strict=True):
            gap, replied = streaks(rows[:, :2], seat)
            v = record.value[record.voluntary]
            weights = (rows[(rows[:, 0] == seat) & (rows[:, 1] > 1), 3]
                       if scored else np.ones_like(v))
            require(v.size == gap.size == weights.size, 'Changed seat or menu alignment')
            games.append(Game(v, int(record.outcome[0]), weights, gap, replied))
        by_seat[name] = games
    return by_seat


def actor(game, rates, gain=1.):
    """Undiscounted voluntary GAE. No bootstrap crosses the end of a game."""
    same, reply = rates
    v = game.values
    require(v.size == game.gap.size > 0 and game.result in (-1, 1)
            and 0 <= same <= 1 and 0 <= reply <= 1 and 0 < gain <= 2, 'Invalid actor clock')
    steps = np.where(game.gap, same, reply)
    out = np.empty_like(v, dtype=float)
    out[-1] = game.result - v[-1]
    for i in reversed(range(len(v)-1)):
        out[i] = v[i+1] - v[i] + steps[i] * out[i+1]
    return (out * gain).astype(np.float32)


def truncated(game, rates, length=HORIZON):
    """Use exactly length future own-seat TD differences. No terminal term."""
    require(type(length) is int and length > 0, 'Invalid screening horizon')
    n = len(game.values) - length
    if n <= 0:
        return np.empty(0)
    delta = np.diff(game.values)
    steps = np.where(game.gap, *rates)
    a = delta[length-1:].copy()
    for j in reversed(range(length-1)):
        a = delta[j:j+n] + steps[j:j+n] * a
    return a


def vectors(games, rates, gain=1.):
    return np.concatenate([actor(g, rates, gain) for g in games]).astype(float)


def calibrate(games):
    """Fit on E273 rotation 0 Runner only. Match RMS before scaling both arms."""
    w = np.concatenate([g.weights for g in games])

    def energy(rates):
        return float(w @ vectors(games, rates)**2)

    base = energy(ORDINARY)
    target = energy(RESPONSE)
    lo, hi = .8, .9
    require(0 < base < target < energy((hi, hi)), 'No matching decay in calibration bracket')
    for _ in range(18):
        mid = (lo + hi) / 2
        if energy((mid, mid)) < target:
            lo = mid
        else:
            hi = mid
    fixed = round((lo + hi) / 2, 3)
    gain = round((base / target)**.5, 3)
    arms = dict(ordinary=ORDINARY, fixed=(fixed, fixed), response=RESPONSE)
    # For an offline diagnostic only, regress the remaining signed result
    # on each truncated trace through the origin, using the same prompt weights.
    w = np.concatenate([g.weights[:-HORIZON] for g in games])
    residual = np.concatenate([g.result - g.values[:-HORIZON] for g in games])
    slopes = {}
    for name, rates in arms.items():
        a = np.concatenate([truncated(g, rates) for g in games])
        require(w @ a**2 > 0, 'No truncated signal')
        slopes[name] = float((w*a) @ residual / (w @ a**2))
    # A pure value difference at the cutoff sees the latest evidence.
    # It can score well even if intervening events are unrelated to the action.
    end = np.concatenate([g.values[HORIZON:] - g.values[:-HORIZON] for g in games])
    require(w @ end**2 > 0, 'No endpoint signal')
    return dict(rates=arms, gain=gain, horizon=HORIZON, slopes=slopes,
                endpoint_slope=float((w*end) @ residual / (w @ end**2)))


def ratio(game, numerator, denominator, draws):
    """Paired whole-game resampling with prompt weighting within games."""
    a, b = [np.bincount(game, weights=x, minlength=len(draws[0])) for x in (numerator, denominator)]
    sample = b[draws].sum(1)
    require((sample > 0).all(), 'No sampled mass')
    return dict(mean=float(a.sum()/b.sum()), paired95=np.quantile(a[draws].sum(1)/sample, [.025, .975]).tolist())


def describe(games, fit, runner, draws):
    require(len(games) == GAMES, 'Incomplete recording')
    sizes = np.array([len(g.values) for g in games])
    ids = np.repeat(np.arange(GAMES), sizes)
    w = np.concatenate([g.weights for g in games])
    gap = np.concatenate([g.gap for g in games])
    reply = np.concatenate([g.replied for g in games])
    ordinary = ORDINARY[0]**gap
    stats = dict(choices=len(w), five_or_more=ratio(ids, w*(gap >= 5), w, draws),
                 boundary=ratio(ids, w*ordinary, w, draws),
                 reply_only=ratio(ids, w*reply*ordinary, w*reply, draws))
    if not runner:
        return stats
    baseline = vectors(games, ORDINARY)
    mass = w @ baseline**2
    effects, loss = {}, {}
    risk = np.repeat(np.arange(GAMES), np.maximum(0, sizes - HORIZON))
    eligible = np.concatenate([g.weights[:-HORIZON] for g in games])
    residual = np.concatenate([g.result - g.values[:-HORIZON] for g in games])
    for name, rates in fit['rates'].items():
        gain = 1. if name == 'ordinary' else fit['gain']
        raw = vectors(games, rates)
        scaled = vectors(games, rates, gain)
        a = np.concatenate([truncated(g, rates) for g in games])
        loss[name] = (residual - fit['slopes'][name] * a)**2
        effects[name] = dict(raw_rms=float(np.sqrt((w @ raw**2)/mass)),
                             scaled_rms=float(np.sqrt((w @ scaled**2)/mass)),
                             sign_change=float((w @ (baseline*scaled < 0))/w.sum()),
                             boundary=float((w @ rates[0]**gap)/w.sum()),
                             truncated_mse=float((eligible @ loss[name])/eligible.sum()))
    contrasts = {a+'_minus_'+b: ratio(risk, eligible*(loss[a]-loss[b]), eligible, draws)
                 for a, b in (('fixed', 'ordinary'), ('response', 'ordinary'), ('response', 'fixed'))}
    end = np.concatenate([g.values[HORIZON:] - g.values[:-HORIZON] for g in games])
    endpoint = float(eligible @ (residual - fit['endpoint_slope']*end)**2 / eligible.sum())
    return dict(stats, eligible=len(risk), effects=effects, contrasts=contrasts, endpoint_mse=endpoint)


def report(root):
    calibration = load(root, CALIBRATION)
    fit = calibrate(calibration['runner'])
    draws = np.random.default_rng(511).integers(GAMES, size=(2500, GAMES))
    results = {}
    for key in INPUTS:
        seats = calibration if key == CALIBRATION else load(root, key)
        results[key] = dict(weight='logit_score_squared' if key in (CALIBRATION, HOLDOUT) else 'uniform',
                            **{k: describe(games, fit, k == 'runner', draws) for k, games in seats.items()})
    return dict(fit_source=CALIBRATION, fit=fit, results=results)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), allow_nan=False, indent=2))
