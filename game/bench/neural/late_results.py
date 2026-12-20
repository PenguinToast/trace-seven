"""E834. Compare delayed Scratch conversion with the four E449 curves.

From game/ run python -IB bench/neural/late_results.py ATTEMPT. The operator
verifies committed results without deserializing weights. E833 authenticates
the early endpoints. The pinned E834 worker checks fresh AdamW ages.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
import late_comparison as early
import late_origins
import late_plan as plan
from ordered_curve_results import coverage
import queue_late as worker
from scorecard import FINAL, SIDES, TRANSFER, paired
import window_results


GROUPS = {**{name: (name,) for name in FINAL}, 'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}


def protocol():
    spec = window_results.protocol()
    require(plan.TARGET.name == 'cloud-late-e834' and plan.ROUNDS == spec.rounds == 40
            and plan.REFERENCE == spec.reference and plan.EXE == spec.exe
            and worker.CONTROLS == {'late-a': 'window-a', 'late-b': 'window-b'}
            and tuple(plan.SEEDS) == tuple(worker.CONTROLS), 'Changed late protocol')
    for job, old in worker.CONTROLS.items():
        require(plan.SEEDS[job] == spec.seeds[old] and worker.DEALS[job] == old+'-dev',
                'Changed late deal grid or seeds')
        for i, seed in enumerate(plan.SEEDS[job]):
            pin = early.CONTROLS[f'{old}-{i}']
            require(seed == pin['seed'] and plan.WORKLOADS[f'{job}-{i}'] == pin['workload']
                    and plan.PARENTS[job] == late_origins.PARENTS[pin['origin']]['checkpoint'],
                    'Changed delayed parent or schedule')
    return replace(spec, root=plan.TARGET.name, seeds=plan.SEEDS, manifest=plan.PLAN, launch=plan.LAUNCH)


def archived_panels():
    """Reopen only signed-off E449 data. Reuse its training proof and rescore every game."""
    attempt = early.ATTEMPT
    raw = late_origins.regular(attempt.parent/'window.verified.json').read_bytes()
    require(digest(raw) == early.REPORT, 'Changed E449 result')
    devices = json.loads(raw)['devices']
    spec = window_results.protocol()
    jobs, _ = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    panels = {}
    for device, job in zip(devices, jobs, strict=True):
        name = job['name']
        cache = {}
        require(device['job'] == name and device['archive'] == receipts[name] == early.ARCHIVES[name],
                'Unverified E449 archive')
        for i in range(2):
            early.check_lane(device, f'{name}-{i}')
        files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], cache_hashes=cache,
                                           extended=True, curve=True)
        queue = json.loads(files['queue.json'])
        require(queue['args'] == job['args'][1:] and queue['past'] == worker.PAST_SHA
                and {k: hashes[k] for k in base.PATHS.values()} == device['window']['measured'],
                'Changed E449 scored inputs')
        panels[name] = {label: base.checked_panel(files, cache, queue, label, job['args'][1]+'/'+path,
                                                 hashes[path], spec) for label, path in base.PATHS.items()}
        device['cache'] = cache
        del files
    return devices, panels


def paired_rows(before, after):
    """Report late minus early on identical controls, decks and opening indices."""
    rows = []
    for change in heads.compare(before, after, field=True):
        seat, group = change['seat'], change['opponent']
        rivals = GROUPS[group]
        keys = [('net', r) if seat == 'corp' else (r, 'net') for r in rivals]
        flips = [(a.winners[k] == seat, b.winners[k] == seat)
                 for a, b in zip(before[1], after[1], strict=True) for k in keys]
        wins = paired(before[1], seat, rivals)
        rows.append(dict(seat=seat, opponent=group, games=change['games'], early=change['before'],
                         late=change['after'], hard_control=wins['hard_wins'], **base.points(change),
                         gains=flips.count((False, True)), losses=flips.count((True, False))))
    return rows


def comparison(files, panels, *, name, archived):
    old = worker.CONTROLS[name]
    before = archived[old]
    require(before.keys() == panels.keys() == base.PATHS.keys(), 'Incomplete matched panels')
    direct = paired_rows(before['direct'], panels['direct'])
    lanes = {}
    for i, lane in enumerate(base.LANES):
        key = f'{old}-{i}'
        pin = early.CONTROLS[key]
        require(digest(files[lane+'-workload.json']) == pin['workload'], 'Mismatched E449 chance stream')
        contrasts = {}
        for n in (16, 40):
            label = f'{lane}-{n}'
            contrasts[str(n)] = paired_rows(before[label], panels[label])
        families = {seat: {group: family_effects(panels[lane+'-40'][1], before[lane+'-40'][1],
                                                      seat, GROUPS[group])
                           for group in ('hard', 'medium+guarded')} for seat in SIDES}
        lanes[lane] = dict(control=key, seed=pin['seed'], workload=pin['workload'], origin=pin['origin'],
                           early_checkpoint=pin['checkpoint'], early_adam_steps=pin['adam_steps'],
                           contrasts=contrasts, families=families)
    return dict(early_job=old, early_archive=early.ARCHIVES[old], deals=worker.DEALS[name],
                direct=direct, lanes=lanes)


def check_cache(new, old):
    """Even the first panel must use all four original reference records."""
    per_panel = heads.GAMES * (2*len(FINAL)-1)
    require(len(old['cache']) == len(FINAL) and new['cache'] == old['cache']
            and new['controls'] == old['controls']
            and new['hits'] == dict.fromkeys(base.PATHS, per_panel), 'Incomplete or changed E449 controls')
    return dict(sha256=old['cache'], records=len(old['cache']), panels=len(base.PATHS),
                games_per_panel=per_panel, total_hits=sum(new['hits'].values()))


def summarize(devices, previous):
    def checkpoints(runs):
        return {sha for d in runs for group in ('measured', 'omitted_commitments')
                for sha in d['window'][group].values()}

    weights = checkpoints(devices)
    require(len(weights) == 162 and not weights.intersection(checkpoints(previous) | {worker.PAST_SHA})
            and all(len({r[k] for d in devices for r in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior')), 'Repeated policy or training stream')
    ledger = {}
    for new, old in zip(devices, previous, strict=True):
        require(worker.CONTROLS[new['job']] == old['job'] and list(new['seeds']) == list(old['seeds'])
                and new['initial'] == plan.PARENTS[new['job']]
                and all(t['games'] == 17280 and t['epochs'] == 2 for t in new['training'].values()),
                'Changed starting weights or compact dose')
        ledger[new['job']] = check_cache(new, old)
    require(len({k for d in devices for k in d['cache']}) == 8, 'Repeated E449 cache key')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        count = sum(d['totals']['games'] for d in devices)
        decisions = sum(t['decisions'] for d in devices for t in d['training'].values())
        pooled = dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds)
    return dict(devices=devices, pooled=pooled, early_report=early.REPORT, control_ledger=ledger,
                games_per_seed={'16': 6912, '40': 17280},
                note='Detail compares E834 minus archived E449, with 32,768 extra full-model games before '
                     'equal compact training. Each pair of optimizer seeds shares one late origin and one '
                     '144-opening development grid. Intervals are paired within seed only. Device rows '
                     'measure learning within E834. Pooled timing excludes panels and historical games.')


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    require(pins[plan.PAST] == worker.PAST_SHA and len(jobs) == 2, 'Wrong E834 jobs or frozen rival')
    previous, archived = archived_panels()
    devices = [base.device(attempt, job, receipts[job['name']], i, pins, plan, spec, scripts=worker.SCRIPTS,
                           coverage=coverage, window_check=window_results.terminal,
                           detail=partial(comparison, name=job['name'], archived=archived))
               for i, job in enumerate(jobs)]
    return summarize(devices, previous)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
