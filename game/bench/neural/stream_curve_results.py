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


def rates(groups, *, treatment='indexed', enabled=stock_gate.enabled):
    """Weight by actual GPU-seconds. Require opposite orders on the two GPUs."""
    require(tuple(groups) in ((0,), (1,), (0, 1)), 'Missing or repeated worker')
    modes = {'stock': [], treatment: []}
    for device, blocks in groups.items():
        require(len(blocks) == 8, 'Incomplete upload crossover')
        for i, row in zip(range(8, 40, 4), blocks, strict=True):
            require(row['start'] == i and row[treatment] is enabled(device, i)
                    and row['games'] == 8*432 and row['interior_games'] == 6*432
                    and 0 < row['interior_s'] < row['seconds'] and isfinite(row['seconds']),
                    'Wrong upload block')
            modes[treatment if row[treatment] else 'stock'].append(row)
    totals = {}
    for mode, rows in modes.items():
        duration = fsum(r['seconds'] for r in rows)
        inside = fsum(r['interior_s'] for r in rows)
        games = sum(r['games'] for r in rows)
        count = sum(r['interior_games'] for r in rows)
        totals[mode] = dict(games=games, seconds=duration, games_h=3600*games/duration,
                            interior_games=count, interior_s=inside, interior_games_h=3600*count/inside)
    return dict(totals, **{k+'_ratio': totals[treatment][k]/totals['stock'][k]
                           for k in ('games_h', 'interior_games_h')})


def detail(files, panels, *, slot, plan=plan, measure=rates, comparison='uploads'):
    name = plan.CROSSOVER.jobs[slot]
    study = json.loads(files['study.json'])
    fits = {lane: group_results.training(files, seed, lane, .003, adapter=plan.adapter)
            for lane, seed in zip(base.LANES, plan.SEEDS[name], strict=True)}
    uploads = None
    if study['resumed']:
        plan.CROSSOVER.verify_archive(name, files)
    else:
        blocks = plan.CROSSOVER.blocks(name, files, study['clock'])
        uploads = dict(blocks=blocks, **measure({slot: blocks}))
    return dict(training=fits, gates=shared_results.gate_times(study), **{comparison: uploads})


def summarize(devices, *, plan=plan, measure=rates, comparison='uploads'):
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
                      **{comparison: measure({d['slot']: d['detail'][comparison]['blocks'] for d in devices})})
    return dict(devices=devices, pooled=pooled, games_per_seed={'16': 6912, '40': 17280},
                note=('Each learner used both upload paths. ' if comparison == 'uploads' else
                      'All primary frames were indexed. Both staging paths ran on each learner. ') +
                     'Strength describes the complete recipe. '
                     'Block rates exclude the first eight updates per lane. The interior also excludes '
                     'the first pair after each boundary. Full training rates include every update.')


def progress(attempt, *, plan=plan, protocol=protocol):
    """Read completed updates in each published sparse prefix exactly once.

    The child wall clocks have a common coordinator origin only within
    a segment. Suppress pace after a restart. This is a progress signal,
    not the terminal archive, overlap or strength verdict.
    """
    import published_window
    import stream_epoch
    spec = protocol()
    jobs, _ = heads.plan(attempt.parent, study=spec)
    result = {}
    for job in jobs:
        name = job['name']
        if not (attempt/(name+'.tar.gz')).exists():
            continue
        files, manifest, sha = published_window.read(attempt, job)
        count = manifest['count']
        require(manifest['initial'] == plan.PARENTS[name] and 0 < count <= 80,
                'Wrong published parent or update count')
        rows = []
        for j in range(count):
            slot, i = j % 2, j // 2
            lane = base.LANES[slot]
            record = json.loads(files[f'{lane}/{i:04d}.ready.json'])
            tag = plan.CROSSOVER.verify_marker(record, name, lane, i)
            log = record['log']
            checked = stream_epoch.verify(log)
            timer = log[-1]
            audit, = (entry for entry in log if 'verified' in entry)
            active = log[-4]['decisions']
            key = f'{name}-{slot}'
            workload = digest(files[lane+'-workload.json'])
            expected = plan.adapter.assignment(plan.SEEDS[name][slot], lane, workload)
            require(plan.WORKLOADS[key] == workload and timer['warm_rate'] == expected
                    and timer['shared']['device'] == 'cuda' and len(checked['passes']) == 2
                    and audit['verified'] == 432 and audit['streamed'] is True
                    and log[-3]['ppo']['choices'] == log[-2]['ppo']['choices'] == active > 0,
                    'Changed prefix receipt')
            arena = tag['arena']
            rows.append(dict(segment=record['segment'], wall=record['wall_s'], decisions=active,
                             disputes=len(audit['disputed']), replays=len(audit['replayed']),
                             batches=arena['batches'], primary=arena['neural_steps'],
                             uploaded=arena['upload_bytes'], indexed=tag['indexed'], stage=record.get('stage')))
        result[name] = dict(archive=sha, terminal=manifest['terminal'], **prefix_totals(rows))
        if any(r['stage'] is not None for r in rows):
            require(all(r['indexed'] and r['stage'] is not None for r in rows), 'Inconsistent descriptor study')
            result[name]['stage'] = {key: sum(r['stage'][key] for r in rows)
                                     for key in ('carry', 'fallback', 'frames', 'rows')}
    return result


def prefix_totals(rows):
    totals = {k: sum(r[k] for r in rows) for k in ('decisions', 'disputes', 'replays')}
    modes = {}
    for mode in (False, True):
        selected = [r for r in rows if r['indexed'] is mode]
        if selected:
            primary = sum(r['primary'] for r in selected)
            modes['indexed' if mode else 'stock'] = dict(
                updates=len(selected), primary=primary, mean_batch=primary/sum(r['batches'] for r in selected),
                upload_bytes_per_primary=sum(r['uploaded'] for r in selected)/primary)
    pace = None
    games = 432*len(rows)
    if len({r['segment'] for r in rows}) == 1:
        require(all(isfinite(r['wall']) and r['wall'] > 0 for r in rows), 'Invalid prefix clock')
        # Adjacent saves may be close. Use the last child elapsed time
        # across the two overlapping processes, never their sum.
        wall = max(r['wall'] for r in rows)
        pace = dict(games_h=3600*games/wall, decisions_s=totals['decisions']/wall, wall_s=wall)
    return dict(games=games, updates=len(rows), pace=pace, uploads=modes, **totals)


def strength(result, panels, midpoints, seeds):
    """Pair two children and all their rivals inside each actual opening."""
    import span_growth
    import switch_results as schedule
    from scorecard import SIDES, paired
    rows = []
    for seat in SIDES:
        for group, rivals in schedule.GROUPS.items():
            parts = [r for d in result['devices'] for r in d['rows']
                     if r['seat'] == seat and r['opponent'] == group]
            require([r['seed'] for r in parts] == [s for pair in seeds.values() for s in pair]
                    and all(r['games'] == 144*len(rivals) for r in parts), 'Incomplete independent grids')
            wins = {key: sum(r[key] for r in parts) for key in ('direct', 'at16', 'at40')}
            controls = sum(paired(panels[job]['direct'][1], seat, rivals)['hard_wins'] for job in seeds)
            rows.append(dict(seat=seat, opponent=group, games=sum(r['games'] for r in parts),
                             hard_control=2*controls, **wins))
    return span_growth.growth(dict(result, summary=rows), panels, midpoints,
                              study=schedule, seeds_by_job=seeds)


def report(attempt, controller=None, *, plan=plan, protocol=protocol, measure=rates, comparison='uploads',
           growth=False):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    panels_by_job, midpoints = {}, {}

    def capture(files, panels, *, slot):
        if growth:
            name = jobs[slot]['name']
            panels_by_job[name] = panels
            midpoints[name] = max(json.loads(files[f'{lane}/0015.ready.json'])['wall_s'] for lane in base.LANES)
        return detail(files, panels, slot=slot, plan=plan, measure=measure, comparison=comparison)

    devices = [base.device(attempt, job, receipts[job['name']], i, pins, plan, spec, grouped=True,
                           scripts=plan.SCRIPTS, coverage=partial(coverage, streamed=True),
                           window_check=terminal, matched=False, detail=partial(capture, slot=i))
               for i, job in enumerate(jobs)]
    result = summarize(devices, plan=plan, measure=measure, comparison=comparison)
    if growth:
        result['growth'] = strength(result, panels_by_job, midpoints, plan.SEEDS)
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    group = cli.add_mutually_exclusive_group()
    group.add_argument('--controller', type=Path)
    group.add_argument('--growth', action='store_true', help='Cluster playing strength by opening across siblings')
    group.add_argument('--progress', action='store_true', help='Read published training prefixes only')
    args = cli.parse_args()
    value = progress(args.attempt) if args.progress else report(args.attempt, args.controller, growth=args.growth)
    print(json.dumps(value, allow_nan=False))
