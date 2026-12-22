"""E1357. Cross-check E1333 proposal rankings in the other sampled world.

Run plan_execution_reliability.py .neural from operator game/ in the E1333
environment. The estimates concern simulated Runner values only. A world
also changes the sampled reply, so disagreement cannot be attributed to
hidden cards alone. Only the first eligible root is matched across horizons.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import plan_execution_read as source
from plan_execution_read import scoring


# Verified A0, B0, A16, B16, A32, B32. No pilot or partial panels.
PINS = (
    '244176c9e9255c0dc0efb1d71d85c8d20aadf716f2593331db2e5b4f661909d1',
    '008f3f0ad568d271831752e8d136a61d9e4872ca77aeeee6b8cc7d371f6ca4cf',
    'bf1867701489646597493f3dd3c7b571f7ec96488c32614218efe58c340ddc82',
    'ba4b52ef6493e28688e51042a74e4a8623a8d1b2c034c5ea53185b591a9b47db',
    'a3c4126c11efd3ad72c7b6cf52b55ade146f4f38d4abc190ca7e80eec51a1d4a',
    '603a5cb4a18a259c2343aac80ee972ff7b31e208b2f5b3ce006625200d7b1c75',
)
REPORT = 'e8ba44b88ac35873a493b0bd1a7d4ec9ba8f7490541376b6a52a2b30d5f0fc0d'
ARMS = ('short', 'first', 'current', 'both')
COMMON = ('short', 'both')
FIELD = ('medium', 'guarded', 'hard')
COUNTS = ('games_with_root', 'roots', 'unavailable', 'strict', 'contradictory',
          'switches', 'supported', 'refuted', 'tied')
VALUES = ('same_world_pp', 'other_world_pp')


def verified(folder):
    rows, workers = source.load(folder, PINS)
    original = dict(scoring.report(rows), workers=workers, execution=source.execution(rows))
    raw = json.dumps(original, sort_keys=True, allow_nan=False).encode()
    require(sha256(raw).hexdigest() == REPORT and scoring.course.FIELD == FIELD
            and source.experiment.DEPTH == dict(short=1, first=2, current=2, both=2),
            'Changed E1333 report or horizons')
    return rows


def probe(paths):
    """Rows are ordinary then alternative. Columns are the two common worlds."""
    require(len(paths) == 2 and all(len(p) == 2 for p in paths)
            and all(v is None or (type(v) in (int, float) and -1 <= v <= 1)
                    for pair in paths for v in pair), 'Invalid proposal scores')
    if any(None in pair for pair in paths):
        # The original ranking falls back to the ordinary move for the whole root.
        return dict(roots=1, unavailable=1)
    # Convert [-1,1] to simulated percentage points, not observed wins.
    x, y = (50*(b-a) for a, b in zip(*paths, strict=True))
    result = Counter(roots=1, strict=int(x != 0 and y != 0),
                     contradictory=int(x < 0 < y or y < 0 < x))
    for chosen, other in ((x, y), (y, x)):
        if chosen > 0:  # Otherwise both the selected and ordinary proposals are identical.
            result['switches'] += 1
            result['supported' if other > 0 else 'refuted' if other < 0 else 'tied'] += 1
            result['same_world_pp'] += chosen/2
            result['other_world_pp'] += other/2
    return result


def match(row):
    """The sealed simulator checked menu bounds. Require the same ordered
    legal pair on the exact same history, including the ordinary control.
    """
    roots = [row[a]['roots'] for a in ('sample', *COMMON)]
    if not any(roots):
        return
    require(all(roots), 'Unmatched first opportunity')
    ordinary, short, both = (r[0] for r in roots)
    fields = ('prefix', 'round', 'turn', 'clicks', 'moves', 'greedy', 'kinds', 'probability')
    require(all(ordinary[k] == short[k] == both[k] for k in fields)
            and re.fullmatch('[a-f0-9]{64}', ordinary['prefix']) and ordinary['round'] == 0
            and ordinary['clicks'] >= 2, 'Unmatched first decision')
    moves = ordinary['moves']
    require(len(moves) == len(set(moves)) == 2 and all(type(m) is int and m >= 0 for m in moves)
            and moves[0] == ordinary['chosen'] and ordinary['greedy'] in moves
            and len(ordinary['kinds']) == len(ordinary['probability']) == 2
            and all(0 <= p <= 1 for p in ordinary['probability']), 'Invalid ordinary or alternative move')


def game(roots):
    """Keep paired directions together. Each game contributes one mean, even if empty."""
    counts = Counter(games_with_root=int(bool(roots)))
    for item in roots:
        counts.update(probe(item['paths']))
    return {**{k: counts[k] for k in COUNTS},
            **{k: counts[k]/max(1, len(roots)) for k in VALUES},
            **{k+'_sum': counts[k] for k in VALUES}}


def estimate(values, weights):
    """One row per registration, with all grids and relevant opponents already averaged."""
    result = dict(pp=float(values.mean()))
    for label, w in zip(('paired95_pp', 'crossed95_pp'), weights, strict=True):
        if w is not None:
            result[label] = np.quantile(w @ values/len(values), [.025, .975]).tolist()
    return result


def panel(records, n, weights, *, common):
    # Each cell carries every matched policy, opponent, root and direction.
    def cells(arm, key):
        return np.array([row[arm][key] for row in records], dtype=float).reshape(n, -1).mean(axis=1)

    arms = {}
    for arm in (COMMON if common else ARMS):
        total = {k: sum(row[arm][k] for row in records) for k in COUNTS}
        require(total['switches'] == total['supported'] + total['refuted'] + total['tied']
                and total['contradictory'] == total['refuted'], 'Inconsistent rankings')
        total['directions'] = 2*total['roots']
        total['per_game'] = {k: estimate(cells(arm, k), weights) for k in VALUES}
        total['per_root'] = {k: sum(row[arm][k+'_sum'] for row in records)/total['roots']
                             if total['roots'] else None for k in VALUES}
        arms[arm] = total
    result = dict(games=len(records), arms=arms)
    if common:
        result['both_minus_short'] = {
            k: estimate(cells('both', k)-cells('short', k), weights) for k in VALUES}
        result['both_minus_short']['contradictory_per_game_pp'] = estimate(
            100*(cells('both', 'contradictory')-cells('short', 'contradictory')), weights)
    return result


def summarize(rows, *, n=scoring.N, draws=scoring.DRAWS):
    expected = [(i, grid, rival) for i in range(n) for grid in 'ab' for rival in FIELD]
    require([(r['index'], r['grid'], r['corp']) for r in rows] == expected,
            'Incomplete or reordered execution panel')
    weights = scoring.weights(n, draws)
    first, realized = [], []
    for row in rows:
        match(row)
        first.append({a: game(row[a]['roots'][:1]) for a in COMMON})
        realized.append({a: game(row[a]['roots']) for a in ARMS})
    result = {}
    for name, rivals in dict(all=FIELD, transfer=FIELD[:2], **{r: (r,) for r in FIELD}).items():
        indices = [j for j, row in enumerate(rows) if row['corp'] in rivals]
        result[name] = dict(
            common_first=panel([first[j] for j in indices], n, weights, common=True),
            realized=panel([realized[j] for j in indices], n, weights, common=False))
    return result


def report(folder):
    return dict(source=REPORT, receipts=PINS, registrations=scoring.N, seed=scoring.SEED,
                draws=scoring.DRAWS, panels=summarize(verified(folder)),
                note='Simulated Runner values versus the ordinary proposal, not actual win changes. '
                     'Worlds include sampled replies. Ties and failed comparisons keep the draw. '
                     'Equal weight per direction, then per root within each game. Empty games score '
                     'zero. Only the first eligible decision is paired across horizons. Realized '
                     'roots are descriptive within arm. Intervals resample matched registrations '
                     'or cross Corp and Runner families, conditional on the two trained policies.')


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    print(json.dumps(report(cli.parse_args().folder), sort_keys=True, allow_nan=False))
