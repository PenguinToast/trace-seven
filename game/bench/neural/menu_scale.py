"""E708. Screen concentration-based actor scaling on frozen Scratch scores.

From game/ use menu_scale.py .neural/update-e510 with one BLAS thread.
Fit binary-only energy normalization on E510, then evaluate on E516.
No new simulations, network updates, strategy labels or confirmation games.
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


def weight(p):
    # For a binary menu, E[||onehot(a)-policy||²] is 2p(1-p)
    # for either chosen move. The offset bounds the raw multiplier by 2.
    return 1 / np.sqrt(.25 + 2*p*(1-p))


N, BINARY, RARE, ENERGY, SCALED, TAIL, SCALED_TAIL, FIXED, BASE, CHANGE, TARGET, FIT, FIT_CHANGE = range(13)


def game(rows, side):
    voluntary = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    require(len(voluntary) > 0 and np.isfinite(voluntary).all(), 'Missing voluntary choices')
    result, v, p, own, sibling = voluntary[:, 4:9].T
    require(np.all(result == result[0]) and abs(result[0]) == 1 and np.all(abs(v) <= 1)
            and np.all((p > 0) & (p <= 1)), 'Invalid score history')
    # Compute credit through the complete voluntary history, including larger menus.
    adv = advantage(v, result[0]).astype(np.float32).astype(float)
    binary = voluntary[:, 2] == 2
    rare = binary & (p < .05)
    # The chosen probability alone cannot identify concentration on a larger menu.
    multiplier = np.ones_like(p)
    multiplier[binary] = weight(p[binary])
    energy = 2*(adv*(1-p))**2
    scaled = energy * multiplier**2
    projection = adv*sibling
    fit = adv*own
    return np.array([len(v), binary.sum(), rare.sum(), energy[binary].sum(), scaled[binary].sum(),
                     energy[rare].sum(), scaled[rare].sum(), projection[~binary].sum(),
                     projection[binary].sum(), (projection*multiplier)[binary].sum(),
                     ((result-v)*sibling).sum(), fit[binary].sum(), (fit*multiplier)[binary].sum()])


def evaluate(train, test, counts):
    """Keep calibration fixed. Pool lane risk only after computing each lane's bias."""
    require(train.shape == test.shape == (4, GAMES, 13), 'Missing paired lane or game')
    fit, held = train.sum((0, 1)), test.sum((0, 1))
    require(min(fit[ENERGY], fit[SCALED], held[ENERGY], held[SCALED]) > 0, 'No binary signal')
    factor = float(np.sqrt(fit[ENERGY]/fit[SCALED]))
    out = dict(factor=factor, choices=int(held[N]), binary=int(held[BINARY]), rare=int(held[RARE]),
               rms_ratio=float(factor*np.sqrt(held[SCALED]/held[ENERGY])),
               rare_share=[float(held[TAIL]/held[ENERGY]), float(held[SCALED_TAIL]/held[SCALED])],
               own_binary=[float(1000*x/held[BINARY]) for x in (held[FIT], factor*held[FIT_CHANGE])])
    lanes = []
    for group in test:
        scale = 1000*GAMES/group[:, N].sum()
        target = scale*group[:, TARGET]
        lanes.append([estimate(scale*(group[:, FIXED]+coef*group[:, col]), target, counts)
                      for coef, col in ((1., BASE), (factor, CHANGE))])
    for key in ('projection', 'gap', 'variance', 'risk'):
        points = np.array([[entry[key] for entry in lane] for lane in lanes])
        before, after = points.mean(0)
        delta = after - before
        out[key] = dict(base=float(before[0]), scaled=float(after[0]), difference=float(delta[0]),
                        paired95=np.quantile(delta[1:], [.025, .975]).tolist(),
                        lane_changes=(points[:, 1, 0]-points[:, 0, 0]).tolist())
    return out


def main(root):
    train = load(root, ORDERED, measure=game)
    test = load(root, SOURCES['cloud-curve-e398'], measure=game)
    # The same scheduled registration slot stays together across seats and lanes.
    rng = np.random.default_rng(708)
    counts = np.vstack((np.ones(GAMES, dtype=int), rng.multinomial(GAMES, np.full(GAMES, 1/GAMES), size=4000)))
    return {name: evaluate(train[:, :, i], test[:, :, i], counts) for i, name in enumerate(SIDES)}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    print(json.dumps(main(parser.parse_args().root), allow_nan=False))
