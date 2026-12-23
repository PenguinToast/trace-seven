"""E1518. Does carrying out the planned second turn improve Runner wins?

The primary comparison is both versus release against Medium and Guarded.
The opening turn is held fixed. Score every start, including common fallbacks.
Run two_round_score.py [FOLDER] from operator game/ in the CPU environment.
"""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from click_sequence_score import DEALS, FOES, SCOPES, prefix
from response_grid import _summaries, resample


ARMS = ('base', 'fixed', 'release', 'second', 'third', 'fourth', 'both', 'plain')
PAIRS = (('both', 'release'), ('both', 'base'), ('both', 'fixed'), ('fixed', 'base'),
         ('release', 'base'), ('both', 'second'), ('both', 'third'), ('both', 'fourth'),
         ('both', 'plain'))


def check(row):
    """Recover which bits were actually used on each realized path."""
    choices = row['choices']
    require(row['turn'] in (3, 6) and set(choices) == set(ARMS)
            and all(type(p) is int and 0 <= p < 256 for p in choices.values()),
            'Bad turn or plan')
    base, both = choices['base'], choices['both']
    require(base & 15 == 0 and choices['fixed'] & 240 == base, 'Changed base turn')
    if row['issue']:
        require(set(choices.values()) == {base}, 'Different fallback')
    else:
        require(choices['plain'] == 0 and
                [choices[a] for a in ('release', 'second', 'third', 'fourth')] ==
                [both & mask for mask in (240, 248, 252, 254)], 'Unmatched turn prefixes')
    seen, used = {}, {}
    for arm, code in choices.items():
        x = row[arm]
        kind, winner = x['kind'], x['winner']
        mains, changes = x['mains'], x['changes']
        require(((kind == 'terminal' and winner in ('corp', 'runner'))
                 or (kind == 'invalid' and winner is None))
                and type(x['steps']) is int and x['steps'] >= 0
                and len(mains) == len(changes) == 2
                and all(type(n) is int and n >= 0 for n in (*mains, *changes)),
                'Invalid two-turn outcome')
        active = prefix(code >> 4, mains[0]), prefix(code & 15, mains[1])
        require([p.bit_count() for p in active] == list(changes), 'Invalid applied changes')
        evidence = (kind, winner, x['steps'], x['trace'], mains, changes)
        require(seen.setdefault(active, evidence) == evidence, 'Changed replay of the same prefix')
        used[arm] = active
    return used


def panel(rows, keys, draws):
    """The paired and crossed draws both keep each registration together."""
    n = len(rows)
    eligible = np.array([not r['issue'] for r, _ in rows])
    arms, wins, caps, choices, applied = {}, {}, {}, {}, {}
    for arm in ARMS:
        wins[arm] = np.array([r[arm]['winner'] == 'runner' for r, _ in rows], dtype=int)
        caps[arm] = np.array([r[arm]['winner'] is None for r, _ in rows])
        choices[arm] = np.array([r['choices'][arm] for r, _ in rows])
        applied[arm] = np.array([used[arm] for _, used in rows])
        mains = np.array([r[arm]['mains'] for r, _ in rows])
        changes = np.array([r[arm]['changes'] for r, _ in rows])
        item = arms[arm] = dict(wins=int(wins[arm].sum()), caps=int(caps[arm].sum()),
                                losses=int(n-wins[arm].sum()-caps[arm].sum()))
        for i, name in enumerate(('first', 'second')):
            item['reached_'+name] = int((mains[:, i] > 0).sum())
            item['eligible_reached_'+name] = int((eligible & (mains[:, i] > 0)).sum())
            item['applied_'+name] = int((changes[:, i] > 0).sum())
            item[name+'_changes'] = int(changes[:, i].sum())

    metrics, effects = {}, {}
    for left, right in PAIRS:
        key = left+'_vs_'+right
        d = wins[left]-wins[right]
        metrics[key] = d.reshape(DEALS, -1).mean(axis=1)
        first, second = (applied[left] != applied[right]).T
        changed = first | second
        # A shared capped prefix must resolve identically in both arms.
        low = d.sum() - (changed & caps[right]).sum()
        high = d.sum() + (changed & caps[left]).sum()
        effects[key] = dict(gains=int((d > 0).sum()), losses=int((d < 0).sum()),
                            different_programs=int((choices[left] != choices[right]).sum()),
                            changed=int(changed.sum()), changed_first=int(first.sum()),
                            changed_second=int(second.sum()),
                            cap_range_pp=[float(100*low/n), float(100*high/n)])
    for key, estimate in _summaries(keys, draws, metrics).items():
        del estimate['leave_one_family_pp']
        effects[key].update(estimate)
    return dict(games=n, eligible=int(eligible.sum()), turns=dict(Counter(str(r['turn']) for r, _ in rows)),
                issues=dict(Counter(r['issue'] for r, _ in rows if r['issue'])), arms=arms, effects=effects)


def report(rows, keys=None):
    ordered = sorted(rows, key=lambda r: (r['index'], r['grid'], FOES.index(r['corp'])))
    require([(r['index'], r['grid'], r['corp']) for r in ordered] ==
            [(i, grid, foe) for i in range(DEALS) for grid in 'ab' for foe in FOES],
            'Missing or repeated deal, grid or opponent')
    scored = [(r, check(r)) for r in ordered]
    if keys is None:
        from turn_robust import families
        keys = families()
    require(len(keys) == DEALS, 'Incomplete family roster')
    draws = resample(keys, draws=10000)

    def panels(grid=None):
        return {name: panel([(r, used) for r, used in scored if r['corp'] in foes
                             and (grid is None or grid == r['grid'])], keys, draws)
                for name, foes in SCOPES.items()}

    return dict(**panels(), by_grid={grid: panels(grid) for grid in 'ab'})


if __name__ == '__main__':
    from two_round_choice import read
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path, nargs='?')
    folder = cli.parse_args().folder
    print(json.dumps(report(read() if folder is None else read(folder)), sort_keys=True, allow_nan=False))
