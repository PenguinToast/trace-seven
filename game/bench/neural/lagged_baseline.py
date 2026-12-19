"""E564. A causal, same-seat control variate for ordinary .8 actor credit.

From game/ run python -B bench/neural/lagged_baseline.py with one BLAS thread.
This CPU diagnostic only reads pinned data. The fixed .25 correction uses the
previous voluntary forecast from this seat and never moves a bootstrap.
For any pre-action history h the change c(h) is constant over the menu, so
sum_a pi(a|h) c(h) grad log pi(a|h) = c(h) grad sum_a pi(a|h) = 0.
This is an on-policy score identity, before rounding, clipping or optimization.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_mix_probe import CALIBRATION, HOLDOUT, INPUTS
from dual_report import require
from paired_credit import advantage, histories
from phase_signal import ORDERED, SIDES, SOURCES, load
import readout_direction as direction


GAIN = .25
SEED = 564
DRAWS = 2500


def correction(v):
    """Only earlier or current pre-action estimates. Reset on a new seat or game."""
    v = np.asarray(v, dtype=float)
    require(v.ndim == 1 and len(v) and (abs(v) <= 1).all(), 'Invalid voluntary forecasts')
    return GAIN*np.diff(v, prepend=v[0])


def terms(v, result, squared_norm):
    """Return counts, per-prompt score energies and both complete credit vectors."""
    delta = correction(v)
    require(result in (-1, 1) and squared_norm.shape == delta.shape
            and np.isfinite(squared_norm).all() and (squared_norm >= 0).all(), 'Invalid outcome or gradient')
    old = advantage(v, result).astype(np.float32).astype(float)
    arms = np.stack((old, (old+delta).astype(np.float32))).astype(float)
    return np.array([len(v), (arms[0]*arms[1] < 0).sum(), *((arms**2) @ squared_norm)]), arms


def sibling_game(rows, seat):
    """One E510/E516 game. Full logits were not retained, only chosen probabilities."""
    active = rows[(rows[:, 1] == seat) & (rows[:, 2] > 1)]
    require(len(active) and (active[:, 4] == active[0, 4]).all()
            and ((active[:, 6] >= 0) & (active[:, 6] <= 1)).all(), 'Invalid seat history')
    stats, arms = terms(active[:, 5], active[0, 4], (1-active[:, 6])**2)
    return np.r_[stats, arms @ active[:, 8]]


def variance_sums(vectors, weights):
    """Sum of centered squared norms of whole-game gradients, refitting each lane mean."""
    n = len(vectors)
    require(vectors.ndim == 3 and vectors.shape[1] == 2 and n > 1
            and weights.shape[1] == n and (weights.sum(1) == n).all(), 'Incomplete game resample')
    sums = (weights @ vectors.reshape(n, -1)).reshape(len(weights), 2, -1)
    return weights @ (vectors**2).sum(2) - (sums**2).sum(2)/n


def summarize(stats, vectors=None, draws=DRAWS):
    """Paired whole-game resampling, conditional on fixed policies and sibling updates.

    Arrays start with equally sized lanes and games. Center vectors within
    each lane before pooling the traces of their sample covariance matrices.
    """
    lanes, n, width = stats.shape
    require(width == 4 and n > 1 and (stats[:, :, 0] > 0).all() and np.isfinite(stats).all(),
            'Missing game statistics')
    rng = np.random.default_rng(SEED)
    totals = np.zeros((draws+1, width))
    squared = np.zeros((draws+1, 2))
    scores = np.zeros_like(squared)
    by_lane = []
    if vectors is not None:
        require(vectors.shape[:3] == (lanes, n, 2) and np.isfinite(vectors).all(), 'Unmatched directions')
    for i, lane in enumerate(stats):
        weights = np.vstack((np.ones(n), rng.multinomial(n, np.full(n, 1/n), size=draws)))
        totals += weights @ lane
        if vectors is not None:
            sums = variance_sums(vectors[i], weights)
            squared += sums
            by_lane.append(100*(sums[0, 1]/sums[0, 0]-1))
            if vectors.shape[3] == 1:
                scores += weights @ vectors[i, :, :, 0]

    def interval(values):
        return dict(mean=values[0], paired95=np.quantile(values[1:], [.025, .975]).tolist())

    def change(values):
        require((values[:, 0] > 0).all(), 'No reference variation')
        return interval(100*(values[:, 1]/values[:, 0]-1))

    out = dict(games=lanes*n, choices=int(totals[0, 0]), sign_flip_fraction=totals[0, 1]/totals[0, 0],
               prompt_energy_percent=change(totals[:, 2:]))
    if vectors is not None:
        out['game_variance_percent'] = dict(**change(squared), lanes=by_lane)
        if vectors.shape[3] == 1:
            old, new = (1000*scores/totals[:, :1]).T
            out['sibling'] = dict(ordinary=old[0], lagged=new[0], difference=interval(new-old))
    return out


def readout(captures, seat):
    """E547 stores chosen readout minus policy mean, the linear residual score."""
    lanes, records, vectors = [], [], []
    for data in captures:
        ids = np.flatnonzero(data['seat'] == seat)
        ids = ids[data['game'][ids].argsort(kind='stable')]
        keys, counts = np.unique(data['game'][ids], return_counts=True)
        rows, gradients = [], []
        for ix in np.split(ids, counts.cumsum()[:-1]):
            v, z = data['v'][ix].astype(float), data['z'][ix]
            require((z == z[0]).all(), 'Mixed seat outcomes')
            x = data['chosen'][ix].astype(float)
            stats, arms = terms(v, z[0], (x*x).sum(1))
            rows.append(stats)
            gradients.append(np.vstack((arms, z[0]-v)) @ x)
        records.append(rows)
        vectors.append(np.array(gradients)[:, :2])
        lanes.append((keys, counts, ('ordinary', 'lagged'), np.stack(gradients)))
    out = summarize(np.array(records), np.array(vectors))
    # Score each unit direction against terminal returns in the opposite lane.
    out['crossfit'] = direction.crossfit(lanes)
    return out


def report(root):
    out = dict(seed=SEED, draws=DRAWS, gain=GAIN, transfer_seed=direction.SEED, transfer_draws=direction.DRAWS,
               note='Paired whole-game intervals conditional on frozen replays. E273 uses whole-menu logit '
               'energy. E510/E516 use chosen-logit energy and game sums projected on fixed sibling updates. '
               'Sibling scores equal 1000 times mean contribution per choice. E547 is an overlapping subset '
               'of E510 and uses a hypothetical linear readout. No PPO update or playing-strength estimate.')
    for key in (CALIBRATION, HOLDOUT):
        raw = (root/key).read_bytes()
        require(sha256(raw).hexdigest() == INPUTS[key], 'Changed E273 tape')
        games = [histories(g) for g in json.loads(raw)['games']]
        out[key] = {side: summarize(np.array([[terms(g[i].own, g[i].result, g[i].norm)[0] for g in games]]))
                    for i, side in enumerate(SIDES)}
    for name, jobs in [('E510', ORDERED), ('E516', SOURCES['cloud-curve-e398'])]:
        lanes = load(root/'update-e510', jobs, measure=sibling_game)
        out[name] = {side: summarize(lanes[:, :, i, :4], lanes[:, :, i, 4:, None])
                     for i, side in enumerate(SIDES)}
    captures = [direction.load(root/'delta-e547', lane) for lane in (0, 1)]
    out['E547'] = {side: readout(captures, i) for i, side in enumerate(SIDES)}
    return out


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    print(json.dumps(report(parser.parse_args().root), allow_nan=False, indent=2))
