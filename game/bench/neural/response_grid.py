"""E1187. Separate targeted exploitation from general Corp improvement.

Run response_grid.py ROOT SHA256 in the CPU study environment. The digest
must come from the trusted operator. It binds grid.json, a mapping from
origin to {spec, cells}. Each cells entry pins the bytes of the corresponding
ROOT/ORIGIN/CORP-vs-RUNNER.json from cross_games.py, without the extension in
the key. Build spec from the verified training receipts and E883 evaluator
inputs. Its training entries bind the parent, opposing Runner, matched seed,
workload, update count, teacher-free flag and receipt SHA for each fork.
The manifest is the provenance boundary. This reader neither replays
training nor infers ancestry or independence from checkpoint names.
"""
import argparse
from hashlib import sha256
from itertools import product
import json
import math
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import resample
from checkpoint_window import regular, require
import cross_games
from cross_field import player_id
import registration_support as support


CORPS = ('parent', 'c1', 'c2')
RUNNERS = ('r1', 'r2', 'r3')
CELLS = tuple(product(CORPS, RUNNERS))
SIZE, DRAWS = 144, 8000
# E883. Every cell agreed on (labels including variants, identities, physical
# list hashes) in this order. Index is part of the deal and policy RNG seed.
ORDER = '1368b537273c2006447a39425ff06b33ea959fd4b03abe388287df7fc869ad73'


def _pin(value):
    return isinstance(value, str) and re.fullmatch('[a-f0-9]{64}', value)


def _origin(name):
    require(isinstance(name, str) and re.fullmatch('[a-z][a-z0-9]{0,15}', name)
            and 'confirm' not in name, 'Invalid development origin')


def _check_specs(origins):
    require(origins, 'Empty response grid')
    common = set()
    seeds, checkpoints, receipts, holdouts = set(), set(), set(), set()
    for name, (spec, records) in origins.items():
        _origin(name)
        pins, train, runtime = spec['pins'], spec['training'], spec['runtime']
        require(set(records) == set(CELLS) and set(pins) == set(CORPS+RUNNERS)
                and all(map(_pin, pins.values())) and len(set(pins.values())) == 6
                and set(train) == {'c1', 'c2'}, 'Incomplete cells or repeated policies')
        require(_pin(spec['study']) and _pin(spec['reference']) and spec['actor'] == player_id()
                and runtime['bun']['sha256'] == support.BUN and runtime['bun']['version'] == '1.4.4'
                and runtime['threads'] == 1 and isinstance(runtime['torch'], str) and runtime['torch']
                and type(spec['games']) is int and spec['games'] == SIZE and spec['temperature'] == .6
                and spec['deals'] == f'response-e1187-{name}-dev', 'Different development evaluator')
        common.add((spec['study'], spec['reference'], cross_games.identity(runtime),
                    spec['through'], pins['r1'], pins['r2']))
        require(len(common) == 1, 'Changed study, evaluator, length or Runner targets')
        require(type(spec['through']) is int and spec['through'] > 0, 'Invalid training length')
        for fork, runner in [('c1', 'r1'), ('c2', 'r2')]:
            row = train[fork]
            require(row['parent'] == pins['parent'] and row['runner'] == pins[runner]
                    and row['teacher_free'] is True and type(row['updates']) is int
                    and row['updates'] == spec['through'] and _pin(row['workload'])
                    and _pin(row['receipt']) and row['receipt'] not in receipts,
                    'Invalid training provenance or exposed holdout')
            receipts.add(row['receipt'])
        for key in ('seed', 'workload'):
            require(train['c1'][key] == train['c2'][key], 'Unmatched training schedules')
        require(type(train['c2']['seed']) is int, 'Invalid training seed')
        for seed in (train['c1']['seed'], spec['seed']):
            require(type(seed) is int and 0 < seed < 2**63 and seed not in seeds, 'Reused or invalid seed')
            seeds.add(seed)
        for role in CORPS:
            require(pins[role] not in checkpoints, 'Repeated Corp across origins')
            checkpoints.add(pins[role])
        holdouts.add(pins['r3'])
    # R3 may be the other origin's unchanged parent, never a fitted response.
    require(not any(holdouts.intersection(spec['pins'][k] for k in ('c1', 'c2'))
                    for spec, _ in origins.values()), 'Fitted Corp used as held Runner')


def _cell(spec, pair, record):
    cfg = dict(pool='dev', seed=spec['deals'], parallel=SIZE, maxSteps=24000, workers=4,
               runtime='bun', version=2, headless=True, manual=True, binary=True,
               temperature=1., deterministic=True, groups=1)
    link = cross_games.bind(spec, spec['runtime'], *pair, cfg)
    rows = cross_games.validate(record, link)
    cell = record['cell']
    require(cross_games.identity(cell['link']) == cross_games.identity(link)
            and type(cell['seconds']) in (float, int) and math.isfinite(cell['seconds'])
            and cell['seconds'] > 0, 'Changed cell settings or time')
    order, keyed = [], {}
    for row in rows:
        require(type(row['i']) is int and type(row['steps']) is int
                and row.get('reason') in ('points', 'flatline', 'exhaustion', 'superdeep_borehole', 'jeitinho')
                and not (row.get('exercise') or row.get('planning')), 'Nonstandard game')
        labels, ids, lists = row['schedule'], (row['corp'], row['runner']), tuple(row['lists'])
        require(all(re.fullmatch(f'dev-{side}-([1-9]|1[0-2])-[ab]', label)
                    for side, label in zip(('corp', 'runner'), labels, strict=True)), 'Nondevelopment label')
        order.append((labels, ids, lists))
        family = tuple(label[:-2] for label in labels)
        require(family not in keyed, 'Duplicate family pair')
        keyed[family] = ((ids, lists), int(row['winner'] == 'corp'))
    keys = [(k, keyed[k][0]) for k in sorted(keyed)]
    require(len({lists for _, _, lists in order}) == SIZE and support.digest(keys) == support.GRID
            and support.digest(order) == ORDER, 'Changed physical registrations or opening order')
    return keys, np.array([keyed[k][1] for k, _ in keys], dtype=np.int32)


def effects(wins):
    """Corp wins indexed [parent,c1,c2] x [r1,r2,r3] x physical opening."""
    require(wins.shape == (3, 3, SIZE) and np.isin(wins, (0, 1)).all(), 'Expected binary Corp outcomes')
    parent, c1, c2 = wins.astype(float)
    target = ((c1[0]-parent[0])+(c2[1]-parent[1]))/2
    cross = ((c2[0]-parent[0])+(c1[1]-parent[1]))/2
    held = (c1[2]+c2[2])/2-parent[2]
    return dict(target_specific=target-cross, target_vs_parent=target,
                cross_vs_parent=cross, r3_vs_parent=held)


def _summaries(keys, draws, effects_by_deal):
    values = 100*np.stack(list(effects_by_deal.values()), axis=1)
    # All nine results for a registration, including its shared parent,
    # travel together. Preserve the same cluster across training origins.
    paired, crossed = [np.quantile(w @ values, [.025, .975], axis=0).T for w in draws]
    families = np.array([k for k, _ in keys])
    omissions = {}
    for axis in range(2):
        for label in np.unique(families[:, axis]):
            omissions[str(label)] = values[families[:, axis] != label].mean(axis=0)
    return {effect: dict(pp=float(values[:, i].mean()), paired95_pp=paired[i].tolist(),
                         crossed95_pp=crossed[i].tolist(),
                         leave_one_family_pp={f: float(row[i]) for f, row in omissions.items()})
            for i, effect in enumerate(effects_by_deal)}


def sparring_screen(details, pooled):
    """Qualify only for a subsequent joint-learning test, never for adoption."""
    return (set(details) == {'a0', 'b1'}
            and all(entry['effects'][name]['pp'] > 0 for entry in details.values()
                    for name in ('cross_vs_parent', 'r3_vs_parent'))
            and pooled['r3_vs_parent']['paired95_pp'][0] > 0)


def score(origins):
    """Each origin maps to (authenticated spec, records keyed by (Corp, Runner))."""
    _check_specs(origins)
    details, all_effects = {}, []
    keys = None
    for name in sorted(origins):
        spec, records = origins[name]
        rows = []
        for pair in CELLS:
            grid, vector = _cell(spec, pair, records[pair])
            if keys is None:
                keys, draws = grid, resample(grid, draws=DRAWS)
            require(grid == keys, 'Unpaired registration')
            rows.append(vector)
        outcomes = np.stack(rows).reshape(3, 3, SIZE)
        contrasts = effects(outcomes)
        all_effects.append(contrasts)
        details[name] = dict(spec_sha256=cross_games.identity(spec),
                             cells={f'{c}-vs-{r}': records[c, r]['sha256'] for c, r in CELLS},
                             corp_wins=outcomes.sum(axis=2).tolist(),
                             effects=_summaries(keys, draws, contrasts))
    combined = {k: np.mean([v[k] for v in all_effects], axis=0) for k in all_effects[0]}
    pooled = _summaries(keys, draws, combined)
    return dict(origins=details, pooled=pooled, test_sparring=sparring_screen(details, pooled),
                corp_rows=CORPS, runner_columns=RUNNERS, registrations=SIZE,
                physical_games=len(origins)*len(CELLS)*SIZE, draws=DRAWS,
                note='Development only. Positive means higher Corp win rate in percentage points. '
                     'Target-specific is matched minus opposite training opponent. Each origin has '
                     'equal weight. Paired intervals condition on the fitted policies. Crossed '
                     'intervals resample both family axes. R3 never trained these responses.')


def _read(path, pin):
    data = regular(path).read_bytes()
    require(sha256(data).hexdigest() == pin, 'Changed evidence '+path.name)
    return json.loads(data)


def report(root, sha256):
    manifest = _read(root/'grid.json', sha256)
    origins = {}
    for name, entry in manifest.items():
        _origin(name)
        pins = entry['cells']
        require(set(pins) == {f'{c}-vs-{r}' for c, r in CELLS}, 'Missing or extra cells')
        cells = {(c, r): _read(root/name/f'{c}-vs-{r}.json', pins[f'{c}-vs-{r}']) for c, r in CELLS}
        origins[name] = (entry['spec'], cells)
    return dict(score(origins), manifest_sha256=sha256)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('root', type=Path)
    cli.add_argument('sha256')
    args = cli.parse_args()
    print(json.dumps(report(args.root, args.sha256), sort_keys=True, allow_nan=False))
