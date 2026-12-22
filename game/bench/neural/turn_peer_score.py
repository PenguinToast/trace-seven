"""E1289. Does an omitted Runner opening benefit from the peer playing on?

Use the authenticated six-game forks. Keep untriggered groups, capped games
and all opponents in the same registration together in each resample.
"""
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from turn_course_score import FIELD, SEED, schedule, weights


ARMS = ('a0', 'b0', 'c0', 'a1', 'b1', 'c1')
COUNTS = ('wins', 'caps', 'steps', 'games_with_opportunity')


def count(outcome, opportunity):
    kind, winner, steps = outcome['kind'], outcome['winner'], outcome['steps']
    require(type(steps) is int and 0 < steps <= 3000 and
            ((kind == 'terminal' and winner in ('runner', 'corp')) or
             (kind == 'invalid' and winner is None and steps == 3000)), 'Invalid peer outcome')
    return winner == 'runner', kind == 'invalid', steps, opportunity


def effects(wins):
    """Compare the peer favorite c to the draw a and the usual alternative b.

    Suffix 0 keeps the original policy and 1 follows the peer. A positive
    interaction can coexist with an absolute loss relative to ordinary play.
    """
    a0, b0, c0, a1, b1, c1 = np.moveaxis(wins, -1, 0)
    return dict(
        interaction=(c1-a1)-(c0-a0), c1_minus_a0=c1-a0,
        c0_minus_a0=c0-a0, c1_minus_a1=c1-a1,
        b0_minus_a0=b0-a0, b1_minus_a1=b1-a1,
        c0_minus_b0=c0-b0, c1_minus_b1=c1-b1,
        a1_minus_a0=a1-a0, b1_minus_b0=b1-b0, c1_minus_c0=c1-c0,
        interaction_vs_b=(c1-b1)-(c0-b0))


def panel(data, cells, crossed):
    """Axes are registration, grid, opponent, arm and count."""
    n, grids, rivals = data.shape[:3]
    games = n*grids*rivals
    arms = {}
    for name, values in zip(ARMS, data.sum(axis=(0, 1, 2)).tolist(), strict=True):
        arm = arms[name] = dict(zip(COUNTS, values, strict=True))
        arm['win_pct'] = 100*arm['wins']/games

    changes = effects(data[..., 0])
    per_pair = np.stack([effect.sum(axis=(1, 2)) for effect in changes.values()], axis=1)

    def interval(w):
        return np.quantile((w @ per_pair)*100/games, [.025, .975], axis=0).T.tolist()

    paired = interval(cells)
    families = interval(crossed) if crossed is not None else [None]*len(changes)
    contrasts = {}
    for j, (name, effect) in enumerate(changes.items()):
        # Count groups by sign but retain both wins of a complete reversal.
        net = int(effect.sum())
        row = contrasts[name] = dict(
            games=games, gained=int((effect > 0).sum()), lost=int((effect < 0).sum()),
            net=net, pp=100*net/games, paired95_pp=paired[j], crossed95_pp=families[j])
        if grids == 2:
            row['net_by_grid'] = effect.sum(axis=(0, 2)).tolist()
    return dict(games=games, arms=arms, contrasts=contrasts)


def summarize(rows, n=144, draws=10000):
    """Include all scheduled games even if the peer never proposes an omitted action."""
    require(type(n) is int and 0 < n <= 144 and type(draws) is int and draws > 0,
            'Invalid development sample')
    data = np.empty((n, 2, len(FIELD), len(ARMS), len(COUNTS)), dtype=np.int64)
    seen = set()
    for row in rows:
        i, grid, rival = row['index'], row['grid'], row['corp']
        key = (i, grid, rival)
        require(type(i) is int and 0 <= i < n and grid in ('a', 'b') and rival in FIELD
                and key not in seen and all(arm in row for arm in ARMS), 'Invalid or repeated peer group')
        if 'schedule' in row:
            require(tuple(row['schedule']) == schedule(i), 'Wrong development registration')
        require('root' in row and (row['root'] is None or isinstance(row['root'], dict)),
                'Invalid peer opening')
        seen.add(key)
        opportunity = row['root'] is not None
        counts = [count(row[a], opportunity) for a in ARMS]
        require(opportunity or len(set(counts)) == 1, 'Divergence without peer opening')
        data[i, 'ab'.index(grid), FIELD.index(rival)] = counts
    require(len(seen) == n*2*len(FIELD), 'Incomplete peer panel')

    w = weights(n, draws)
    panels = dict(all=panel(data, *w), transfer=panel(data[:, :, :2], *w))
    for j, rival in enumerate(FIELD):
        panels[rival] = panel(data[:, :, j:j+1], *w)
    for j, grid in enumerate('ab'):
        panels[grid] = panel(data[:, j:j+1], *w)
    return dict(registrations=n, seed=SEED, draws=draws, primary='interaction', panels=panels)
