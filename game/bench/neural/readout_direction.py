"""E548. Score a linear residual policy direction on the other E547 lane.

From game/ run python -IB bench/neural/readout_direction.py with NumPy.
Only the two pinned delta_probe.py --save-captures tables are read. No
replay, optimizer, checkpoint or GPU. The frozen readout x at each move
would gain a logit w @ x. At w=0 its selected log-probability gradient
is E547's chosen feature, x_selected minus the current policy mean.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from delta_probe import ROOT, SIDES, games
from dual_report import require
from paired_credit import advantage
from response_clock import Game, actor
from runner_trace import RATE, GAIN


PINS = (
    (51475968, '04586bc4b00581a6b98d733ca16a271aa0824b8cfb88733cdef49032b43781dd'),
    (62419836, 'ac7644679235f75f552e3d2a5446a5f65dd27681d3f10a4bff43f67ea8e6544d'),
)
DRAWS = 4000
SEED = 548


def load(folder, lane):
    expected = games(lane)
    path = folder/f'lane{lane}.npz'
    size, digest = PINS[lane]
    require(not path.is_symlink() and path.stat().st_size == size, 'Wrong E547 file')
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == digest, 'Changed E547 readouts')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        receipt = json.loads(data['receipt'].item())
        rows = {k: data[k] for k in ('game', 'seat', 'count', 'v', 'z', 'chosen')}
    n = receipt['choices']
    require(receipt['replayed'] == 432 and receipt['games'] == expected.tolist()
            and all(rows[k].shape == (n,) for k in ('game', 'seat', 'count', 'v', 'z'))
            and rows['chosen'].shape == (n, 192) and np.isfinite(rows['chosen']).all()
            and (rows['count'] > 1).all() and np.isin(rows['seat'], (0, 1)).all()
            and all(np.array_equal(np.unique(rows['game'][rows['seat'] == s]), expected) for s in (0, 1)),
            'Incomplete voluntary sample')
    return rows


def credits(v, z, seat):
    """One game's voluntary choices in same-seat order. Pad both future values with z."""
    v = np.asarray(v, dtype=float)
    require(v.ndim == 1 and len(v) and (abs(v) <= 1).all() and z in (-1, 1)
            and seat in (0, 1), 'Invalid seat values')
    ordinary = advantage(v, z)
    second_change = np.diff(np.r_[v[1:], z, z])
    arms = dict(ordinary=ordinary, shift=ordinary + .2 * second_change)
    if seat:
        require((RATE, GAIN) == (.865, .847), 'Changed E513 settings')
        # Both rates are identical, so voluntary reply timing has no effect.
        game = Game(v, z, np.ones(len(v)), np.zeros(len(v), bool), np.zeros(len(v), bool))
        arms['e513'] = actor(game, (RATE, RATE), GAIN)
    return arms


def vectors(data, seat):
    """Reduce each whole game to one vector per direction plus a terminal reference."""
    ids = np.flatnonzero(data['seat'] == seat)
    ids = ids[data['game'][ids].argsort(kind='stable')]
    keys, counts = np.unique(data['game'][ids], return_counts=True)
    require(len(keys) > 1, 'Missing games')
    rows = []
    for ix in np.split(ids, counts.cumsum()[:-1]):
        v, z = data['v'][ix].astype(float), int(data['z'][ix[0]])
        require((data['z'][ix] == z).all(), 'Mixed seat outcomes')
        arms = credits(v, z, seat)
        rows.append(np.stack([*arms.values(), z-v]) @ data['chosen'][ix])
    return keys, counts, tuple(arms), np.stack(rows)


def fit(lane, weights):
    """Refit normalized directions and sum terminal vectors on each resample."""
    _, sizes, _, vectors = lane
    sums = (weights @ vectors.reshape(len(sizes), -1)).reshape(len(weights), *vectors.shape[1:])
    norms = np.linalg.norm(sums[:, :-1], axis=2, keepdims=True)
    require(np.isfinite(sums).all() and (norms > 0).all(), 'Undefined policy direction')
    return sums[:, :-1]/norms, sums[:, -1], weights @ sizes


def crossfit(lanes, draws=DRAWS):
    """Refit both directions per draw, using identical resampled games for all arms."""
    names = lanes[0][2]
    require(len(lanes) == 2 and names == lanes[1][2]
            and not np.intersect1d(lanes[0][0], lanes[1][0]).size, 'Overlapping or unmatched folds')
    rng = np.random.default_rng(SEED)
    fits = []
    for lane in lanes:
        n = len(lane[0])
        weights = rng.multinomial(n, np.full(n, 1/n), size=draws)
        fits.append(fit(lane, np.vstack((np.ones(n), weights))))
    scores, sizes = [], []
    for i, (_, terminal, counts) in enumerate(fits):
        direction = fits[1-i][0]
        scores.append(1000 * np.einsum('baw,bw->ba', direction, terminal))
        sizes.append(counts[:, None])
    pooled = sum(scores)/sum(sizes)
    by_test_lane = np.stack([v[0]/n[0] for v, n in zip(scores, sizes, strict=True)])

    def measure(a, b=None):
        value, folds = pooled[:, a], by_test_lane[:, a]
        if b is not None:
            value, folds = value-pooled[:, b], folds-by_test_lane[:, b]
        return dict(mean=float(value[0]), test_lanes=folds.tolist(),
                    paired95=np.quantile(value[1:], [.025, .975]).tolist())

    result = {name: measure(i) for i, name in enumerate(names)}
    for i in range(1, len(names)):
        result[names[i]+'_minus_ordinary'] = measure(i, 0)
    if 'e513' in names:
        result['shift_minus_e513'] = measure(names.index('shift'), names.index('e513'))
    return dict(games=[len(l[0]) for l in lanes], choices=[int(n[0, 0]) for n in sizes], scores=result)


def report(folder):
    captures = [load(folder, i) for i in range(2)]
    out = dict(captures=[pin[1] for pin in PINS], seed=SEED, draws=DRAWS,
               note='Unit Euclidean direction fitted on other lane, scored at 1000 times mean '
               'terminal projection per voluntary choice. Larger favors the direction. '
               'Paired percentile intervals refit both lanes on whole games. FP32 estimates '
               'of BF16 behavior. A linear residual head only, no PPO or playing-strength test.')
    for seat, side in enumerate(SIDES):
        out[side] = crossfit([vectors(data, seat) for data in captures])
    return out


if __name__ == '__main__':
    folder = ROOT/'delta-e547'
    path = folder/'direction.json'
    require(folder.resolve() == folder.absolute() and not path.exists(), 'Expected fresh local output')
    result = json.dumps(report(folder), allow_nan=False, indent=2)
    with path.open('x') as f:
        f.write(result)
    print(result)
