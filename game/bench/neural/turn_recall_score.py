"""Verify full-game memory comparisons on both new development grids.

Run turn_recall_score.py .neural SHA_A SHA_B with the terminal digests.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from turn_precision import summarize
from turn_recall import ARMS, FIELD, LIMIT, REPORT, SEED

COLLECTOR = '1a7a80e82b501d5ba69fc029aab3d19123ece5e8e7583972014771d1668ae84a'
REFEREE = 'ac4a0fa627cd82409d4f8c6c4a78db1df6a2e1f0701fe49b16535b163e4fbd90'
PAST = '0b732a7a920840653e977a30841ddc324bcd57efba395a6b07f01dea85b8a32b'
RUNNERS = dict(a='6a8a422b2d82203ceb61f265065c885bc0705d8767e543c91fc02c83e729c289',
               b='43033541e527eb1cbf96612fa4cfd2ef671c8fa6c3e7e56d0d0439f0935f3bfe')


def grid_rows(folder, grid, pin):
    folder = folder/f'turn-recall-e1241-{grid}'
    raw = regular(folder/'result.json').read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed game rows')
    result = json.loads(raw)
    evidence, rows = result['evidence'], result['rows']
    spec = dict(evidence['config'])
    spec.pop('runtime')
    require(evidence['pins'] == dict(report=REPORT, runner=RUNNERS[grid], past=PAST)
            and evidence['reference'] == REFEREE and evidence['code'] == COLLECTOR
            and evidence['games'] == 144 and evidence['policy_seed'] == SEED
            and spec == dict(pool='dev', seed='turn-recall-e1241-'+grid, workers=2, parallel=144,
                             headless=True, version=2, binary=True, manual=True, selective=False,
                             temperature=.6, deterministic=True, maxSteps=LIMIT), 'Changed field')
    blocks = []
    for foe in FIELD:
        for start in range(0, 144, 36):
            block = json.loads(regular(folder/f'{foe}-{start}.json').read_bytes())
            require([(r['index'], r['opponent']) for r in block] == [(i, foe) for i in range(start, start+36)],
                    'Missing field cell')
            blocks.extend(block)
    require(blocks == rows, 'Changed block')
    return rows, (evidence['runtime'], evidence['torch'])


def effects(row):
    y = {}
    for arm in ARMS:
        g = row[arm]
        require(0 < g['steps'] <= LIMIT and ((g['winner'] in ('corp', 'runner') and g['step_cap'] is None)
                or g['winner'] is None and g['step_cap'] == g['steps'] == LIMIT), 'Incomplete game')
        change = g['first']
        if change is None:
            require(g == row['full'], 'Unchanged game diverged')
        else:
            require(arm != 'full' and change['turn'] >= dict(current=1, round=2, two=3)[arm]
                    and 0 <= change['step'] < min(g['decisions'], row['full']['decisions']),
                    'Invalid first change')
        y[arm] = 100*int(g['winner'] == 'runner')
    return dict(full_round=y['full']-y['round'], round_current=y['round']-y['current'],
                two_round=y['two']-y['round'], full_two=y['full']-y['two'],
                full_current=y['full']-y['current'])


def panel(rows):
    stats = summarize([(r['index'], effects(r)) for r in rows])
    return dict(**stats, arms={a:dict(wins=sum(r[a]['winner'] == 'runner' for r in rows),
                                       caps=sum(r[a]['step_cap'] is not None for r in rows),
                                       changed=sum(r[a]['first'] is not None for r in rows)) for a in ARMS})


def report(folder, pins):
    grids = [grid_rows(folder, g, p) for g, p in zip(('a','b'), pins, strict=True)]
    require(grids[0][1] == grids[1][1], 'Changed environment')
    rows = grids[0][0]+grids[1][0]
    pairs = {r['index']:r['schedule'] for r in rows}
    require(len(pairs) == len(set(map(tuple, pairs.values()))) == 144
            and all(pairs[r['index']] == r['schedule'] for r in rows), 'Changed registration pairing')
    return dict(pins=pins, all=panel(rows), transfer=panel([r for r in rows if r['opponent'] != 'hard']),
                by_foe={f:panel([r for r in rows if r['opponent'] == f]) for f in FIELD},
                by_grid=[panel(records) for records, _ in grids])


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('pins', nargs=2)
    print(json.dumps(report(**vars(parser.parse_args())), sort_keys=True, allow_nan=False))
