"""E844. Measure the primary upload crossover on four independent Scratch streams.

Use a verified terminal pair. A resumed worker contributes to the development
curves and training counts only. Read the original action tapes, including
any replaced by the TypeScript referee, separately for the upload clock.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from math import fsum, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results as base
from dual_report import digest, require
import group_results
import heads_replicates as heads
from ordered_curve_results import coverage
import shared_results
import stock_gate
import stream_plan as plan
from window_results import terminal


def protocol():
    import ordered_learner
    import shared_epoch
    import span_parents
    import stream_epoch

    require(plan.TARGET.name == 'cloud-stream-e844' and plan.ROUNDS == 40
            and tuple(plan.SEEDS) == plan.CROSSOVER.jobs == ('stream-a', 'stream-b')
            and plan.SEEDS == plan.adapter.SEEDS and len({s for p in plan.SEEDS.values() for s in p}) == 4
            and plan.PARENTS == {k: plan.adapter.PARENTS[k]['checkpoint'] for k in plan.SEEDS}
            and plan.WORKLOADS == plan.adapter.WORKLOADS and len(set(plan.WORKLOADS.values())) == 4
            and plan.REGISTRATIONS == plan.source.REGISTRATIONS, 'Unexpected stream assignment')
    for module in (ordered_learner, shared_epoch, span_parents, stream_epoch, plan.adapter):
        path = Path(module.__file__)
        require(digest(path.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[path.name],
                'Changed stream verification code')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def rates(groups):
    """Weight by actual GPU-seconds. Require opposite orders on the two GPUs."""
    require(tuple(groups) in ((0,), (1,), (0, 1)), 'Missing or repeated worker')
    modes = {'stock': [], 'indexed': []}
    for device, blocks in groups.items():
        require(len(blocks) == 8, 'Incomplete upload crossover')
        for i, row in zip(range(8, 40, 4), blocks, strict=True):
            require(row['start'] == i and row['indexed'] is stock_gate.enabled(device, i)
                    and row['games'] == 8*432 and row['interior_games'] == 6*432
                    and 0 < row['interior_s'] < row['seconds'] and isfinite(row['seconds']),
                    'Wrong upload block')
            modes['indexed' if row['indexed'] else 'stock'].append(row)
    totals = {}
    for mode, rows in modes.items():
        duration = fsum(r['seconds'] for r in rows)
        inside = fsum(r['interior_s'] for r in rows)
        games = sum(r['games'] for r in rows)
        count = sum(r['interior_games'] for r in rows)
        totals[mode] = dict(games=games, seconds=duration, games_h=3600*games/duration,
                            interior_games=count, interior_s=inside, interior_games_h=3600*count/inside)
    return dict(totals, **{k+'_ratio': totals['indexed'][k]/totals['stock'][k]
                           for k in ('games_h', 'interior_games_h')})


def detail(files, panels, *, slot):
    name = plan.CROSSOVER.jobs[slot]
    study = json.loads(files['study.json'])
    fits = {lane: group_results.training(files, seed, lane, .003, adapter=plan.adapter)
            for lane, seed in zip(base.LANES, plan.SEEDS[name], strict=True)}
    uploads = None
    if study['resumed']:
        plan.CROSSOVER.verify_archive(name, files)
    else:
        blocks = plan.CROSSOVER.blocks(name, files, study['clock'])
        uploads = dict(blocks=blocks, **rates({slot: blocks}))
    return dict(training=fits, gates=shared_results.gate_times(study), uploads=uploads)


def summarize(devices):
    require([d['job'] for d in devices] == list(plan.SEEDS)
            and all(d['initial'] == plan.PARENTS[d['job']] for d in devices)
            and len({v for d in devices for t in ('midpoints', 'endpoints') for v in d[t].values()}) == 8
            and all(len({s[k] for d in devices for s in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior'))
            and all(devices[0]['controls'][k] != devices[1]['controls'][k] for k in base.FINAL),
            'Repeated stream or changed parent')
    games = sum(l['games'] for d in devices for l in d['training'].values())
    require(games == 69120, 'Incomplete stream training')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = fsum(d['totals']['seconds'] for d in devices)
        elapsed = fsum(d['totals']['through_panels_s'] for d in devices)
        choices = sum(l['decisions'] for d in devices for l in d['training'].values())
        pooled = dict(games=games, gpu_seconds=seconds, games_per_gpu_hour=3600*games/seconds,
                      decisions=choices, decisions_per_gpu_second=choices/seconds,
                      through_panels_gpu_seconds=elapsed, through_panels_games_h=3600*games/elapsed,
                      uploads=rates({d['slot']: d['detail']['uploads']['blocks'] for d in devices}))
    return dict(devices=devices, pooled=pooled, games_per_seed={'16': 6912, '40': 17280},
                note='Each learner used both upload paths. Strength describes the complete recipe. '
                     'Block rates exclude the first eight updates per lane. The interior also excludes '
                     'the first pair after each boundary. Full training rates include every update.')


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, job, receipts[job['name']], i, pins, plan, spec, grouped=True,
                                  scripts=plan.SCRIPTS, coverage=partial(coverage, streamed=True),
                                  window_check=terminal, matched=False, detail=partial(detail, slot=i))
                      for i, job in enumerate(jobs)])


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
