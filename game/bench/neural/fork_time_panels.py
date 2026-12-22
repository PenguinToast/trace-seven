"""E1387. Fresh unaided games within the E1386 device limits.

Use fork_time_panels.py --follow under the E1375 CPU environment.
Use --ordinary after the ordinary endpoints and --report after both waves.
Missing clocks remove only the relevant devices from each time comparison.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import digest, regular, require
import fork_budget as budget
import fork_redraw as prior
import fork_replication
import fork_clock_subset as subset
import fork_strength as strength
from peer_follow import save
from span_window import _bind


ROOT = Path('.neural/planning-time-e1387')
GRIDS = dict(zip(strength.JOBS, ('time1387-a', 'time1387-b'), strict=True))
field = _bind(prior.field, ROOT=ROOT, GRIDS=GRIDS)
cold = _bind(prior.cold, GRIDS=GRIDS)
grid = _bind(prior.grid, GRIDS=GRIDS, cold=cold)


def inputs(stage):
    require(stage in prior.LABELS, 'Unknown timing stage')
    pin, points, origin = prior.inputs(stage)
    age = 0 if stage == 'parent' else strength.ROUNDS
    ages = {j: dict.fromkeys(strength.LANES, age) for j in strength.JOBS}
    if stage.startswith('wave'):
        wave = int(stage[-1])
        _, app, attempt = prior.primary.study(wave)
        jobs, _, _ = app.results._inputs(attempt)
        path = regular(budget.ROOT/(stage+'.json'))
        windows = json.loads(path.read_bytes())
        require(windows == budget.finalize(wave, app, attempt, jobs, budget.caps()),
                'Different time selection or checkpoints')
        valid = subset.eligible(windows, strength.JOBS)
        for job in strength.JOBS:
            if job not in valid:
                del ages[job]
                for lane in strength.LANES:
                    del points[job, lane]
                continue
            choice = windows[job]['chosen']
            ages[job] = choice['updates']
            for lane, sha in choice['checkpoints'].items():
                if choice['count'] == budget.TOTAL:
                    require(points[job, lane][1] == sha, 'Changed endpoint')
                else:
                    points[job, lane] = regular(budget.ROOT/'weights'/(sha+'.pt')), sha
                require(digest(points[job, lane][0]) == sha and sha != app.plan.PAST_SHA,
                        'Unexpected selected checkpoint')
        pin = digest(path)
    require(len({v[1] for v in points.values()}) == len(points) == 2*len(ages), 'Repeated selection')
    return pin, points, origin, ages


def evaluate(stage, play=False):
    app = field()
    pin, points, origin, ages = inputs(stage)
    original = prior.panels.study(traverse=True)
    zero = prior.redraw.pinned(original.root/'through-0.json', prior.primary.fork_assignment.START)
    def verify(job):
        if job in ages:
            return grid(app, job, stage, points, origin, zero['reference'], play)
        # Authenticate both control sets even when a clock is absent. Never
        # play a substitute or include parent results as candidate rows.
        row = origin[job][strength.LANES[0], 0]
        point = regular(original.root/'weights'/(row['sha']+'.pt')), row['sha']
        require(digest(point[0]) == point[1], 'Changed clock control parent')
        controls, _, cache = cold(app, GRIDS[job], point, zero['reference'], prior.lineup(row['games']), False)
        return {}, controls, set(cache)

    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = {j: pool.submit(verify, j) for j in GRIDS}
        pairs = {j: task.result() for j, task in tasks.items()}
    rows = {j: p[0] for j, p in pairs.items() if j in ages}
    controls = {j: p[1] for j, p in pairs.items()}
    repeated = json.loads(regular(prior.ROOT/'parent.json').read_bytes())
    require(repeated['deals'] == prior.GRIDS and set(GRIDS.values()).isdisjoint(prior.GRIDS.values()),
            'Repeated evaluation grids')
    for reference in (zero, repeated):
        prior.disjoint({j: p[2] for j, p in pairs.items()}, controls, reference['controls'])
    # E1376 uses a common end slot in memory. Publish the actual age
    # for each lane, including odd prefixes with unequal sibling ages.
    actual = {j: {(lane, ages[j][lane]): r for (lane, _), r in pairs[j][0].items()} for j in ages}
    header = dict(stage=stage, selection=pin, reference=zero['reference'], deals=GRIDS,
                  panels=prior.primary.compact(actual), controls=controls)
    if set(ages) != set(GRIDS):
        header['excluded_no_clock'] = sorted(set(GRIDS)-set(ages))
    target = ROOT/(stage+'.json')
    if play and not target.exists():
        save(target, header, exclusive=True)
    require(json.loads(regular(target).read_bytes()) == header, 'Changed budget results')
    return header, rows


def changes(rates, crossed, age, times):
    """No per-game normalization across unequal exposures."""
    pairs = [(arm, base) for arm in strength.ARMS for base in ('parent', 'hard_control')]
    pairs += [('paired', 'ordinary'), ('paired', 'single'), ('single', 'ordinary')]
    return dict(changes_pp={a+'_minus_'+b: strength.effect(rates[a]-rates[b], crossed) for a, b in pairs})


def report(*, ordinary=False):
    stages, evidence, controls = {}, {}, None
    for stage in prior.LABELS[:2] if ordinary else prior.LABELS:
        header, stages[stage] = evaluate(stage)
        require(controls is None or controls == header['controls'], 'Changed reference outcomes')
        controls = header['controls']
        evidence[stage] = digest(ROOT/(stage+'.json'))
    partial = ordinary or any(set(rows) != set(GRIDS) for rows in stages.values())
    if partial:
        groups = subset.join(stages)
        scores = subset.analyze(groups)
    else:
        groups = fork_replication.join(stages)
        scores = _bind(strength.analyze, contrast=changes)(groups, None, {})
    return dict(inputs=evidence, scores=scores, partial=partial,
                times=[] if ordinary else [json.loads(regular(budget.ROOT/f'wave{w}.json').read_bytes())
                                           for w in (0, 1)],
                caps={name: sum(len(g.capped) for grid in arm.values() for row in grid.values()
                                for g in row['games']) for name, arm in groups.items()})


def follow():
    field()
    ROOT.mkdir(exist_ok=True)
    with _claim(ROOT):
        # Let the eight block assignments release their CPU slots first.
        blocks = Path('.neural/turn-blocks-e1382')
        pending = [blocks/f'{device}{lane}-{shard}/complete.json'
                   for device in 'ab' for lane in (0, 1) for shard in (0, 1)]
        pending.append(prior.ROOT/'parent.json')
        for stage in prior.LABELS:
            pending.append(prior.milestone(stage))
            if stage.startswith('wave'):
                pending.append(budget.ROOT/(stage+'.json'))
            print('Waiting for', stage, flush=True)
            while any(not p.is_file() for p in pending):
                time.sleep(30)
            evaluate(stage, True)
            print('Verified', stage, digest(ROOT/(stage+'.json')), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    actions = cli.add_mutually_exclusive_group()
    actions.add_argument('--follow', action='store_true')
    actions.add_argument('--report', action='store_true')
    actions.add_argument('--ordinary', action='store_true')
    cli.add_argument('--cpu-mask', type=lambda v: int(v, 0))
    args = cli.parse_args()
    if os.environ.get('CUDA_VISIBLE_DEVICES') != '-1':
        cli.error('Use the CPU evaluator')
    if args.cpu_mask is not None:
        print(prior.panels.place_scorer(args.cpu_mask), flush=True)
    if args.follow:
        follow()
    elif args.report or args.ordinary:
        print(json.dumps(report(ordinary=args.ordinary), sort_keys=True, allow_nan=False))
    else:
        print(field().reference(), GRIDS, inputs('parent')[0])
