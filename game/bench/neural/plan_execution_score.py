"""E1333. Compare six Runner policies on the full verified development panel.

Keep all grids, rivals and policies together in each draw. The primary
comparison is both minus current against Medium and Guarded. Hard is a
separate diagnostic. Row counts measure inference work, not elapsed time.
"""
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from span_window import _bind
import turn_course_score as course


N, SEED, DRAWS = 144, 1333, 10000
ARMS = ('sample', 'greedy', 'short', 'first', 'current', 'both')
CONTRASTS = (('both', 'current'), ('both', 'first'), ('both', 'short'), ('both', 'sample'),
             ('both', 'greedy'), ('current', 'first'), ('first', 'sample'))
COUNTS = ('wins', 'caps', 'steps', 'opportunities', 'games_with_opportunity',
          'live_rows', 'simulated_rows')

# Keep the E1287 schedule and weighting, without changing the seed of any
# other study in the same interpreter.
weights = _bind(course.weights, SEED=SEED, resample=_bind(course.resample, SEED=SEED))
panel = _bind(course.panel, ARMS=ARMS, COUNTS=COUNTS, CONTRASTS=CONTRASTS)


def count(game):
    winner, costs, roots = game['winner'], game['counts'], game['roots']
    live, simulated = costs['live'], costs.get('sample', 0)
    require(winner in ('runner', 'corp', None) and
            all(type(n) is int and n >= 0 for n in (live, simulated, game['steps'])),
            'Invalid execution outcome or cost')
    return winner == 'runner', winner is None, game['steps'], len(roots), bool(roots), live, simulated


def leave_one_out(transfer):
    """Omit both list variants of a family, keeping all other paired games."""
    wins = transfer[..., 0]
    change = wins[..., ARMS.index('both')] - wins[..., ARMS.index('current')]
    families = np.array([[name.rsplit('-', 1)[0] for name in course.schedule(i)] for i in range(N)])
    ranges = {}
    for seat, ids in zip(('corp', 'runner'), families.T, strict=True):
        effects = [100*change[ids != family].mean() for family in np.unique(ids)]
        ranges[seat] = [float(min(effects)), float(max(effects))]
    return ranges


def report(rows):
    """Score all 864 matched groups, including caps and games without a root."""
    shape = (N, 2, len(course.FIELD))
    data = np.empty((*shape, len(ARMS), len(COUNTS)), dtype=np.int64)
    seen = np.zeros(shape, dtype=bool)
    for row in rows:
        i, grid, rival = row['index'], row['grid'], row['corp']
        require(type(i) is int and 0 <= i < N and grid in ('a', 'b') and rival in course.FIELD
                and all(a in row for a in ARMS), 'Invalid execution group')
        if 'schedule' in row:
            require(tuple(row['schedule']) == course.schedule(i), 'Wrong development registration')
        slot = (i, 'ab'.index(grid), course.FIELD.index(rival))
        require(not seen[slot], 'Repeated execution group')
        seen[slot] = True
        data[slot] = [count(row[arm]) for arm in ARMS]
    require(seen.all(), 'Incomplete execution panel')

    draws = weights(N, DRAWS)
    transfer = data[:, :, :2]
    panels = dict(all=panel(data, *draws), transfer=panel(transfer, *draws))
    for j, rival in enumerate(course.FIELD):
        panels[rival] = panel(data[:, :, j:j+1], *draws)
    for group in panels.values():
        for arm in group['arms'].values():
            arm['rows'] = arm['live_rows'] + arm['simulated_rows']
            arm['rows_per_game'] = arm['rows']/group['games']
    primary = 'both_minus_current'
    panels['transfer']['contrasts'][primary]['leave_one_out_pp'] = leave_one_out(transfer)
    return dict(registrations=N, seed=SEED, draws=DRAWS, primary=primary, primary_panel='transfer',
                panels=panels)
