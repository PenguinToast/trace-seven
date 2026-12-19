"""Screen a 5% terminal-outcome component in the Runner's .8 actor advantage.

From game/ run python -B bench/neural/actor_mix_probe.py. No simulator,
training, PyTorch or model loading. Use the exact local CPU FP32 forecasts
from paired_forecast.py (E273) and runner_horizon.py (E351).

Calibrate once on E273 rotation 0, then freeze the gain. E273 weights
each voluntary prompt by ||d log pi(a) / d logits||^2. E351 lacks those
scores so it measures raw advantage RMS. Neither accounts for within-game
gradient cancellation, PPO clipping, optimizer effects or changes in play.
Intervals resample games at fixed gain, conditional on each recorded policy.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paired_credit import advantage, histories
from runner_horizon import GAMES, measure, require


CALIBRATION = 'paired-e273/0000.json'
HOLDOUT = 'paired-e273/0001.json'
INPUTS = {
    CALIBRATION: '16c644204130a2e7a88c1611506406d2f001a383667dd1d3c8f80a2707a90d41',
    HOLDOUT: '607982b4855c5a368daaf9d8232cfcb07e143ff91735a93724742729c9f367eb',
    'runner-e351/0.jsonl': '5f36280206b1d51e3e9b25bf501dc3271b4c82c4b867a328f3d2ab2ab19bca4a',
    'runner-e351/8.jsonl': '180de7fb321527b7ca3dd7cf20e0c9298336bee014be550bc231493d9608e38e',
    'runner-e351/15.jsonl': 'c03f175f86bac9591bed004b8758440ce9a8c12d2c75285dbadfd714a026912c',
}
MASS = .05
BOOTSTRAPS = 2500
SEED = 88


def rows(raw, scored):
    if scored:
        data = json.loads(raw)
        require(data['fields'] == ['seat', 'actions', 'value', 'logit_score_squared', 'max_probability']
                and data['proof']['complete'] == GAMES, 'Wrong E273 fields or completion')
        for game in data['games']:
            runner = histories(game)[1]
            yield runner.own, runner.result, runner.norm
    else:
        for i, line in enumerate(raw.splitlines()):
            game = json.loads(line)
            require(game['i'] == i, 'Changed E351 game order')
            measure(game)  # Checks recorded .95 / .98 targets and the voluntary clock.
            seat, choices = np.asarray(game['events']).T
            v = np.asarray(game['values'])[choices[seat == 1] > 1]
            yield v, game['result'], np.ones_like(v)


@dataclass
class Sample:
    old: np.ndarray
    terminal: np.ndarray
    weight: np.ndarray
    later: np.ndarray
    game: np.ndarray
    sizes: np.ndarray

    def mix(self, mass, gain):
        require(0 <= mass <= 1 and 0 < gain <= 2, 'Invalid scale or outcome fraction')
        # Match FP32 storage at ordinary credit and at final staging.
        a = gain * ((1-mass) * self.old + mass * self.terminal)
        return a.astype(np.float32).astype(float)

    def energy(self, advantage):
        return self.weight * advantage**2

    def calibrate(self):
        before = self.energy(self.old).sum()
        after = self.energy(self.mix(MASS, 1.)).sum()
        require(before > 0 and after > 0, 'No usable calibration signal')
        return round(float(np.sqrt(before / after)), 3)


def sample(games):
    old, outcome, weights, later = [], [], [], []
    for v, z, w in games:
        require(v.ndim == 1 and v.size > 0 and v.shape == w.shape and z in (-1, 1)
                and (abs(v) <= 1).all() and ((0 <= w) & (w <= 2.000001)).all(), 'Invalid Runner rows')
        old.append(advantage(v, z).astype(np.float32))
        outcome.append(z-v)
        weights.append(w)
        later.append(np.arange(v.size)[::-1])
    sizes = np.array(list(map(len, old)))
    require(len(sizes) >= 2, 'Insufficient games')
    return Sample(np.concatenate(old).astype(float), np.concatenate(outcome),
                  np.concatenate(weights), np.concatenate(later),
                  np.repeat(np.arange(len(sizes)), sizes), sizes)


def describe(x, gain):
    a, b = x.old, x.mix(MASS, gain)
    before, after = x.energy(a), x.energy(b)
    require(before.sum() > 0 and after.sum() > 0, 'No usable actor signal')
    flip = a*b < 0
    # Aggregate prompts within each game before resampling paired observations.
    def totals(arr):
        return np.bincount(x.game, weights=arr)
    u, v, f = map(totals, (before, after, flip))
    n = len(u)
    boot = np.random.default_rng(SEED).integers(n, size=(BOOTSTRAPS, n))
    def interval(ratios):
        require(np.isfinite(ratios).all(), 'Undefined bootstrap ratio')
        return np.percentile(ratios, [2.5, 97.5]).tolist()
    def share(mask):
        return dict(choices=int(mask.sum()), flips=int(flip[mask].sum()),
                    before_fraction=float(before[mask].sum()/u.sum()),
                    after_fraction=float(after[mask].sum()/v.sum()))
    def sensitivity(mass, scale):
        m = x.mix(mass, scale)
        energy = x.energy(m).sum()
        return dict(mass=mass, gain=scale, rms_ratio=float(np.sqrt(energy/u.sum())),
                    sign_change=float(np.mean(a*m < 0)))
    last = x.sizes.argsort(kind='stable')[-((n+3)//4):]
    return dict(games=n, choices=len(a), rms_before=float(np.sqrt(u.sum()/len(a))),
                rms_ratio95=interval(np.sqrt(v[boot].sum(1)/u[boot].sum(1))),
                sign_change95=interval(f[boot].sum(1)/x.sizes[boot].sum(1)),
                cosine=float((x.weight*a*b).sum()/np.sqrt(u.sum()*v.sum())),
                already_zero=int((a == 0).sum()), flipped=share(flip),
                longest_quarter=share(np.isin(x.game, last)),
                by_later_choices={'0-19': share(x.later < 20),
                                  '20-79': share((x.later >= 20) & (x.later < 80)),
                                  '80+': share(x.later >= 80)},
                **sensitivity(MASS, gain),
                sensitivity=[sensitivity(m, scale) for m, scale in
                             ((.025, gain), (MASS, 1.), (.10, gain), (1., 1.))])


def report(root):
    blocks = {}
    def read(key):
        raw = (root/key).read_bytes()
        require(sha256(raw).hexdigest() == INPUTS[key], 'Changed forecasts '+key)
        data = sample(rows(raw, key in (CALIBRATION, HOLDOUT)))
        require(len(data.sizes) == GAMES, 'Incomplete rotation '+key)
        return data

    calibration = read(CALIBRATION)
    gain = calibration.calibrate()
    require(gain == .905, 'Unexpected Runner gain')
    for key in INPUTS:
        scored = key in (CALIBRATION, HOLDOUT)
        data = calibration if key == CALIBRATION else read(key)
        blocks[key] = dict(measure='logit_score' if scored else 'advantage', **describe(data, gain))
    return dict(inputs=INPUTS, fit=CALIBRATION, holdout=HOLDOUT, gain=gain,
                mass=MASS, draws=BOOTSTRAPS, seed=SEED, runner=blocks)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    print(json.dumps(report(parser.parse_args().root), allow_nan=False, indent=2))
