"""E1375. Independent development redraws of all four parents and twelve endpoints.

Run fork_redraw.py [--follow --cpu-mask MASK] in the E1369 CPU environment.
Default only checks the four inputs to the first panel. Play starts when
the main CPU evaluator finishes its previous scheduled milestone.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import digest, regular, require
import circuit_panels as panels
import fork_panels as primary
import fork_strength as strength
from peer_follow import save
import redraw
from traverse_rule import LANES, MID, ROUNDS


ROOT = Path('.neural/planning-redraw-e1375')
LABELS = ('parent', 'ordinary', 'wave0', 'wave1')
GRIDS = dict(zip(strength.JOBS, ('redraw1375-a', 'redraw1375-b'), strict=True))


def milestone(stage):
    require(stage in LABELS, 'Unknown replication')
    original = panels.study(traverse=True)
    if stage in ('parent', 'ordinary'):
        return original.root/f'through-{MID if stage == "parent" else ROUNDS}.json'
    return primary.study(int(stage[-1]))[1].root/f'through-{ROUNDS}.json'


def inputs(stage):
    """Rebuild the matching primary result and use only its verified score weights."""
    require(stage in LABELS, 'Unknown replication')
    original = panels.study(traverse=True)
    zero = redraw.pinned(original.root/'through-0.json', primary.fork_assignment.START)
    age = 0 if stage == 'parent' else ROUNDS
    if stage in ('parent', 'ordinary'):
        source = original
        rows, pin = strength.ordinary(age)
    else:
        wave = int(stage[-1])
        _, source, _ = primary.study(wave)
        primary.check_first(wave)
        evidence, rows = primary.evaluate(wave, age)
        proof = regular(milestone(stage))
        require(json.loads(proof.read_bytes()) == evidence, 'Different primary planning panel')
        pin = digest(proof)
    require(tuple(rows) == tuple(GRIDS) and original.reference() == zero['reference']
            and zero['linux_reference'] == source.plan.REFERENCE
            and original.plan.PAST_SHA == source.plan.PAST_SHA, 'Changed evaluation inputs')
    weights = {}
    for job in GRIDS:
        for lane in LANES:
            sha = rows[job][lane, age]['sha']
            path = regular(source.root/'weights'/(sha+'.pt'))
            require(digest(path) == sha and sha != source.plan.PAST_SHA, 'Changed evaluation policy')
            weights[job, lane] = path, sha
    require(len({s for _, s in weights.values()}) == 4, 'Repeated weights')
    return pin, weights, rows


def field():
    source = panels.study(traverse=True)
    require(set(GRIDS.values()).isdisjoint(source.rule.SEEDS)
            and len(set(GRIDS.values())) == 2 and source.source != ROOT
            and ROOT.resolve() == ROOT.absolute(), 'Unexpected development paths')
    return replace(source, root=ROOT, rule=SimpleNamespace(SEEDS=tuple(GRIDS.values())),
                   scorer=source.source)


def lineup(games):
    keys = {g.families: (g.identities, g.lists, g.labels) for g in games}
    require(len(keys) == len(games) == 144, 'Missing physical registration')
    return keys


def cold(app, name, point, ref, expected, play):
    """Atomic first panel, including one complete cache. Never replace incomplete evidence."""
    parent = app.root/name
    require(parent.resolve() == parent.absolute() and name in GRIDS.values(), 'Unexpected cold panel')
    key = (LANES[0], 0)

    def inspect(where, create):
        controls, rows = panels.grid(name, {(name, *key): point}, ref, create, where)
        require(lineup(rows[key]['games']) == expected, 'Changed development lists')
        return controls, rows[key], redraw.cache_files(where.root/name, controls)

    if play and not parent.exists():
        with TemporaryDirectory(dir=app.root.resolve(strict=True)) as tmp:
            staged = replace(app, root=Path(tmp))
            inspect(staged, True)
            (staged.root/name).rename(parent)
    return inspect(app, False)


def grid(app, job, stage, points, origin, ref, play):
    name = GRIDS[job]
    prior = origin[job][LANES[0], 0]
    baseline = app.root/name/'lane0-0'
    expected = lineup(prior['games'])
    original = panels.study(traverse=True)
    start = regular(original.root/'weights'/(prior['sha']+'.pt')), prior['sha']
    controls, parent, cache = cold(app, name, start, ref, expected, play and stage == 'parent')
    rows = {}
    for lane in LANES:
        point = points[job, lane]
        if stage == 'parent' and lane == LANES[0]:
            require(point == start and point[1] == parent['sha'], 'Changed first parent')
            row = parent
        else:
            require(point[1] != start[1], 'Repeated starting policy')
            folder = app.root/name/f'{lane}-{stage}'
            check = lambda path: primary.candidate(path, baseline, point[1], controls)
            row = redraw.warm_panel(app, name, folder, point, cache, play, check)
        require(lineup(row['games']) == expected, 'Mismatched development grid')
        rows[lane, 0 if stage == 'parent' else ROUNDS] = row
        if play:
            print(name, lane, stage, 'checked', round(row['seconds'], 1), flush=True)
    return rows, controls, set(cache)


def disjoint(keys, controls, old):
    require(set(keys) == set(controls) == set(old) == set(GRIDS)
            and len(set.union(*keys.values())) == 8, 'Shared cache key')
    fresh, existing = [{h for row in d.values() for h in row.values()} for d in (controls, old)]
    require(len(fresh) == len(existing) == 8 and fresh.isdisjoint(existing), 'Repeated reference results')


def evaluate(stage, play=False, *, include_original=False):
    app = field()
    pin, points, origin = inputs(stage)
    original = panels.study(traverse=True)
    zero = redraw.pinned(original.root/'through-0.json', primary.fork_assignment.START)
    with ThreadPoolExecutor(max_workers=2) as pool:
        futures = {j: pool.submit(grid, app, j, stage, points, origin, zero['reference'], play) for j in GRIDS}
        pairs = {j: f.result() for j, f in futures.items()}
    rows = {j: v[0] for j, v in pairs.items()}
    controls = {j: v[1] for j, v in pairs.items()}
    disjoint({j: v[2] for j, v in pairs.items()}, controls, zero['controls'])
    header = dict(stage=stage, primary=pin, reference=zero['reference'], deals=GRIDS,
                  panels=primary.compact(rows), controls=controls)
    target = ROOT/(stage+'.json')
    if play and not target.exists():
        save(target, header, exclusive=True)
    require(json.loads(regular(target).read_bytes()) == header, 'Changed replicated results')
    return (header, rows, origin) if include_original else (header, rows)


def follow():
    field()
    ROOT.mkdir(exist_ok=True)
    with _claim(ROOT):
        for stage in LABELS:
            proof = milestone(stage)
            print('Waiting for original scorer before', stage, flush=True)
            while not proof.is_file():
                time.sleep(30)
            evaluate(stage, True)
            print('Verified redraw', stage, digest(ROOT/(stage+'.json')), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--follow', action='store_true')
    cli.add_argument('--cpu-mask', type=lambda v: int(v, 0))
    args = cli.parse_args()
    if os.environ.get('CUDA_VISIBLE_DEVICES') != '-1':
        cli.error('Use the CPU evaluator')
    if args.cpu_mask is not None:
        print(panels.place_scorer(args.cpu_mask), flush=True)
    if args.follow:
        follow()
    else:
        app = field()
        pin, points, _ = inputs('parent')
        print(pin, GRIDS, len(points), app.reference())
