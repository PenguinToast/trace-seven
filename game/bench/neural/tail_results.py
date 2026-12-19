"""E455. Verify two matched sparse training pairs without loading model bytes.

From game/: python -B bench/neural/tail_results.py ATTEMPT [--controller LOG]
The training seed and complete chance schedule repeat within each device.
The tail treatment changes action sampling, never the development panels.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
from link_replicates import points
import ordered_learner
from scorecard import FINAL, TRANSFER
import window_results


SEEDS = {'tail-a': (647, 647), 'tail-b': (653, 653)}


def protocol():
    import tail_plan as plan
    require(plan.ROUNDS == 40 and list(plan.SEEDS.items()) == list(SEEDS.items())
            and plan.TREATMENT == {'tail-a': 1, 'tail-b': 0}
            and set(plan.WORKLOADS) == {f'{k}-{i}' for k in SEEDS for i in (0, 1)}
            and len(set(plan.WORKLOADS.values())) == 2
            and all(plan.WORKLOADS[k+'-0'] == plan.WORKLOADS[k+'-1'] for k in SEEDS)
            and all(re.fullmatch('[0-9a-f]{64}', s) for s in plan.WORKLOADS.values())
            and digest(Path(ordered_learner.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['ordered_learner.py'], 'Changed paired schedules or ordered PPO verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def contrasts(panels, control, tail):
    """Count individual flips and candidate caps. Cluster intervals by opening."""
    for n in (16, 40):
        old, new = (panels[f'{lane}-{n}'] for lane in (control, tail))
        for row in heads.compare(old, new, field=True):
            seat, opponent = row['seat'], row['opponent']
            rivals = {'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}.get(opponent, (opponent,))
            keys = [('net', r) if seat == 'corp' else (r, 'net') for r in rivals]
            flips = [int(b.winners[k] == seat) - int(a.winners[k] == seat)
                     for a, b in zip(old[1], new[1], strict=True) for k in keys]
            caps = [sum(k in deal.capped for deal in games for k in keys) for _, games in (old, new)]
            yield dict(update=n, seat=seat, opponent=opponent, games=row['games'], openings=len(old[1]),
                       control=row['before'], tail=row['after'], gains=flips.count(1), losses=flips.count(-1),
                       control_caps=caps[0], tail_caps=caps[1], **points(row))


def detail(files, panels, *, slot):
    """Run after the standard curve reader verifies logs, repairs and panels."""
    from queue_tail import verify_timer
    control, tail = base.LANES[slot], base.LANES[1-slot]
    require(files['lane0-workload.json'] == files['lane1-workload.json'], 'Unmatched chance streams')
    training, first, repaired = {}, [], set()
    for label, lane in (('control', control), ('tail', tail)):
        times = dict(native_s=0., recovery_s=0., audit_s=0.)
        calls, repairs = [0, 0, 0], []
        for i in range(40):
            key = f'{lane}/{i:04d}'
            log = json.loads(files[key+'.ready.json'])['log']
            timer = log[-1]
            verify_timer(timer, label == 'tail')
            require(not any({'tail_policy', 'tail_calls'} & r.keys() for r in log[:-1]),
                    key+' duplicate tail diagnostics')
            calls = [x+y for x, y in zip(calls, timer['tail_calls'], strict=True)]
            audit, = (r for r in log if 'verified' in r)
            for k in times:
                times[k] += audit[k]
            if audit['replayed']:
                repairs.append(dict(update=i+1, replayed=audit['replayed'], disputed=audit['disputed'],
                                    recovery_s=audit['recovery_s']))
            if i == 0:
                repaired.update(audit['replayed'])
                first.append(json.loads(files[key+'.choices.json']))
        training[label] = dict(lane=lane, calls=calls, repairs=repairs, **times)
    changed = sum(a != b and i not in repaired for i, (a, b) in enumerate(zip(*first, strict=True)))
    require(changed > 0, 'No distinct opening actions outside repairs')
    return dict(training=training, opening_changed_unrepaired=changed,
                rows=list(contrasts(panels, control, tail)))


def summarize(devices):
    a, b = devices
    require(all((d['slot'], d['job'], d['seeds']) == (i, name, SEEDS[name])
                for i, (d, name) in enumerate(zip(devices, SEEDS, strict=True)))
            and a['initial'] == b['initial']
            and len({v for d in devices for k in ('midpoints', 'endpoints') for v in d[k].values()}) == 8
            and all(len({o[k] for d in devices for o in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior'))
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Unexpected device order, transfer, repeated streams or evaluation grids')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        count = sum(d['totals']['games'] for d in devices)
        decisions = sum(lane['decisions'] for d in devices for lane in d['training'].values())
        pooled = dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds)
    summary = []
    for x, y in zip(a['detail']['rows'], b['detail']['rows'], strict=True):
        columns = ('update', 'seat', 'opponent', 'games')
        require(all(x[k] == y[k] for k in columns), 'Unmatched evaluation comparisons')
        summary.append(dict(update=x['update'], seat=x['seat'], opponent=x['opponent'],
                            by_grid_pp=[x['pp'], y['pp']], mean_pp=(x['pp']+y['pp'])/2))
    return dict(devices=devices, pooled=pooled, summary=summary, games_per_arm={'16': 6912, '40': 17280},
                note='detail.rows compares tail minus control at the same age. Wins, gains, losses and caps '
                     'count individual games. Paired 95% intervals cluster by opening within each grid. '
                     'No across-seed interval. Device rows separately compare update 40 minus 16. '
                     'Child phase times overlap. Pooled training excludes panels and restarted runs. '
                     'Five measured checkpoints per device, 76 earlier commitments only.')


# Captured from the resumed worker and verified against its live job log.
# The archive has to reproduce this commit even if both log and tape change.
REPAIRED_MARKER = '40d3f7c4e0914e69d417e8b1372e8fabc900182cd3bc633d3d25a3fb7a899677'


def _terminal(path, job, files, hashes):
    omitted = window_results.terminal(path, job, files, hashes)
    if job['name'] == 'tail-b':
        import tail_repair
        study = json.loads(files['study.json'])
        clock = study['clock']
        starts = [run['start_iteration'] for run in clock['runs']]
        require(study['resumed'] is True and starts == tail_repair.STARTS,
                'Expected E477 resume at the original 37 commits')
        # The two workers stamp the same coordinator start on every new
        # receipt. Check the boundary against both original marker streams.
        for lane, start in zip(base.LANES, starts, strict=True):
            previous, current = (json.loads(files[f'{lane}/{i:04d}.ready.json'])['segment']
                                 for i in (start-1, start))
            require(previous != current == clock['start'], 'Changed E477 segment boundary')
        repair = tail_repair.verify_archive(path, files)
        require(repair['marker_sha256'] == REPAIRED_MARKER, 'Changed live E477 commit')
        require(repair['job_sha256'] == digest(window_results.canonical(job)), 'Wrong E477 repair job')
    return omitted


def report(attempt, controller=None):
    import tail_plan as plan
    from ordered_curve_results import coverage
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, j, receipts[j['name']], i, pins, plan, spec,
                                  scripts=plan.SCRIPTS, coverage=coverage, window_check=_terminal,
                                  matched=True, detail=partial(detail, slot=i)) for i, j in enumerate(jobs)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
