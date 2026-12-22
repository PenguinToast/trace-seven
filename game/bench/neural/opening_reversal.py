"""E1379. Does scaling help on openings whose forecasts change direction?

From operator game/ run opening_reversal.py with one BLAS thread and CUDA
hidden. Uses the E1298 observers and E1326 continuations. A suffix used to
classify a reversal can never supply the payoff for that classification.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import draw_adjustment as draws
import opening_shift_score as score


shift = score.shift
PINS = (
    '1e0cc0e6e356d7b0f19fe6184e138ded60799e07b2981a9529196a9a4049a9e8',
    'e8cf9e8d6977bddc507c708b447836a3926d02295e451df9a8cd9cae475df0c9',
    '99fee489f3f8f618cacdf009971ced583b2857439d9132313aef73e63a7a7876',
    '0ab0e0ce5ed0295abfb6686fb3c8a1aae329ab98e90da9ae7b23d627769b5919',
)
N = shift.tape.N


def preference(z, actions):
    """Change in conditional preference for B among A and B only."""
    pair = z[:, actions]
    p = np.exp(pair-pair.max(1, keepdims=True))
    b = p[:, 1]/p.sum(1)
    return b[1:]-b[0]


def load(folder, slot):
    data = json.loads(shift.tape.checked(shift.artifact(folder, slot), PINS[slot]))
    logits = data.pop('scores')
    require(data == shift.record(folder, slot) and len(logits) == N, 'Unexpected observer scores')
    weights = np.zeros((N, len(shift.AGES)-1))
    choice = np.zeros_like(weights)
    gaps, live = [], []
    for _, _, roots, arms, _ in draws.paired.sources(folder, slot, draws.PINS[slot::4]):
        wins = draws.paired.delayed_state.outcomes(arms)
        values = draws.paired.values(roots, wins)
        gaps.append(values[:, 1]-values[:, 0])
        live.append([bool(r) and all(len(x) == 2 for x in r['future']) for r in roots])
        if len(gaps) == 1:
            for i, (z, r) in enumerate(zip(logits, roots, strict=True)):
                require((z is not None) == bool(r), 'Missing or extra opening')
                if r:
                    z = shift.check_scores(z, r)
                    weights[i] = score.contrast(z, r['actions'], 1.)['weight']
                    choice[i] = preference(z, r['actions'])
    require(len(gaps) == 5, 'Missing suffixes')
    return np.array(gaps), np.array(live), np.array([z is not None for z in logits]), weights, choice


def partition(gaps, live, active):
    """Return draw x root masks and mean B-A wins on every other draw."""
    require(gaps.ndim == 3 and gaps.shape[-1] == 3 and len(gaps) > 1
            and live.shape == gaps.shape[:2] and active.shape == gaps.shape[1:2]
            and active.dtype == live.dtype == bool and not live[:, ~active].any()
            and np.isfinite(gaps).all() and np.max(np.abs(gaps)) <= 1
            and np.isin(gaps[..., 2], (-1, 0, 1)).all()
            and not gaps[:, ~active].any(), 'Invalid repeated forecasts')
    one, two, wins = gaps.transpose(2, 0, 1)
    held = (wins.sum(0)-wins)/(len(wins)-1)
    order = np.sign(one)*np.sign(two)
    groups = dict(reversed=(order < 0) & live, early=(order < 0) & ~live,
                  agreed=order > 0, tied=(order == 0) & active)
    require(np.all(sum(groups.values()) == active), 'Incomplete partition')
    return groups, held, np.sign(two)


def report(folder):
    panels = [load(folder, i) for i in range(4)]
    gaps, live, active, weights, choice = (np.concatenate(parts, axis=int(i < 2))
                                          for i, parts in enumerate(zip(*panels, strict=True)))
    require(active.sum() == 1675 and gaps.shape == (5, 4*N, 3), 'Different openings')
    groups, held, later = partition(gaps, live, active)
    # Resample all learners and all suffixes of a registration together.
    resample = np.random.default_rng(1379).multinomial(N, np.full(N, 1/N), 10000)
    def points(x):
        by_slot = 100*x.reshape(4, N)
        by_reg = by_slot.mean(0)
        without = (by_reg.sum()-by_reg)/(N-1)
        return dict(pp=float(by_reg.mean()), by_slot=by_slot.mean(1).tolist(),
                    leave_one=[float(without.min()), float(without.max())],
                    interval=np.quantile(resample@by_reg/N, [.025, .975]).tolist())

    reversed_live = groups['reversed']
    require(reversed_live.any(), 'No reversals with two live forecasts')
    direction = (reversed_live*later).mean(0)
    # Count a zero contribution for any other classification or absent fork.
    payoff = {k: (mask*held).mean(0) for k, mask in groups.items()}
    full = gaps[..., 2].mean(0)
    require(np.allclose(sum(payoff.values()), full), 'Held payoffs did not sum')
    ages = {}
    for i, age in enumerate(shift.AGES[1:]):
        effects = {k: points(weights[:, i]*x) for k, x in payoff.items()}
        ages[age] = dict(anchored=effects, total=points(weights[:, i]*full),
                         toward_later=points(choice[:, i]*direction),
                         pair_gain=points(choice[:, i]*payoff['reversed']))
    return dict(games=len(active), forks=int(active.sum()), draws=len(gaps),
                counts={k: int(v.sum()) for k, v in groups.items()},
                distinct=int(reversed_live.any(0).sum()),
                later_vs_earlier=points((reversed_live*later*held).mean(0)), ages=ages)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), sort_keys=True, allow_nan=False))
