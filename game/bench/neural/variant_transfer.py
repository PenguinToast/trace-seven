"""E1445. Does a family's weakness transfer to its other decklist?

Run variant_transfer.py from the operator game/ directory on CPU in the
E1433 environment. Discover only on ordinary non-Hard rival scores.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import deficit_transfer as transfer


def alternate(x, basis, axis):
    """Predict using only the other list and six different opposing families.

    For each source matchup subtract the other eleven families' mean
    against its opposing family. Each prediction uses 72 cells, excluding
    all games involving any of its own list's six opposing families.
    """
    family, deck, _ = basis
    f, d = family[axis], deck[axis]
    other = family[1-axis]
    same = d @ d.T
    take = f @ f.T - same
    require((take.sum(1) == 6).all() and (take * same == 0).all()
            and (take @ other + same @ other == 1).all(), 'Not complementary rotations')
    center = (12*x - other @ (other.T @ x))/11
    return (take @ center)/6


def compare(scores, outcomes, draws):
    """Report refitted standardized slopes and their paired differences."""
    require(draws.shape == (8000, 144) and (draws >= 0).all() and np.allclose(draws.sum(1), 1),
            'Wrong family draws')
    weights = np.vstack((np.full(144, 1/144), draws))
    rows = {}
    for seat in ('corp', 'runner'):
        y = np.column_stack([outcomes[seat][field+'_gap'] for field in ('transfer', 'hard')])
        a, b = [transfer.gradients(x, y, weights) for x in scores[seat]]
        for label, delta in [('own', a), ('opposing', b), ('own_minus_opposing', a-b)]:
            for field, column in zip(('transfer', 'hard'), delta.T, strict=True):
                rows[seat+'_'+field+'_'+label] = column
    # Common absolute-deviation band for both seats, outcomes and contrasts.
    # Keep the discovery score fixed and resample both deck axes together.
    x = np.stack(list(rows.values()), axis=1)
    width = np.quantile(np.abs(x[1:]-x[0]).max(axis=1), .95)
    result = {}
    for name, column in rows.items():
        a = float(column[0])
        result[name] = dict(pp=a, family95=np.quantile(column[1:], [.025, .975]).tolist(),
                            simultaneous95=[a-width, a+width])
    return dict(width=width, effects=result)


def prepare():
    inputs, draws = transfer.prepare()
    basis = transfer.design(sorted(transfer.families()))
    scores = {seat: [alternate(inputs[seat][0]['all'], basis, j) for j in (i, 1-i)]
              for i, seat in enumerate(('corp', 'runner'))}
    return scores, {k: v[1] for k, v in inputs.items()}, draws


def report():
    scores, late, draws = prepare()
    return dict(source=transfer.E1358, late=compare(scores, late, draws))


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
