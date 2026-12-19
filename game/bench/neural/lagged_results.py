"""E392 paired Scratch rotations from complete local receipts. Never load model bytes.

From game/ run python -B bench/neural/lagged_results.py ATTEMPT [--controller LOG].
"""
import argparse
from dataclasses import replace
import json
from math import fsum
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import heads_replicates as heads
import lagged_plan as plan
from lagged_training import rotation_arms, training
from link_replicates import points
from panel_overlap_clock import _common, _span
from panel_pair_results import _hits, _load, checked_panel, inputs
from scorecard import FINAL, SIDES


def protocol_for(variant):
    key = {'--rotation-order': 'rotation', '--corp-lag-order': 'corp-lag'}[variant.option]
    return replace(plan.HORIZON, key=key, root=variant.target.name, exe=variant.exe, rounds=32,
                   seeds={k: v[0] for k, v in variant.pairs.items()}, manifest=variant.plan,
                   launch=variant.launch, arms=rotation_arms(key))


PROTOCOL = protocol_for(plan.SYMMETRIC)
CHECKPOINTS = (16, 32)


def _roles(files, protocol=PROTOCOL):
    """After training() checks each assignment against its seed, compare both arms."""
    rows = {}
    for arm in protocol.arms:
        rows[arm] = [json.loads(files[f'{arm}/{i:04d}.ready.json'])['log'][2]['rotation']
                     for i in range(protocol.rounds)]
    fields = ('roles_sha256', 'dispatch_sha256') if protocol.key == 'corp-lag' else ('roles_sha256',)
    assignments = {}
    for key in fields:
        values = [row[key] for row in rows['control']]
        require(values == [row[key] for row in rows['older']] and len(set(values)) == protocol.rounds,
                'Different or repeated frozen seat assignments')
        assignments[key] = values
    def exposure(n):
        return {arm: {seat: {k: sum(row['seats'][seat][k] for row in logs[:n])
                             for k in ('seats', 'rows', 'decisions', 'excluded')} for seat in SIDES}
                for arm, logs in rows.items()}
    return dict(assignments, cumulative={n: exposure(n) for n in CHECKPOINTS})


def _clock(files, study, order, clocks):
    """Intervals come from the coordinator. A resumed marker can be from a different host."""
    first, last = order
    schedule = [(first, 'direct'), (last, first+'-32'), (None, last+'-32'),
                (None, first+'-16'), (None, last+'-16')]
    runs, resumed = study['runs'], study['resumed']
    require([(r['arm'], r['panel_name']) for r in runs] == schedule, 'Wrong order of panels or training')
    windows = []
    previous = None
    for r in runs:
        arm, name = r['arm'], r['panel_name']
        wall = _span((r['start'], r['end']))
        unix = _span((r['unix_start'], r['unix_end']))
        require(unix[0] > 0 and abs(unix[1]-unix[0] - (wall[1]-wall[0])) < .1 and
                (previous is None or previous['end'] <= wall[0] and previous['unix_end'] <= unix[0]),
                'Invalid or overlapping coordinator windows')
        previous = r
        panel = _span(r['panel'], wall)
        result = dict(arm=arm, panel=name, panel_s=panel[1]-panel[0], train_s=0., overlap_s=0.)
        if arm:
            train = _span(r['train'], wall)
            marker = json.loads(files[arm+'/0000.ready.json'])
            peak = marker['log'][-1]['peak_MiB']
            require(peak == r['first_peak_MiB'] and train[0] <= panel[0], 'Wrong admission evidence')
            if resumed or peak > 16_384:
                require(train[1] <= panel[0], 'Panel overlaps restored or high-memory trainer')
            if not resumed:
                start = marker['segment']
                require(train[0] <= start and start+marker['wall_s'] <= panel[0]+1e-5
                        and start+clocks[arm][32] <= train[1]+1e-5, 'Trainer or admission outside window')
            result.update(train_s=train[1]-train[0], overlap_s=_common(train, panel), first_peak_MiB=peak)
        else:
            require('train' not in r and 'first_peak_MiB' not in r, 'Unexpected concurrent trainer')
        windows.append(result)
    if resumed:
        return None
    elapsed = runs[-1]['end'] - runs[0]['start']
    total = {k: fsum(row[k] for row in windows) for k in ('train_s', 'panel_s', 'overlap_s')}
    return dict(**total, elapsed_s=elapsed, windows=windows,
                panel_fraction_overlapped=total['overlap_s']/total['panel_s'])


def compare(panels, n, recorded, clocks, resumed, protocol=PROTOCOL):
    direct = panels['direct']
    arms = {a: panels[f'{a}-{n}'] for a in protocol.arms}
    expected = {a: list(heads.compare(direct, p)) for a, p in arms.items()}
    expected['paired'] = list(heads.compare(arms['control'], arms['older']))
    require(expected == recorded, 'Changed development contrast')
    initial = {a: list(heads.compare(direct, p, field=True)) for a, p in arms.items()}
    for i, diff in enumerate(heads.compare(arms['control'], arms['older'], field=True)):
        gains = {a: points(rows[i]) for a, rows in initial.items()}
        rates = None if resumed else {a: 3600 * gain['pp'] / clocks[a][n] for a, gain in gains.items()}
        yield dict(rounds=n, starts=n*432, seat=diff['seat'], opponent=diff['opponent'], games=diff['games'],
                   initial=initial['control'][i]['before'], control=diff['before'], older=diff['after'],
                   **points(diff), change_from_initial=gains, change_from_initial_pp_per_training_hour=rates)


def simulator_exception(name, files, hashes, resumed, protocol=PROTOCOL):
    """The E392 original launch pin alone no longer describes all of B."""
    if protocol.key == 'corp-lag':
        require('access-repair.json' not in files and 'access-repair.json' not in hashes,
                'Unexpected E423 simulator exception')
        return None
    from rotation_repair import evidence
    recorded = files.get('access-repair.json')
    if name == 'rotation-a':
        require(recorded is None, 'Unexpected simulator exception on A')
        return None
    expected = evidence()
    key = f"{expected['arm']}/{expected['iteration']:04d}"
    require(name == 'rotation-b' and resumed is True and recorded is not None
            and json.loads(recorded) == expected and expected['original'] == plan.SIM
            and hashes[key+'.json'] == expected['workload'], 'Missing or changed E403 simulator exception')
    return dict(expected, audit=hashes[key+'.audit.json'], checkpoint=hashes[key+'.pt'])


def trial(attempt, job, sha, slot, pins, *, variant=plan.SYMMETRIC):
    name, cache = job['name'], {}
    seed, order = variant.pairs[name]
    protocol = protocol_for(variant)
    files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, sha, cache_hashes=cache, extended=True)
    queue, exp, study = (json.loads(files[k+'.json']) for k in ('queue', 'experiment', 'study'))
    specs = inputs(name, slot, job['args'], queue, exp, files, hashes, pins, seed, order, protocol,
                   variant.workloads, worker=variant.worker)
    registrations = json.dumps([r['pairs'] for r in specs], separators=(',', ':')).encode()
    require(queue['simulator'] == variant.sim and digest(registrations) == plan.recent.REGISTRATIONS
            and len(cache) == len(FINAL) and set(study['changes']) == set(map(str, CHECKPOINTS)),
            'Changed simulator, registrations, cache or panels')
    runs, clocks, opening = training(files, hashes, queue, study, order, specs, seed, protocol)
    repair = simulator_exception(name, files, hashes, study['resumed'], protocol)
    roles = _roles(files, protocol)
    clock = _clock(files, study, order, clocks)
    for arm in runs.values():
        arm.pop('if_halved_hours_per_million', None)
        if study['resumed']:
            for k in ('games_per_hour', 'decisions_per_second', 'hours_per_million'):
                arm.pop(k)
    paths = {'direct': 'scratch.pt'}
    paths.update({f'{a}-{n}': f'{a}/{n-1:04d}.pt' for a in order for n in CHECKPOINTS})
    hits = {label: _hits(files, label, first='direct') for label in paths}
    panels = {label: checked_panel(files, cache, queue, label, queue['args'][0]+'/'+path, hashes[path], protocol)
              for label, path in paths.items()}
    deals = panels['direct'][1]
    require(len(deals) == len({tuple(d.families) for d in deals}) == 144
            and all(len({d.families[i] for d in deals}) == 12 for i in (0, 1)), 'Incomplete family grid')
    rows = []
    for n, exposure in roles['cumulative'].items():
        decisions = {a: sum(x['decisions'] for x in counts.values()) for a, counts in exposure.items()}
        for r in compare(panels, n, study['changes'][str(n)], clocks, study['resumed'], protocol):
            rates = {a: gain['pp']*1e6 / decisions[a] for a, gain in r['change_from_initial'].items()}
            rows.append(dict(r, change_from_initial_pp_per_million_learner_decisions=rates))
    load = attempt/'load.jsonl'
    samples = ({r['panel_name']: _load(load, slot, r) for r in study['runs']}
               if clock and load.is_file() else None)
    return dict(name=name, seed=seed, order=order, archive=sha, resumed=study['resumed'], training=runs,
                opening=opening, assignments=roles, seconds=clocks, clock=clock, samples=samples, rows=rows,
                controls=panels['direct'][0]['controls'], hits=hits, simulator_exception=repair,
                capped={k: sum(len(d.capped) for d in games) for k, (_, games) in panels.items()},
                checkpoints={k: hashes[p] for k, p in paths.items()})


def summarize(a, b, protocol=PROTOCOL):
    require(a['checkpoints']['direct'] == b['checkpoints']['direct']
            and a['opening']['rollout'] != b['opening']['rollout']
            and set(a['assignments']['roles_sha256']).isdisjoint(b['assignments']['roles_sha256'])
            and all(a['controls'][k] != b['controls'][k] for k in FINAL), 'Unmatched parent or repeated seed')
    if protocol.key == 'corp-lag':
        require(set(a['assignments']['dispatch_sha256']).isdisjoint(b['assignments']['dispatch_sha256']),
                'Repeated Corp-only dispatch')
    summary = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        key = {k: x[k] for k in ('rounds', 'seat', 'opponent', 'games')}
        require(all(y[k] == v for k, v in key.items()), 'Different paired panels')
        if x['opponent'] in ('transfer', 'hard', 'medium+guarded'):
            pp = [x['pp'], y['pp']]
            summary.append(dict(**key, paired_pp=pp, mean_pp=fmean(pp)))
    detail = ('The rival acts only for excluded Corps. Excluded Runners use the current actor. '
              'Both exclusions apply to both PPO passes.' if protocol.key == 'corp-lag' else
              'E392 B used the E403 root-access repair on older update 13 only. Treat B as a repaired replication.')
    return dict(repeats=[a, b], summary=summary,
                note='Older minus control. Paired intervals cover openings within a seed. '
                     'Means weight seeds equally. Medium+guarded excludes Past. Hard is separate. '
                     'Overlap measures host process windows and cannot establish a speedup. '
                     'Restored pairs omit timing comparisons. ' + detail)


def report(attempt, controller=None, *, variant=plan.SYMMETRIC):
    protocol = protocol_for(variant)
    jobs, pins = heads.plan(attempt.parent, study=protocol)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=protocol)
    repeats = [trial(attempt, j, receipts[j['name']], i, pins, variant=variant)
               for i, j in enumerate(jobs)]
    return summarize(*repeats, protocol=protocol)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
