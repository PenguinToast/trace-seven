"""Predeclared E1467 development score and one-shot endpoint follower.

Use --follow once after launching the first field. Use --read to repeat
a completed comparison without simulations, or --baseline for parent only.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
import sys
import time

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_rivals as study
from catalog_rivals import duel, wide, classic, regular, require
from async_snapshot import _claim

TRANSFERS = ('medium', 'guarded')
ARMS = ('parent', 'ordinary', 'wide')
EDITIONS = tuple(duel.DECKS)
PRIMARY = ('historical', 'reboot')


def validate(tables, complete):
    require(len(tables) == study.DRAWS, 'Short deal rotation')
    arms = ARMS if complete else ('parent',)
    expected = {(r, s, a) for r, s, fixed in study.jobs() for a in (('control',) if fixed else arms)}
    for table in tables:
        require(set(table) == expected, 'Wrong opponents or incomplete panel')
        for panel in table.values():
            duel.validate(panel)
    return arms


def wins(tables, seat, rival, arm):
    """Deal rotation by physical matchup. Hard's mirror supplies both signs."""
    key = rival, 'corp' if rival == 'hard' and arm == 'control' else seat, arm
    return np.array([[int(e['winner'] == seat) for e in table[key]] for table in tables])


def contrasts(tables, complete):
    arms = validate(tables, complete)
    rng = np.random.default_rng(1467)
    groups = np.array(duel.GROUPS)
    samples = {}
    for edition in EDITIONS:
        idx = np.flatnonzero(groups == edition)
        samples[edition] = rng.choice(idx, size=(10000, len(idx)))
    fields = dict(transfer=TRANSFERS, **{r: (r,) for r in study.RIVALS})
    editions = dict(expanded=PRIMARY, **{k: (k,) for k in EDITIONS})
    primary = {}
    result = {}
    for seat in duel.SIDES:
        result[seat] = {}
        for field, rivals in fields.items():
            data = {arm: np.stack([wins(tables, seat, r, arm) for r in rivals])
                    for arm in ('control', *arms)}
            panels = {}
            for group, subset in editions.items():
                mask = np.isin(groups, subset)
                draws = np.concatenate([samples[k] for k in subset], axis=1)
                totals = {arm: int(w[:, :, mask].sum()) for arm, w in data.items()}
                n = int(data['control'][:, :, mask].size)
                differences = {}
                comparisons = [('parent', 'control')]
                if complete:
                    comparisons += [('wide','ordinary'), ('wide','parent'), ('ordinary','parent'), ('wide','control')]
                for a,b in comparisons:
                    gap = data[a]-data[b]
                    observed = gap[:, :, mask]
                    dist = gap.mean(axis=(0,1))[draws].mean(axis=1)*100
                    estimate = float(observed.mean()*100)
                    differences[a+'-'+b] = dict(
                        points=round(estimate, 3), paired_95=np.round(np.quantile(dist, [.025,.975]), 3).tolist(),
                        gained=int((observed == 1).sum()), lost=int((observed == -1).sum()),
                        net_by_draw=observed.sum(axis=(0,2)).tolist())
                    if field == 'transfer' and group == 'expanded' and (a, b) == ('wide', 'ordinary'):
                        primary[seat] = estimate, dist
                panels[group] = dict(games=n, wins=totals, differences=differences)
            result[seat][field] = panels

    # Same resampled matchup ids across seats, openings and opponents.
    joint = {}
    if complete:
        error = np.stack([abs(d-m) for m, d in primary.values()]).max(axis=0)
        radius = float(np.quantile(error, .95))
        joint = {s: [round(m,3), round(m-radius,3), round(m+radius,3)] for s,(m,_) in primary.items()}
    return dict(expanded_transfer_joint_95=joint, measures=result)


def endpoints():
    pins = []
    for arm in (wide, classic):
        path = arm.folder(wide.COUNT-1)/'verified.json'
        if not path.exists():
            return None
        seal = json.loads(regular(path).read_bytes())
        require(re.fullmatch('[0-9a-f]{64}', seal['sha256']) and seal['receipt']['round'] == wide.COUNT-1,
                'Malformed endpoint')
        pins.append(seal['sha256'])
    return pins


def ready():
    for arm in (wide, classic):
        if not (arm.folder(wide.COUNT-1)/'verified.json').is_file():
            return False
    for draw in range(study.DRAWS):
        for rival, seat, fixed in study.jobs():
            key = 'control' if fixed else wide.ORIGIN
            if not (study.ROOT/f'draw-{draw}'/f'{rival}-{seat}-{key}.json').is_file():
                return False
    # Publication paths only signal readiness. The evaluator still checks
    # all hashes, each training chain and the loaded reference before use.
    return True


def score(follow, baseline):
    if follow:
        # The completion marker can be visible briefly while the writer
        # still holds its course lock. The reader checks the complete chain.
        while not ready():
            time.sleep(45)
        time.sleep(3)
    pins = None if baseline else endpoints()
    require(baseline or pins, 'Missing final weights')
    tables, costs = study.run(pins, read=not follow)
    if not baseline:
        require(pins == endpoints() and {v['games'] for v in costs.values()} == {816}, 'Changed endpoints')
    return dict(**study.summary(tables), training=costs, endpoints=pins, **contrasts(tables, not baseline))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--baseline', action='store_true')
    mode.add_argument('--follow', action='store_true')
    mode.add_argument('--read', action='store_true')
    args = cli.parse_args()
    if args.follow:
        path = study.ROOT/'follower'
        require(study.ROOT.is_dir() and path.absolute() == path.resolve(), 'Unexpected output directory')
        path.mkdir(exist_ok=True)
        with _claim(path):
            print('Waiting for both verified eight-round endpoints', flush=True)
            report = score(True, False)
    else:
        report = score(False, args.baseline)
    print(json.dumps(report, allow_nan=False, sort_keys=True))
