"""E1387. Fresh unaided games within the E1386 device limits.

Use fork_time_panels.py --follow under the E1375 CPU environment.
Use --report after completion to rebuild the paired comparisons.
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
        for job in strength.JOBS:
            choice = windows[job]['chosen']
            require(choice is not None, 'Incomplete timing comparison for '+job)
            ages[job] = choice['updates']
            for lane, sha in choice['checkpoints'].items():
                if choice['count'] == budget.TOTAL:
                    require(points[job, lane][1] == sha, 'Changed endpoint')
                else:
                    points[job, lane] = regular(budget.ROOT/'weights'/(sha+'.pt')), sha
                require(digest(points[job, lane][0]) == sha and sha != app.plan.PAST_SHA,
                        'Unexpected selected checkpoint')
        pin = digest(path)
    require(len({v[1] for v in points.values()}) == 4, 'Repeated selection')
    return pin, points, origin, ages


def evaluate(stage, play=False):
    app = field()
    pin, points, origin, ages = inputs(stage)
    original = prior.panels.study(traverse=True)
    zero = prior.redraw.pinned(original.root/'through-0.json', prior.primary.fork_assignment.START)
    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = {j: pool.submit(grid, app, j, stage, points, origin, zero['reference'], play) for j in GRIDS}
        pairs = {j: task.result() for j, task in tasks.items()}
    rows = {j: p[0] for j, p in pairs.items()}
    controls = {j: p[1] for j, p in pairs.items()}
    repeated = json.loads(regular(prior.ROOT/'parent.json').read_bytes())
    require(repeated['deals'] == prior.GRIDS and set(GRIDS.values()).isdisjoint(prior.GRIDS.values()),
            'Repeated evaluation grids')
    for reference in (zero, repeated):
        prior.disjoint({j: p[2] for j, p in pairs.items()}, controls, reference['controls'])
    # E1376 uses a common end slot in memory. Publish the actual age
    # for each lane, including odd prefixes with unequal sibling ages.
    actual = {j: {(lane, ages[j][lane]): r for (lane, _), r in pairs[j][0].items()} for j in GRIDS}
    header = dict(stage=stage, selection=pin, reference=zero['reference'], deals=GRIDS,
                  panels=prior.primary.compact(actual), controls=controls)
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


def report():
    stages, evidence, controls = {}, {}, None
    for stage in prior.LABELS:
        header, stages[stage] = evaluate(stage)
        require(controls is None or controls == header['controls'], 'Changed reference outcomes')
        controls = header['controls']
        evidence[stage] = digest(ROOT/(stage+'.json'))
    groups = fork_replication.join(stages)
    analyze = _bind(strength.analyze, contrast=changes)
    return dict(inputs=evidence, scores=analyze(groups, None, {}),
                times=[json.loads(regular(budget.ROOT/f'wave{w}.json').read_bytes()) for w in (0, 1)],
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
    cli.add_argument('--cpu-mask', type=lambda v: int(v, 0))
    args = cli.parse_args()
    if os.environ.get('CUDA_VISIBLE_DEVICES') != '-1':
        cli.error('Use the CPU evaluator')
    if args.cpu_mask is not None:
        print(prior.panels.place_scorer(args.cpu_mask), flush=True)
    if args.follow:
        follow()
    elif args.report:
        print(json.dumps(report(), allow_nan=False))
    else:
        print(field().reference(), GRIDS, inputs('parent')[0])
