"""Compare two single-Runner Corp responses with two equal-budget 50/50 controls.

Use mixed_grid.py RESPONSE_DIR RESPONSE_SHA MIXED_DIR MIXED_SHA on the operator.
Both digests must authenticate grid.json from trusted, verified learner receipts.
Keep E1187's original 18 cells unchanged. The second manifest uses the same
format and evaluator with six new cells per origin, m0/m1 against r1/r2/r3.
This reader checks the bindings and games. It does not replay learner updates.
"""
import argparse
from copy import deepcopy
from itertools import product
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_forward as mix
import response_grid as grid
from response_plan import ACTIVE, EVAL, TRAIN, ROUNDS, canonical, digest, require


CONTROLS = '56c3ab666956011df08b51049671f00a5ccda119ab693b6d0d06bfd334c2f038'
WORKLOAD = dict(a0='f421cc831d67adadebf7c862c4186f599fe85a6be3d9c1a39bf00bea5b2309c4',
                b1='4ebcd0a305323cebe530c95245c1aa082f658598ca2e5c844c5d1259bbd82c57')
CORPS = ('m0', 'm1')
CELLS = tuple(product(CORPS, grid.RUNNERS))
SHARED = ('parent', *grid.RUNNERS)


def _shared(spec):
    return dict({k: v for k, v in spec.items() if k not in ('training', 'pins')},
                pins={k: spec['pins'][k] for k in SHARED})


def _validate(name, original, mixed):
    """The only new policies and receipt fields identify the two complementary fits."""
    require(name in ACTIVE and original['seed'] == EVAL[name] and original['through'] == ROUNDS
            and set(mixed['pins']) == set(SHARED+CORPS) and set(mixed['training']) == set(CORPS)
            and canonical(_shared(original)) == canonical(_shared(mixed)), 'Changed paired evaluator')
    pins = original['pins']
    for i, (fixed, control) in enumerate(zip(('c1', 'c2'), CORPS, strict=True)):
        common = dict(parent=pins['parent'], workload=WORKLOAD[name], seed=TRAIN[name],
                      teacher_free=True, updates=ROUNDS)
        single = original['training'][fixed]
        both = mixed['training'][control]
        expected = dict(common, runner=pins['r1'], second_runner=pins['r2'], replicate=i,
                        schedule_sha256=mix.schedule_hash(TRAIN[name], i), receipt=both['receipt'])
        require(canonical(single) == canonical(dict(common, runner=pins[f'r{i+1}'], receipt=single['receipt']))
                and canonical(both) == canonical(expected) and grid._pin(both['receipt'])
                and grid._pin(mixed['pins'][control]), 'Changed workload, Runner exposure or mask')
    weights = [*pins.values(), *(mixed['pins'][k] for k in CORPS)]
    receipts = [t['receipt'] for s in (original, mixed) for t in s['training'].values()]
    require(len(set(weights)) == 8 and len(set(receipts)) == 4, 'Repeated policy or training receipt')


def spec(original, verified_pair):
    """Build cross_games inputs from an E1187 spec and mixed_response.verify results in 0,1 order."""
    matches = [k for k in ACTIVE if original['deals'] == f'response-e1187-{k}-dev']
    require(len(matches) == 1 and len(verified_pair) == 2, 'Expected two verified controls')
    name, = matches
    grid._check_specs({name: (original, dict.fromkeys(grid.CELLS))})
    candidate = dict(deepcopy(_shared(original)), training={})
    for i, role in enumerate(CORPS):
        result = verified_pair[i]
        require(result['smoke'] is False and type(result['counts']['games']) is int
                and result['counts']['games'] == ROUNDS*mix.GAMES, 'Incomplete mixed training')
        candidate['pins'][role] = result['checkpoint']
        candidate['training'][role] = result['training'].copy()
    _validate(name, original, candidate)
    return candidate


def _check(original, mixed):
    require(set(original) == set(mixed) == set(ACTIVE), 'Expected both response origins')
    grid._check_specs(original)
    weights, receipts = set(), set()
    for name, (source, _) in original.items():
        candidate, cells = mixed[name]
        require(set(cells) == set(CELLS), 'Expected six mixed cells')
        other, = set(ACTIVE)-{name}
        require(source['pins']['r3'] == original[other][0]['pins']['parent'],
                'R3 must be the other unchanged parent')
        _validate(name, source, candidate)
        for data in (source, candidate):
            for role, training in data['training'].items():
                weights.add(data['pins'][role])
                receipts.add(training['receipt'])
    # Each spec already excludes its own parent, the other parent (R3) and
    # both training Runners. Also exclude reuse between any two fitted rows.
    require(len(weights) == len(receipts) == 8, 'Repeated policy or receipt across origins')


def effects(wins):
    """Five Corp rows ordered parent, C1, C2, M0, M1. All differences are per opening."""
    require(wins.shape == (5, 3, grid.SIZE) and np.isin(wins, (0, 1)).all(), 'Expected paired Corp wins')
    parent, c1, c2, m0, m1 = wins.astype(float)
    mixed = (m0+m1)/2
    trained = (mixed[0]+mixed[1])/2
    average = (c1+c2)/2-mixed
    return dict(target_vs_mixed=(c1[0]+c2[1])/2-trained,
                cross_vs_mixed=(c2[0]+c1[1])/2-trained,
                r1_r2_vs_mixed=average[:2].mean(axis=0),
                r3_vs_mixed=average[2], all_vs_mixed=average.mean(axis=0),
                mixed_r1_r2_vs_parent=trained-parent[:2].mean(axis=0),
                mixed_r3_vs_parent=mixed[2]-parent[2])


def _summaries(keys, draws, contrasts):
    # Reuse the very same sampled openings and crossed family weights in
    # each chunk. Compute quantiles on all draws jointly, never per chunk.
    names = tuple(contrasts)
    result = {}
    for offset in range(0, len(names), 4):
        block = {k: contrasts[k] for k in names[offset:offset+4]}
        result.update(grid._summaries(keys, draws, block))
    return result


def score(original, mixed):
    """Both inputs map origin to (authenticated spec, records by (Corp, Runner))."""
    _check(original, mixed)
    baseline = grid.score(original)
    details, contrasts = {}, []
    keys = None
    for name in sorted(original):
        rows = []
        for (data, records), pairs in ((original[name], grid.CELLS), (mixed[name], CELLS)):
            for pair in pairs:
                order, wins = grid._cell(data, pair, records[pair])
                if keys is None:
                    keys = order
                    draws = grid.resample(keys, draws=grid.DRAWS)
                require(keys == order, 'Unpaired opening or registration')
                rows.append(wins)
        outcomes = np.stack(rows).reshape(5, 3, grid.SIZE)
        contrast = effects(outcomes)
        contrasts.append(contrast)
        data, records = mixed[name]
        details[name] = dict(spec_sha256=grid.cross_games.identity(data),
                             cells={f'{c}-vs-{r}': records[c, r]['sha256'] for c, r in CELLS},
                             corp_wins=outcomes.sum(axis=2).tolist(), effects=_summaries(keys, draws, contrast))
    combined = {k: np.mean([row[k] for row in contrasts], axis=0) for k in contrasts[0]}
    extra = len(mixed)*len(CELLS)*grid.SIZE
    return dict(original=baseline, origins=details, pooled=_summaries(keys, draws, combined),
                corp_rows=grid.CORPS+CORPS, runner_columns=grid.RUNNERS, registrations=grid.SIZE,
                physical_games=baseline['physical_games']+extra, new_games=extra, draws=grid.DRAWS,
                training_games_per_learner=ROUNDS*mix.GAMES,
                training_games_per_arm=len(ACTIVE)*len(CORPS)*ROUNDS*mix.GAMES,
                note='Development only. The original response screen is unchanged. Effects ending in '
                     'vs_mixed favor single-opponent training when positive, in percentage points. '
                     'Target chooses the matching response and cross chooses the opposite. R1/R2, R3 '
                     'and all average both responses without selection. All use the mean of M0 and M1. '
                     'Mixed gains over parent are separate. R3 did not train these forks. '
                     'Intervals pair registrations across all cells and origins, conditional on these fits. '
                     'Budgets match games and updates. Compute time may differ.')


def _load(root, pin, pairs):
    manifest = grid._read(root/'grid.json', pin)
    require(set(manifest) == set(ACTIVE), 'Wrong grid origins')
    origins = {}
    for name, entry in manifest.items():
        require(set(entry) == {'spec', 'cells'} and set(entry['cells']) == {f'{c}-vs-{r}' for c, r in pairs},
                'Missing or extra grid evidence')
        cells = {}
        for pair in pairs:
            key = '-vs-'.join(pair)
            cells[pair] = grid._read(root/name/(key+'.json'), entry['cells'][key])
        origins[name] = (entry['spec'], cells)
    if pairs == grid.CELLS:
        controls = {name: dict(spec=_shared(entry['spec']),
                               cells={k: v for k, v in entry['cells'].items() if k.startswith('parent-')})
                    for name, entry in manifest.items()}
        require(digest(canonical(controls)) == CONTROLS, 'Changed original controls or evaluator')
    return origins


def report(original_root, original_sha256, mixed_root, mixed_sha256):
    original = _load(original_root, original_sha256, grid.CELLS)
    mixed = _load(mixed_root, mixed_sha256, CELLS)
    result = score(original, mixed)
    result['original']['manifest_sha256'] = original_sha256
    result['manifest_sha256'] = mixed_sha256
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('original_root', type=Path)
    parser.add_argument('original_sha256')
    parser.add_argument('mixed_root', type=Path)
    parser.add_argument('mixed_sha256')
    print(json.dumps(report(**vars(parser.parse_args())), sort_keys=True, allow_nan=False))
