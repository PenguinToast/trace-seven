"""E1517. Score the full paired Runner turn-program panel.

The primary comparison is joint versus root on Medium and Guarded.
The first action is identical. Later voluntary main choices can differ.
Run click_sequence_score.py FOLDER after gathering both grids.
"""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require


ARMS = ('plain', 'opening', 'root', 'second', 'third', 'joint', 'short', 'staged')
FOES = ('medium', 'guarded', 'hard')
SCOPES = dict(transfer=FOES[:2], hard=('hard',), medium=('medium',), guarded=('guarded',), all=FOES)
DEALS = 144


def preview(two):
    """Select on one pair of worlds only. Test against that program's own root.

    Average both orientations within the start. Divide signed values by two
    to put their difference on a win scale. No opportunity contributes zero.
    """
    if two is None:
        return np.zeros(2)
    values = np.asarray(two, dtype=float)
    require(values.shape == (16, 4) and (np.abs(values) <= 1).all(), 'Bad two-round previews')
    halves = values.reshape(16, 2, 2).mean(axis=2)
    gain = np.zeros(2)
    for fit in (0, 1):
        chosen = int(halves[:, fit].argmax())
        delta = halves[chosen] - halves[chosen & 8]
        gain += delta[[fit, 1-fit]]/4
    return gain


def prefix(mask, mains):
    """Bits beyond the last reached decision cannot change the game."""
    return mask & (15 << (4-min(mains, 4)))


def check(row):
    choices = row['choices']
    require(row['turn'] in (3, 6) and set(choices) == set(ARMS)
            and all(type(mask) is int and 0 <= mask < 16 for mask in choices.values()),
            'Bad turn or program')
    joint = choices['joint']
    require(choices['plain'] == 0 and choices['opening'] in (0, 8)
            and [choices[a] for a in ('root', 'second', 'third')] == [joint & m for m in (8, 12, 14)],
            'Unmatched prefix')
    gains = preview(row['two'])
    if row['issue'] is not None:
        require(row['two'] is None and not any(choices.values()), 'Changed fallback')
    else:
        require(row['two'] is not None, 'Missing forecast')
        scores = np.asarray(row['two']).mean(axis=1)
        start = 8*int(scores.reshape(2, 8).mean(axis=1).argmax())
        require(joint == scores.argmax() and choices['opening'] == 8*scores[::8].argmax()
                and choices['staged'] == start+scores[start:start+8].argmax(),
                'Program does not match forecast')
    seen = {}
    for arm, mask in choices.items():
        x = row[arm]
        kind, winner = x['kind'], x['winner']
        steps, mains, changes = x['steps'], x['mains'], x['changes']
        require(((kind == 'terminal' and winner in ('corp', 'runner'))
                 or (kind == 'invalid' and winner is None))
                and all(type(n) is int for n in (steps, mains, changes))
                and steps >= 0 and mains >= 0 and changes == prefix(mask, mains).bit_count(),
                'Bad continuation')
        result = (kind, winner, steps, mains, changes)
        require(seen.setdefault(prefix(mask, mains), result) == result,
                'Different result for the same executed prefix')
    return gains


def panel(rows, draws):
    """Rows sorted by deal index. Keep every opponent and grid in a deal together."""
    n = len(rows)
    valid = np.array([r['issue'] is None for r, _ in rows])
    wins, caps, choices, executed = {}, {}, {}, {}
    arms = {}
    for arm in ARMS:
        wins[arm] = np.array([r[arm]['winner'] == 'runner' for r, _ in rows], dtype=int)
        caps[arm] = np.array([r[arm]['winner'] is None for r, _ in rows])
        choices[arm] = np.array([r['choices'][arm] for r, _ in rows])
        mains = np.array([r[arm]['mains'] for r, _ in rows])
        changes = np.array([r[arm]['changes'] for r, _ in rows])
        executed[arm] = np.array([prefix(mask, n) for mask, n in zip(choices[arm], mains, strict=True)])
        later = changes - (executed[arm] >> 3)
        arms[arm] = dict(wins=int(wins[arm].sum()), losses=int(n-wins[arm].sum()-caps[arm].sum()),
                         caps=int(caps[arm].sum()), reached_two_later=int((valid & (mains >= 3)).sum()),
                         applied_later=int((later > 0).sum()), later_changes=int(later.sum()))
    effects, metrics = {}, {}
    for arm in ARMS:
        if arm == 'joint':
            continue
        key = 'joint_vs_'+arm
        different = choices['joint'] != choices[arm]
        d = metrics[key] = wins['joint']-wins[arm]
        # Count a cap as no Runner win. Equal executed prefixes share any resolution.
        changed = executed['joint'] != executed[arm]
        low = d.sum() - (changed & caps[arm]).sum()
        high = d.sum() + (changed & caps['joint']).sum()
        effects[key] = dict(gains=int((d > 0).sum()), losses=int((d < 0).sum()),
                            different_programs=int(different.sum()), changed=int(changed.sum()),
                            cap_range_pp=[float(100*low/n), float(100*high/n)])
    metrics['fit'], metrics['held_out'] = np.stack([g for _, g in rows]).T
    diagnostic = dict(fit={}, held_out={})
    values = 100*np.stack(list(metrics.values()), axis=1).reshape(DEALS, -1, len(metrics)).mean(axis=1)
    limits = np.quantile(draws @ values / DEALS, [.025, .975], axis=0).T
    for i, (key, item) in enumerate({**effects, **diagnostic}.items()):
        item.update(pp=float(values[:, i].mean()), paired95_pp=limits[i].tolist())
    return dict(games=n, eligible=int(valid.sum()), turns=dict(Counter(str(r['turn']) for r, _ in rows)),
                issues=dict(Counter(r['issue'] for r, _ in rows if r['issue'] is not None)),
                arms=arms, effects=effects, preview=diagnostic)


def report(rows):
    ordered = sorted(rows, key=lambda r: (r['index'], r['grid'], FOES.index(r['corp'])))
    require([(r['index'], r['grid'], r['corp']) for r in ordered] ==
            [(i, grid, foe) for i in range(DEALS) for grid in 'ab' for foe in FOES],
            'Missing or repeated deal, grid or opponent')
    scored = [(r, check(r)) for r in ordered]
    draws = np.random.default_rng(1517).multinomial(DEALS, np.full(DEALS, 1/DEALS), size=10000)

    def panels(grid=None):
        return {name: panel([(r, g) for r, g in scored if r['corp'] in foes
                             and (grid is None or grid == r['grid'])], draws)
                for name, foes in SCOPES.items()}

    return dict(**panels(), by_grid={grid: panels(grid) for grid in 'ab'})


if __name__ == '__main__':
    from click_sequence import read
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path, nargs='?')
    folder = cli.parse_args().folder
    print(json.dumps(report(read() if folder is None else read(folder)), sort_keys=True, allow_nan=False))
