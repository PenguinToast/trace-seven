"""Development-only evaluation of the planning arms on the original Traverse grids.

Run from the trusted operator game directory with the CPU training
interpreter and pinned Bun. Default checks both starts and caches without
playing games. --follow scores both waves at 120 and 240 on publication.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import time
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import digest, regular, require
from choice_temperature import timings
import circuit_panels as panels
from circuit_rule import LANES, MID, ROUNDS
from curve import matched_panels
import fork_assignment
import fork_plan
import fork_progress
import fork_receipt
from peer_follow import save
import redraw


ROOT = Path('.neural/planning-field-e1369')
STARTING_PANELS = 'e3b554c250e2630f4df1f58dea678e4bf0bcc0463c8f76606df6f3f2796c2292'
SELECTION = ('992be366bc8e5d571777909dc60fdb752ebee02cfb1dc586b77f44d3a95ff2db',
             'd7bb3f726e6bb3403a660876cbd99fe7abb9e56981a9ac3b93aff5b7ffbe5b9a')


def study(wave):
    original = panels.study(traverse=True)
    reader = fork_plan.readers(wave)
    group = fork_plan.GROUPS[wave]
    api = SimpleNamespace(_inputs=reader.inputs, _review=reader.review, report=reader.report)
    field = replace(original, root=ROOT/group, plan=reader.plan, results=api,
                    receipt=group+'.verified.json', initial_weights=original.root/'weights')
    attempt, = field.plan.TARGET.resolve(strict=True).glob('attempt-*')
    require(field.root.resolve() == field.root.absolute() and attempt.resolve(strict=True) == attempt
            and digest(regular(attempt/'selection.json')) == SELECTION[wave]
            and field.plan.SEEDS == field.rule.SEEDS and field.plan.PAST_SHA == original.plan.PAST_SHA
            and field.plan.REFERENCE == original.plan.REFERENCE, 'Changed planning deployment or field')
    return original, field, attempt


def candidate(folder, baseline, sha, controls):
    diff, settings, prior, games, _ = matched_panels(folder, baseline)
    require(diff == 'checkpoint' and settings == dict(prior, checkpoint=sha)
            and settings['controls'] == controls and settings['pool'] == 'dev'
            and settings == json.loads(regular(folder/'report.json').read_bytes())['settings']
            and len(games) == len({g.families for g in games}) == 144, 'Unmatched planning evaluation')
    return dict(sha=sha, seconds=timings(folder, True, controls), games=games)


def check_grid(name, original, zero, points):
    controls, starts = panels.grid(name, {k: v for k, v in points.items() if k[-1] == 0},
                                   zero['reference'], False, original)
    parent = original.root/name
    require(controls == zero['controls'][name] and len(starts) == 2 and
            {f'{lane}-0': dict(sha=r['sha'], seconds=r['seconds']) for (lane, _), r in starts.items()}
            == zero['panels'][name], 'Different starting policies or controls')
    return starts, redraw.cache_files(parent, controls)


def grid(wave, name, original, field, zero, points, play, prepared):
    rows, cache = prepared
    for age in (MID, ROUNDS):
        for lane in LANES:
            point = points.get((name, lane, age))
            if not point:
                continue
            baseline = original.root/name/(lane+'-0')
            folder = field.root/name/f'{lane}-{age}'
            require(point[1] != rows[lane, 0]['sha'], 'Starting policy reused as candidate')
            check = lambda path: candidate(path, baseline, point[1], zero['controls'][name])
            row = redraw.warm_panel(field, name, folder, point, cache, play, check)
            rows[lane, age] = row
            if play:
                print(name, lane, age, fork_receipt.ORDER[name][wave], 'verified',
                      round(row['seconds'], 1), file=sys.stderr, flush=True)
    return rows


def compact(rows):
    result = {}
    for job, values in rows.items():
        result[job] = {}
        for (lane, age), row in values.items():
            games = row['games']
            wins = [sorted((a, b, winner) for (a, b), winner in g.winners.items()) for g in games]
            result[job][f'{lane}-{age}'] = dict(sha=row['sha'], seconds=row['seconds'],
                capped=sum(len(g.capped) for g in games),
                outcomes=sha256(json.dumps(wins, separators=(',', ':')).encode()).hexdigest())
    return result


def evaluate(wave, age, play=False):
    require(age in panels.AGES, 'Wrong evaluation milestone')
    original, field, attempt = study(wave)
    zero = redraw.pinned(original.root/'through-0.json', fork_assignment.START)
    require(original.reference() == zero['reference'] and field.plan.REFERENCE == zero['linux_reference'],
            'Different frozen scorer')
    if age == ROUNDS:
        require(json.loads(regular(attempt/field.receipt).read_bytes()) ==
                json.loads(json.dumps(field.results.report(attempt), allow_nan=False)), 'Changed terminal report')
    points, _ = panels.weights(attempt, age, field)
    starts = {job: check_grid(job, original, zero, points) for job in field.rule.SEEDS}
    header = compact({job: pair[0] for job, pair in starts.items()})
    require(sha256(json.dumps(header, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
            == STARTING_PANELS, 'Different starting outcomes')
    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = {job: pool.submit(grid, wave, job, original, field, zero, points, play, starts[job])
                 for job in field.rule.SEEDS}
        rows = {job: task.result() for job, task in tasks.items()}
    headers = compact(rows)
    require(len({v for c in zero['controls'].values() for v in c.values()}) == 8
            and all(len(vals) == 2*(1+age//MID) for vals in headers.values()), 'Incomplete planning field')
    result = dict(through=age, launch=field.plan.LAUNCH, wave=wave, original=fork_assignment.START,
                  controls=zero['controls'], reference=zero['reference'], panels=headers,
                  treatment={job: fork_receipt.ORDER[job][wave] for job in rows})
    return result, rows


def wait_for(attempt, field, age):
    journal = attempt/'campaign.log'
    interrupted = False
    while True:
        try:
            ready = journal.is_file() and panels.ready(
                regular(journal).read_text().splitlines(), age, field.rule.SEEDS)
        except panels.TrainingInterrupted:
            if not interrupted:
                print('Waiting for a verified backup from the recovered worker', flush=True)
            interrupted = True
        else:
            interrupted = False
            if ready and (age != ROUNDS or (attempt/field.receipt).is_file()):
                return
        time.sleep(30)


def check_first(wave):
    for delay in (0, 5, 15, 30):
        if delay:
            time.sleep(delay)
        try:
            report = fork_progress.report(wave)
            require(len(report['matched']) == 4, 'Incomplete first-batch comparison')
            return
        except ValueError as exc:
            if delay == 30 or str(exc) not in ('Unpublished snapshot', 'Snapshot changed while reading'):
                raise


def follow():
    require(ROOT.resolve() == ROOT.absolute(), 'Unexpected scoring root')
    ROOT.mkdir(exist_ok=True)
    with _claim(ROOT):
        for wave in range(2):
            _, field, attempt = study(wave)
            field.root.mkdir(exist_ok=True)
            evaluate(wave, 0)
            print('Verified starting panels and controls', wave, flush=True)
            for age in (MID, ROUNDS):
                print('Waiting for wave', wave, 'through', age, flush=True)
                wait_for(attempt, field, age)
                if age == MID:
                    check_first(wave)
                result, _ = evaluate(wave, age, True)
                proof = field.root/f'through-{age}.json'
                save(proof, result, exclusive=True)
                require(json.loads(regular(proof).read_bytes()) == result, 'Changed planning panel')
                print('Verified both seats', wave, age, digest(proof), flush=True)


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
        for wave in range(2):
            print(json.dumps(evaluate(wave, 0)[0], allow_nan=False), flush=True)
