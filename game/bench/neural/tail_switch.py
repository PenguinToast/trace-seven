"""E918. Test slower actor credit only after eight voluntary decisions.

From game/ run python -IB bench/neural/tail_switch.py .neural/update-e510
with one BLAS thread. The fixed sibling learned on different games. The
reported risk concerns its sampled probability change, conditional on the
archived FP32 reconstructions of BF16 play. No optimization or new games.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_risk import estimate
from paired_credit import advantage
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load, require

PREFIX, DRAWS, SEED = 8, 4000, 918
BANDS = ('0-8', '9-31', '32+')
(N, TARGET, RAW, SLOW_RAW, CLIP, SLOW_CLIP, OUTSIDE, SAT, SLOW_SAT,
 FLIPS, BASE_ENERGY, SLOW_ENERGY, RAW_CHANGE, CLIP_CHANGE) = range(14)


def traces(values, result):
    """At lag k use .8**min(k,8) * .95**max(0,k-8). Round only final targets."""
    base = advantage(values, result)
    slow = base.copy()
    # At t+8, the difference between critic and actor returns is also
    # the difference between their advantages. Never feed it back into base.
    critic = result
    for j in reversed(range(PREFIX, len(values))):
        value = values[j]
        slow[j-PREFIX] += .8**PREFIX * ((critic-value) - base[j])
        critic = value + .95*(critic-value)
    return np.stack((base, slow)).astype(np.float32).astype(float)


def game(rows, side):
    """Keep whole games together. Bucket by remaining decisions after credit."""
    a = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    require(len(a) and np.isfinite(a).all() and np.all(a[:, 0] == a[0, 0])
            and a[0, 4] in (-1, 1) and np.all(a[:, 4] == a[0, 4])
            and np.all(abs(a[:, 5]) <= 1), 'Invalid game or seat')
    result, value, p = a[0, 4], a[:, 5], a[:, 6]
    # E510 centers the selected log ratio. Only use the sibling child.
    kl = a[:, 13]
    d = np.expm1(a[:, 8] - kl)
    q = p * (1+d)
    require(np.all((0 < p) & (p < 1) & (0 < q) & (q < 1) & (kl >= -1e-12)), 'Invalid sibling scores')
    merged = -p*(a[:, 8]-kl) + (1-p)*(np.log1p(-p)-np.log1p(-q))
    binary = a[:, 2] == 2
    require(np.all(merged <= kl + 1e-11)
            and np.allclose(merged[binary], kl[binary], atol=1e-11, rtol=1e-8), 'Inconsistent sibling KL')

    credit = traces(value, result)
    raw = d * credit
    clipped = np.minimum(raw, d.clip(-.2, .2)*credit)
    # A ratio out of range only saturates the favorable side of PPO.
    stats = np.column_stack((np.ones(len(a)), d*(result-value), *raw, *clipped, abs(d) > .2,
                             *(clipped < raw), credit[0]*credit[1] < 0, *(credit**2),
                             abs(raw[1]-raw[0]), abs(clipped[1]-clipped[0])))
    return np.stack([part.sum(0) for part in
                     (stats[-(PREFIX+1):], stats[-32:-(PREFIX+1)], stats[:-32])])


def risk(lanes, weights, first, second):
    """Debias each lane separately to avoid pairing terminal noise with itself.

    Target the expected *raw* terminal direction in both arms. The same
    430 registration draws perturb each lane. As in E548, the bootstrap
    describes sensitivity, conditional on the learned sibling directions.
    """
    rows = []
    for lane in lanes:
        scale = 1000 * len(lane) / lane[:, N].sum()
        target = lane[:, TARGET] * scale
        rows.append([estimate(lane[:, col] * scale, target, weights) for col in (first, second)])
    point = {label: {key: float(np.mean([row[i][key][0] for row in rows])) for key in rows[0][i]}
             for i, label in enumerate(('base', 'switch'))}
    delta = np.array([b['risk'] - a['risk'] for a, b in rows])
    paired = delta.mean(0)
    return dict(**point, delta=paired[0], lane_delta=delta[:, 0].tolist(),
                resample_sd=paired[1:].std(ddof=1),
                resample95=np.quantile(paired[1:], [.025, .975]).tolist())


def effects(s):
    require(s[N] > 0, 'Empty band')
    return dict(choices=int(s[N]), flips=int(s[FLIPS]), rms_ratio=np.sqrt(s[SLOW_ENERGY]/s[BASE_ENERGY]),
                outside=int(s[OUTSIDE]), saturated=[int(s[SAT]), int(s[SLOW_SAT])],
                raw_per_1000=(1000*s[[RAW, SLOW_RAW]]/s[N]).tolist(),
                clipped_per_1000=(1000*s[[CLIP, SLOW_CLIP]]/s[N]).tolist(),
                retained_abs=s[CLIP_CHANGE]/s[RAW_CHANGE] if s[RAW_CHANGE] else None)


def report(folder):
    draws = np.random.default_rng(SEED).multinomial(GAMES, np.full(GAMES, 1/GAMES), size=DRAWS)
    weights = np.vstack((np.ones(GAMES, dtype=int), draws))
    result = {}
    for cohort, jobs in (('E510', ORDERED), ('E516', SOURCES['cloud-curve-e398'])):
        data = load(folder, jobs, measure=game)
        require(data.shape == (4, GAMES, 2, len(BANDS), CLIP_CHANGE+1), 'Incomplete cohort')
        seats = result[cohort] = {}
        for i, seat in enumerate(SIDES):
            lanes = data[:, :, i].sum(2)
            bands = data[:, :, i].sum((0, 1))
            seats[seat] = dict(clipped=risk(lanes, weights, CLIP, SLOW_CLIP),
                               raw=risk(lanes, weights, RAW, SLOW_RAW), total=effects(bands.sum(0)),
                               bands={name: effects(row) for name, row in zip(BANDS, bands)})
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
