"""E1282. Score whole-game Runner interventions on matched development registrations.

Input rows come from the authenticated course reader. The sampling unit is a
registration pair, including both policies and every opponent on that pair.
"""
from itertools import product
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import SEED, resample
from checkpoint_window import require


FIELD = ('medium', 'guarded', 'hard')
CONTROLS = ('sample', 'greedy', 'coin')
SEARCH = ('next', 'turn', 'two')
ARMS = CONTROLS + SEARCH
CONTRASTS = (('turn', 'next'), ('two', 'turn'), ('two', 'next'),
             *product(SEARCH, CONTROLS), ('greedy', 'sample'), ('coin', 'sample'))


def schedule(index):
    """The first six 24-game rotations in decks.ts, with families.ts's offset."""
    rotation, c = divmod(index, 24)
    r = (c + rotation) % 24
    return (f'dev-corp-{1 + c%12}-{"ab"[c//12]}',
            f'dev-runner-{1 + (r + 6*(r//12))%12}-{"ab"[r//12]}')


def weights(n, draws):
    if n != 144:
        # A partial schedule cannot support crossed-family resampling.
        return np.random.default_rng(SEED).multinomial(n, np.full(n, 1/n), size=draws), None
    keys = [(tuple(name.rsplit('-', 1)[0] for name in schedule(i)), i) for i in range(n)]
    # Keep the matrix products integer-valued until the final percentage.
    return tuple(np.rint(w*n).astype(np.int64) for w in resample(keys, draws=draws))


def count(outcome, arm):
    """Changes are relative to each arm's own policy draws on its realized path."""
    kind, winner, steps = outcome['kind'], outcome['winner'], outcome['steps']
    require(type(steps) is int and 0 < steps <= 3000 and
            ((kind == 'terminal' and winner in ('corp', 'runner')) or
             (kind == 'invalid' and winner is None and steps == 3000)), 'Invalid course outcome')
    roots = outcome['roots']
    require(isinstance(roots, list) and len(roots) <= min(128, steps), 'Invalid opportunity count')
    changes = missing = ties = 0
    for root in roots:
        pair, chosen, q = root['moves'], root['chosen'], root.get('values')
        require(len(pair) == 2 and all(type(a) is int and a >= 0 for a in pair)
                and pair[0] != pair[1] and type(chosen) is int and chosen in pair,
                'Wrong proposal or choice')
        if arm in SEARCH:
            require('values' in root and (q is None or (len(q) == 2 and
                    all(type(v) in (int, float) and -1 <= v <= 1 for v in q))), 'Bad search values')
            require(chosen == pair[int(q is not None and q[1] > q[0])], 'Wrong search decision')
            missing += q is None
            ties += q is not None and q[0] == q[1]
        else:
            require(q is None and (arm != 'sample' or chosen == pair[0]), 'Changed control')
        changes += chosen != pair[0]
    return (winner == 'runner', kind == 'invalid', steps, len(roots), bool(roots),
            changes, bool(changes), missing, bool(missing), ties)


COUNTS = ('wins', 'caps', 'steps', 'opportunities', 'games_with_opportunity',
          'changed_clicks', 'changed_games', 'missing_searches', 'games_with_missing_search', 'ties')


def repeatability(item, short, long):
    """Choose on one draw, check the new preference on the other draw.

    Use only roots in the two-turn arm. Its shallower landmarks reuse
    exactly the same paths. A failed comparison contributes no change.
    """
    def diff(h):
        paths = item['paths'] if h == 'two' else item['earlier'][h]
        require(len(paths) == 2 and all(len(pair) == 2 for pair in paths)
                and all(v is None or (type(v) in (float, int) and -1 <= v <= 1)
                        for pair in paths for v in pair), 'Invalid draw pair')
        return (np.asarray(paths[1], dtype=float)-np.asarray(paths[0], dtype=float))/2

    a, b = diff(short), diff(long)
    if not (np.isfinite(a).all() and np.isfinite(b).all()):
        return (2, 2, 0, 0, 0, 0, 0., 0.)
    change = (b > 0).astype(int)-(a > 0)
    check = change*b[::-1]
    # Opportunities, unavailable, changes, supported, refuted, tied,
    # apparent gain, gain according to the unused draw.
    return (2, 0, abs(change).sum(), (check > 0).sum(), (check < 0).sum(),
            ((change != 0) & (check == 0)).sum(), change@b, check.sum())


def reliability(rows, cells, short, long):
    """Keep both directions and all turns of a matched registration together."""
    totals = np.zeros((cells.shape[1], 8))
    for row in rows:
        for item in row['two']['roots']:
            totals[row['index']] += repeatability(item, short, long)
    x = totals.sum(axis=0)
    result = dict(zip(('directions', 'unavailable', 'changes', 'supported', 'refuted', 'tied'),
                      x[:6].astype(int).tolist(), strict=True))
    require(x[2] == x[3:6].sum(), 'Unclassified reversal')
    if x[0]:
        draws = cells @ totals[:, (0, 7)]
        result.update(same_draw_pp=float(x[6]*100/x[0]), other_draw_pp=float(x[7]*100/x[0]))
        if (draws[:, 0] > 0).all():
            result['other_draw95_pp'] = np.quantile(100*draws[:, 1]/draws[:, 0], [.025, .975]).tolist()
    return result


def panel(data, cells, crossed):
    """data has dimensions pairing, policy, opponent, arm, count."""
    n, policies, rivals = data.shape[:3]
    games = n*policies*rivals
    arms = {}
    for name, values in zip(ARMS, data.sum(axis=(0, 1, 2)).tolist(), strict=True):
        arm = arms[name] = dict(zip(COUNTS, values, strict=True))
        arm['win_pct'] = 100*arm['wins']/games

    wins = data[..., 0]
    changes = np.stack([wins[..., ARMS.index(a)]-wins[..., ARMS.index(b)]
                        for a, b in CONTRASTS], axis=-1)
    per_pair = changes.sum(axis=(1, 2))

    def interval(weights):
        return np.quantile((weights @ per_pair)*100/games, [.025, .975], axis=0).T.tolist()

    paired = interval(cells)
    families = interval(crossed) if crossed is not None else [None]*len(CONTRASTS)
    contrasts = {}
    for j, (a, b) in enumerate(CONTRASTS):
        effect = changes[..., j]
        net = int(effect.sum())
        row = contrasts[f'{a}_minus_{b}'] = dict(
            games=games, gained=int((effect > 0).sum()), lost=int((effect < 0).sum()),
            net=net, pp=100*net/games, paired95_pp=paired[j], crossed95_pp=families[j])
        if policies == 2:
            row['net_by_grid'] = effect.sum(axis=(0, 2)).tolist()
    return dict(games=games, arms=arms, contrasts=contrasts)


def summarize(rows, draws=10000, n=144):
    """Score every scheduled game, including caps and games with no eligible turn."""
    require(type(n) is int and 0 < n <= 144 and type(draws) is int and draws > 0,
            'Invalid development sample')
    data = np.empty((n, 2, len(FIELD), len(ARMS), len(COUNTS)), dtype=np.int64)
    seen = set()
    for row in rows:
        i, grid, rival = row['index'], row['grid'], row['corp']
        key = (i, grid, rival)
        require(type(i) is int and 0 <= i < n and grid in ('a', 'b') and rival in FIELD
                and key not in seen and all(arm in row for arm in ARMS), 'Invalid or repeated course game')
        if 'schedule' in row:
            require(tuple(row['schedule']) == schedule(i), 'Wrong development registration')
        seen.add(key)
        data[i, 'ab'.index(grid), FIELD.index(rival)] = [count(row[a], a) for a in ARMS]
    require(len(seen) == n*2*len(FIELD), 'Incomplete course panel')
    w = weights(n, draws)
    panels = {'all': panel(data, *w), 'transfer': panel(data[:, :, :2], *w)}
    for i, rival in enumerate(FIELD):
        panels[rival] = panel(data[:, :, i:i+1], *w)
    for i, grid in enumerate('ab'):
        panels[grid] = panel(data[:, i:i+1], *w)
    return dict(registrations=n, seed=SEED, draws=draws, primary='turn_minus_next', panels=panels)
