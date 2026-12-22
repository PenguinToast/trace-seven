"""E1287. Does planning the next Runner opening change the value of this move?

Score the verified six-game groups, including missed opportunities and caps.
Each bootstrap draw keeps every continuation, grid and rival of a registered
pair together. Neither the initial forecast nor its horizon is fit here.
"""
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from turn_course_score import FIELD, SEED, schedule, weights


ARMS = ('a0', 'b0', 'a1', 'b1', 'a2', 'b2')
COUNTS = ('wins', 'caps', 'steps', 'games_with_opportunity')


def count(outcome):
    kind, winner, steps = outcome['kind'], outcome['winner'], outcome['steps']
    require(type(steps) is int and 0 < steps <= 3000 and
            ((kind == 'terminal' and winner in ('runner', 'corp')) or
             (kind == 'invalid' and winner is None and steps == 3000)), 'Invalid recourse outcome')
    roots = outcome['roots']
    require(isinstance(roots, list) and len(roots) <= steps, 'Invalid opportunities')
    return winner == 'runner', kind == 'invalid', steps, bool(roots)


def effects(wins, switch, short_switch):
    """Contrast the alternative (b) with the sample (a) before averaging.

    Suffixes 0, 1 and 2 denote unaided, one-turn search and a coin at
    the next opening. A forecast's gain over a is zero when it keeps a.
    """
    a0, b0, a1, b1, a2, b2 = np.moveaxis(wins, -1, 0)
    plain, search, coin = b0-a0, b1-a1, b2-a2
    depth = switch-short_switch
    return dict(
        interaction=search-plain,
        b1_minus_a1=search, b0_minus_a0=plain, a1_minus_a0=a1-a0, b1_minus_b0=b1-b0,
        mean_replan=((a1-a0)+(b1-b0))/2,
        interaction_minus_coin=search-coin,
        mean_search_minus_coin=((a1-a2)+(b1-b2))/2,
        forecast1_minus_a1=switch*search, forecast0_minus_a0=switch*plain,
        forecast2_minus_a2=switch*coin,
        forecast_interaction=switch*(search-plain),
        forecast_interaction_minus_coin=switch*(search-coin),
        depth0=depth*plain, depth1=depth*search, depth_interaction=depth*(search-plain))


def panel(data, switch, short_switch, cells, crossed):
    """Axes are registration, grid, opponent, arm and count."""
    n, grids, rivals = data.shape[:3]
    games = n*grids*rivals
    arms = {}
    for name, values in zip(ARMS, data.sum(axis=(0, 1, 2)).tolist(), strict=True):
        arm = arms[name] = dict(zip(COUNTS, values, strict=True))
        arm['win_pct'] = 100*arm['wins']/games

    changes = effects(data[..., 0], switch, short_switch)
    per_pair = np.stack([effect.sum(axis=(1, 2)) for effect in changes.values()], axis=1)

    def interval(w):
        return np.quantile((w @ per_pair)*100/games, [.025, .975], axis=0).T.tolist()

    paired = interval(cells)
    families = interval(crossed) if crossed is not None else [None]*len(changes)
    contrasts = {}
    for j, (name, effect) in enumerate(changes.items()):
        # Gained and lost count groups by sign. An interaction can be
        # worth two wins and a mean effect can be worth half a win.
        net = effect.sum().item()
        row = contrasts[name] = dict(
            games=games, gained=int((effect > 0).sum()), lost=int((effect < 0).sum()),
            net=net, pp=100*net/games, paired95_pp=paired[j], crossed95_pp=families[j])
        if grids == 2:
            row['net_by_grid'] = effect.sum(axis=(0, 2)).tolist()
    return dict(games=games, switches=int(switch.sum()), short_switches=int(short_switch.sum()),
                arms=arms, contrasts=contrasts)


def summarize(rows, n=144, draws=10000):
    """Include all scheduled games in each denominator, even with no opening."""
    require(type(n) is int and 0 < n <= 144 and type(draws) is int and draws > 0,
            'Invalid development sample')
    shape = (n, 2, len(FIELD))
    data = np.empty((*shape, len(ARMS), len(COUNTS)), dtype=np.int64)
    # Signed integers allow a negative difference between the two switches.
    switch, short_switch = np.empty((2, *shape), dtype=np.int64)
    seen = set()
    for row in rows:
        i, grid, rival = row['index'], row['grid'], row['corp']
        key = (i, grid, rival)
        require(type(i) is int and 0 <= i < n and grid in ('a', 'b') and rival in FIELD and
                key not in seen and all(a in row for a in ARMS), 'Invalid or repeated recourse group')
        if 'schedule' in row:
            require(tuple(row['schedule']) == schedule(i), 'Wrong development registration')
        seen.add(key)
        slot = (i, 'ab'.index(grid), FIELD.index(rival))
        flags = row.get('switch'), row.get('short_switch')
        require(all(type(v) is bool for v in flags), 'Expected two initial forecasts')
        counts = [count(row[a]) for a in ARMS]
        require(all(c[-1] == counts[0][-1] for c in counts), 'Unmatched initial opportunity')
        if not counts[0][-1]:
            require(not any(flags) and len(set(counts)) == 1, 'Divergence without initial opportunity')
        data[slot] = counts
        switch[slot], short_switch[slot] = flags
    require(len(seen) == n*2*len(FIELD), 'Incomplete recourse panel')

    w = weights(n, draws)

    def subset(grids=slice(None), rivals=slice(None)):
        s = (slice(None), grids, rivals)
        return panel(data[s], switch[s], short_switch[s], *w)

    panels = dict(all=subset(), transfer=subset(rivals=slice(0, 2)))
    for j, rival in enumerate(FIELD):
        panels[rival] = subset(rivals=slice(j, j+1))
    for j, grid in enumerate('ab'):
        panels[grid] = subset(grids=slice(j, j+1))
    return dict(registrations=n, seed=SEED, draws=draws, primary='interaction', panels=panels)
