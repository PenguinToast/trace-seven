"""Score E1534 on the original two Voyage development grids, CPU only.

From the trusted operator game/ directory, use CPU Torch with CUDA hidden
and the pinned Bun. With no arguments, check the four sealed starts and
all eight control files without an attempt, writes or new games. Use
--follow after selection, or --through 120|240 [--play] for a single
milestone. Only the Line field may receive new weights, scores or receipts.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import digest, regular, require
import circuit_panels as panels
from circuit_rule import LANES, MID, ROUNDS
import fork_panels as fork
import line_plan
import line_results
from peer_follow import save
import redraw


ROOT = Path('.neural/line-field-e1534')
ZERO = 'bed03ae7ed54145f3120959ddf0a8840cee977e0afcbee06af11add6f64eefb9'
# Voyage starting outcomes and ordered deck identities and physical lists.
STARTS = '94b6f68ce6a90849bff47e1b08ba2833342c919b0d73babd7071937466a858be'


def study():
    original = panels.study(voyage=True)
    # Keep Voyage's frozen CPU scorer, rule and shared Advance start weights.
    # The identical job names select identical deal streams in panels.command.
    field = replace(original, root=ROOT, plan=line_plan, results=line_results, receipt='line.verified.json')
    require(ROOT.resolve() == ROOT.absolute() and ROOT != original.root
            and line_plan.TARGET == Path('.neural/cloud-line-e1534')
            and line_plan.TARGET.resolve() == line_plan.TARGET.absolute()
            and line_plan.LAUNCH != original.plan.LAUNCH and field.initial_weights is not None
            and tuple(line_plan.SEEDS.items()) == tuple(original.rule.SEEDS.items())
            and line_plan.PAST_SHA == original.plan.PAST_SHA and line_plan.REFERENCE == original.plan.REFERENCE,
            'Unexpected Line or Voyage field')
    return original, field


def selected(field):
    attempts = list(field.plan.TARGET.glob('attempt-*'))
    require(len(attempts) == 1, 'Expected one Line deployment')
    attempt, = attempts
    raw = regular(attempt/'selection.json').read_bytes()
    selection = json.loads(raw)
    require(selection['project'] == field.plan.TARGET.name and selection['attempt'] == attempt.name
            and selection['plan'] == field.plan.LAUNCH, 'Wrong Line selection')
    return attempt, sha256(raw).hexdigest()


def prepare(original, zero, points):
    starts = {job: fork.check_grid(job, original, zero, points) for job in original.rule.SEEDS}
    rows = {job: pair[0] for job, pair in starts.items()}
    lineups = {job: [redraw.identities(g) for g in data[LANES[0], 0]['games']] for job, data in rows.items()}
    raw = json.dumps([fork.compact(rows), lineups], sort_keys=True, separators=(',', ':')).encode()
    require(sha256(raw).hexdigest() == STARTS and rows.keys() == zero['controls'].keys()
            and len({v for c in zero['controls'].values() for v in c.values()}) == 8
            and len({key for _, files in starts.values() for key in files}) == 8,
            'Changed Voyage starts, openings or controls')
    return starts


def grid(job, original, field, controls, points, prepared, play):
    starts, files = prepared
    rows = starts.copy()
    for age in (MID, ROUNDS):
        for lane in LANES:
            point = points.get((job, lane, age))
            if point is None:
                continue
            baseline = original.root/job/(lane+'-0')
            folder = field.root/job/f'{lane}-{age}'
            require(point[1] != starts[lane, 0]['sha'], 'Line reused starting weights')
            check = lambda path: fork.candidate(path, baseline, point[1], controls)
            row = redraw.warm_panel(field, job, folder, point, files, play, check)
            rows[lane, age] = row
            if play:
                print(job, lane, age, 'verified', round(row['seconds'], 1), file=sys.stderr, flush=True)
    return rows


def evaluate(age=0, play=False):
    require(age in panels.AGES and (age or not play), 'Expected a Line scoring milestone')
    original, field = study()
    zero = redraw.pinned(original.root/'through-0.json', ZERO)
    require(original.reference() == zero['reference'] and field.plan.REFERENCE == zero['linux_reference'],
            'Changed Voyage evaluator')
    selection = hours = None
    if age:
        attempt, selection = selected(field)
        if age == ROUNDS:
            require(json.loads(regular(attempt/field.receipt).read_bytes()) ==
                    json.loads(json.dumps(field.results.report(attempt), allow_nan=False)),
                    'Changed Line terminal report')
        points, hours = panels.weights(attempt, age, field)
    else:
        # No attempt exists yet. Verify Line's physical archive against the
        # sealed parents and already-present Advance weights without pinning.
        _, course, scripts = field.plan._sealed(field.plan.TARGET)
        points, _ = panels.extract(field.plan.TARGET, 0, (), course, scripts, field)
    jobs = field.rule.SEEDS
    require(points.keys() == {(job, lane, at) for job in jobs for lane in LANES
                              for at in panels.AGES if at <= age}, 'Incomplete Line field')
    prepared = prepare(original, zero, points)
    if age:
        with ThreadPoolExecutor(max_workers=2) as pool:
            tasks = {job: pool.submit(grid, job, original, field, zero['controls'][job],
                                      points, prepared[job], play) for job in jobs}
            rows = {job: task.result() for job, task in tasks.items()}
        require(selected(field) == (attempt, selection), 'Changed Line selection while scoring')
    else:
        rows = {job: pair[0] for job, pair in prepared.items()}
    proof = dict(through=age, launch=field.plan.LAUNCH, selection=selection, original=ZERO,
                 controls=zero['controls'], reference=zero['reference'], linux_reference=zero['linux_reference'],
                 mean_gpu_hours_per_learner=hours, panels=fork.compact(rows))
    return proof, rows


def score(through=None):
    _, field = study()
    attempt, _ = selected(field)
    field.root.mkdir(exist_ok=True)
    with _claim(field.root):
        if through is None:
            evaluate()
            print('Verified Voyage starts and controls', flush=True)
        for age in ((MID, ROUNDS) if through is None else (through,)):
            if through is None:
                print('Waiting for Line through', age, flush=True)
                fork.wait_for(attempt, field, age)
            result, _ = evaluate(age, play=True)
            target = field.root/f'through-{age}.json'
            save(target, result, exclusive=True)
            require(json.loads(regular(target).read_bytes()) == result, 'Changed Line score receipt')
            print('Verified both seats', age, digest(target), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--follow', action='store_true')
    mode.add_argument('--through', type=int, choices=panels.AGES, default=0)
    cli.add_argument('--play', action='store_true')
    cli.add_argument('--cpu-mask', type=lambda v: int(v, 0))
    args = cli.parse_args()
    if os.environ.get('CUDA_VISIBLE_DEVICES') != '-1':
        cli.error('Use the CPU evaluator')
    if args.play and not args.through:
        cli.error('--play needs --through 120 or 240')
    if args.cpu_mask is not None:
        print(panels.place_scorer(args.cpu_mask), file=sys.stderr, flush=True)
    if args.follow or args.play:
        score(None if args.follow else args.through)
    else:
        result, _ = evaluate(args.through)
        if args.through:
            path = ROOT/f'through-{args.through}.json'
            require(json.loads(regular(path).read_bytes()) == result, 'Changed Line score receipt')
        print(json.dumps(result, allow_nan=False), flush=True)
