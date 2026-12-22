"""E1298. Estimate a single Runner policy change under fixed follow-through.

Run opening_shift_score.py .neural SHA0 SHA1 SHA2 SHA3 with a single
BLAS thread. Main estimate uses every registration at T=1. The earlier
held split and T=.6 are sensitivity checks. No head is fitted.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from delayed_state import sources, outcomes
import opening_shift as shift


def contrast(z, actions, temperature):
    """The proposal sometimes picks the runner-up in *either* stratum.

    Subtracting the known favorite's payoff turns the population difference
    into a sum over nonfavorites only. One draw with full support suffices
    for an unbiased estimate, but a rare sampled action can dominate it.
    """
    require(z.ndim == 2 and z.shape[1] > 1 and np.isfinite(z).all()
            and np.isfinite(temperature) and temperature > 0, 'Invalid menus')
    a, b = actions
    order = np.argsort(-z[0], kind='stable')
    require(a == order[0] and 0 <= b < len(order) and a != b, 'Different proposal')
    second = b == order[1]
    sampling = .5/(len(order)-1) + .5*second
    p = np.exp((z-z.max(1, keepdims=True))/temperature)
    p /= p.sum(1, keepdims=True)
    change = p[1:] - p[:1]
    weight = change[:, b]/sampling
    return dict(weight=weight, second=weight*second, rest=weight*(~second),
                movement=np.abs(change).sum(1)/2,
                outside=~np.isin(np.argmax(z[1:], axis=1), actions),
                inverse=np.full(len(weight), 1/sampling))


def read(folder, slot, pin):
    data = json.loads(shift.tape.checked(shift.artifact(folder, slot), pin))
    scores = data.pop('scores')
    require(data == shift.record(folder, slot) and len(scores) == shift.tape.N, 'Wrong observer set')
    draws = list(sources(folder, slot))
    roots = draws[0][2]
    wins = np.stack([outcomes(arms) for _, _, _, arms, _ in draws])
    require(wins.shape == (3, shift.tape.N, 2), 'Incomplete outcome set')
    gaps = (wins[:, :, 1]-wins[:, :, 0]).mean(0)
    for z, root, gap in zip(scores, roots, gaps, strict=True):
        if root:
            yield shift.check_scores(z, root), root['actions'], gap
        else:
            require(z is None and gap == 0, 'Untriggered game changed')
            yield None


def summary(rows, temperature, held=False):
    n = shift.tape.N
    require(len(rows) == 4*n, 'Wrong registrations')
    active = np.array([r is not None for r in rows]).reshape(4, n)
    keep = np.arange(n) % 3 == 0 if held else np.ones(n, bool)
    records = []
    for row in rows:
        if row is None:
            continue
        z, actions, gap = row
        record = contrast(z, actions, temperature)
        records.append(dict(**record, effect=record['weight']*gap, rank2=record['second']*gap,
                            lower=record['rest']*gap))
    count = int(keep.sum())
    draws = np.random.default_rng(1298).multinomial(count, np.full(count, 1/count), size=10000)
    result = {}
    for j, age in enumerate(shift.AGES[1:]):
        def array(key):
            all_games = np.zeros(active.shape)
            all_games[active] = [r[key][j] for r in records]
            return all_games[:, keep]

        def points(values):
            grouped = 100*values.mean(0)
            return [float(grouped.mean()), *np.quantile(draws @ grouped/count, [.025, .975]).tolist()]

        effects = array('effect')
        weights = np.abs(array('weight'))
        group = 100*effects.mean(0)
        leave_one = (group.sum()-group)/(count-1)
        require(np.allclose(effects, array('rank2')+array('lower')), 'Missing proposal stratum')
        result[age] = dict(effect=points(effects), rank2=points(array('rank2')), lower=points(array('lower')),
                           by_slot=(100*effects.mean(1)).tolist(),
                           outside=int(array('outside').sum()), movement=float(array('movement').mean()),
                           max_inverse=float(array('inverse').max()), max_abs_weight=float(weights.max()),
                           leave_one=[float(leave_one.min()), float(leave_one.max())])
    return dict(scheduled=4*count, eligible=int(active[:, keep].sum()), temperature=temperature,
                estimates=result)


def evaluate(folder, pins):
    rows = [row for i, pin in enumerate(pins) for row in read(folder, i, pin)]
    return dict(pins=pins, full=summary(rows, 1.), historical=summary(rows, 1., True),
                cooler=summary(rows, .6))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=4)
    args = cli.parse_args()
    print(json.dumps(evaluate(args.folder, args.pins), sort_keys=True, allow_nan=False))
