"""E423 GPU activity on the original, uninterrupted two-device deployment.

From game/ run python -B bench/neural/rotation_activity.py ATTEMPT VERIFIED_JSON
with the local corp_lag_results report. No model deserialization.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from corp_lag_results import PROTOCOL, plan, rotation
from dual_report import require
import heads_replicates as heads
from panel_overlap_clock import _common, _span


def trace(header, rows, deployed, attempt):
    ids = header['devices']
    require(deployed == dict(key=PROTOCOL.launch, devices=ids, attempt=attempt.name)
            and len(set(ids)) == len(ids) == 2 and header['interval'] == 2
            and 0 < header['start_unix'] < math.inf and rows[-1].get('end') == 'stop'
            and all('error' not in r for r in rows), 'Incomplete deployment trace')
    identity, = (r['identity'] for r in rows if 'identity' in r)
    require(set(identity) == set(ids) and len({r['index'] for r in identity.values()}) == 2
            and all(identity[k]['uuid'] == k and '4090' in identity[k]['name'] for k in ids),
            'Wrong monitor identities')
    ticks = [r for r in rows if 'gpu' in r]
    require(ticks and all(0 <= r['t'] < math.inf for r in rows)
            and all(a['t'] <= b['t'] for a, b in zip(rows, rows[1:]))
            and all(0 < b['t']-a['t'] < 4 for a, b in zip(ticks, ticks[1:]))
            and all(set(r['gpu']) == set(ids) and all(0 <= x['util_pct'] <= 100 for x in r['gpu'].values())
                    for r in ticks), 'Invalid GPU samples')
    return [[(r['t'], r['gpu'][k]['util_pct']) for r in ticks] for k in ids]


def schedule(files, verified, order):
    study = json.loads(files['study.json'])
    require(study['resumed'] is verified['resumed'] is False, 'Cannot attribute a resumed clock')
    updates, clocks = [], {}
    for r in study['runs']:
        arm = r['arm']
        if not arm:
            continue
        segment, previous = None, 0.
        clocks[arm] = {}
        for i in range(32):
            marker = json.loads(files[f'{arm}/{i:04d}.ready.json'])
            if i == 0:
                segment = marker['segment']
            wall, log = marker['wall_s'], marker['log']
            timer, update = log[-1], log[2]
            require(segment == marker['segment'] and update['iteration'] == i and update['games'] == 432
                    and len(timer['epochs_s']) == 2 and 0 < timer['total_s'] <= wall-previous+1e-5
                    and math.isclose(sum(timer['epochs_s']) + sum(timer[k] for k in
                        ('rollout_s', 'credit_s', 'staging_s', 'save_s')), timer['total_s'], abs_tol=1e-5),
                    'Changed update clock or restart')
            # The marker is written after saving and hashing. It supplies an
            # upper bound for the update end, not an exact timestamp.
            span = _span((segment+previous, segment+wall), r['train'])
            updates.append(dict(span=span, games=432, decisions=update['decisions'], seconds=timer['total_s'],
                                rollout_s=timer['rollout_s'], ppo_s=sum(timer['epochs_s'])))
            if i+1 in rotation.CHECKPOINTS:
                clocks[arm][i+1] = wall
            previous = wall
        perf = study['performance'][arm]
        require(perf['timing_segments'] == 1 and perf['wall_s'] == previous and perf['games'] == 32*432
                and perf['decisions'] == sum(u['decisions'] for u in updates[-32:])
                and math.isclose(perf['iterations_s'], sum(u['seconds'] for u in updates[-32:]))
                and {str(k): v for k, v in clocks[arm].items()} == verified['seconds'][arm],
                'Training totals mismatch')
    clock = rotation._clock(files, study, order, clocks)
    require(clock == verified['clock'] and len(updates) == 64, 'Changed verified coordinator clock')
    return study['runs'], updates, clock


def windows(runs):
    boundary = sorted({t for r in runs for k in ('train', 'panel') for t in r.get(k, ())}
                      | {runs[0]['start'], runs[-1]['end']})
    for a, b in zip(boundary, boundary[1:]):
        train, panel = (any(k in r and r[k][0] <= a < r[k][1] for r in runs) for k in ('train', 'panel'))
        phase = ('both' if panel else 'train_only') if train else ('panel_only' if panel else 'outside')
        yield a, b, phase


def measure(runs, samples, clock, games):
    """Half-open intervals prevent a sample from being attributed to two phases."""
    require(samples[0][0] <= runs[0]['start'] and samples[-1][0]+4 >= runs[-1]['end'], 'Missing monitor coverage')
    spans = list(windows(runs))
    phases = ('train_only', 'both', 'panel_only', 'outside')
    result = {}
    for name, keep in [(k, (k,)) for k in phases] + [('training', phases[:2]), ('through_panels', phases)]:
        intervals = [(a, b) for a, b, k in spans if k in keep]
        seconds = math.fsum(b-a for a, b in intervals)
        values = [u for t, u in samples if any(a <= t < b for a, b in intervals)]
        data = result[name] = dict(seconds=seconds, samples=len(values), active_pct=fmean(values) if values else None)
        if name in ('training', 'through_panels'):
            data['games_h'] = games*3600/seconds
    for expected, labels in [('elapsed_s', ['through_panels']), ('train_s', ['training']),
                             ('panel_s', ['both', 'panel_only']), ('overlap_s', ['both'])]:
        require(math.isclose(clock[expected], sum(result[k]['seconds'] for k in labels), abs_tol=1e-5),
                'Inconsistent phase totals')
    return result


def classify(span, panels):
    a, b = span
    if any(x <= a and b <= y for x, y in panels):
        return 'panel'
    return 'boundary' if any(x < b and a < y for x, y in panels) else 'alone'


def breakdown(updates, panels):
    rows = {}
    for u in updates:
        rows.setdefault(classify(u['span'], panels), []).append(u)
    result = {}
    for name, group in rows.items():
        sums = {k: sum(u[k] for u in group) for k in ('games', 'decisions', 'seconds', 'rollout_s', 'ppo_s')}
        result[name] = dict(updates=len(group), **sums, games_h=sums['games']*3600/sums['seconds'],
                            decisions_s=sums['decisions']/sums['seconds'])
    return result


def concurrent(groups):
    """Coordinator clocks are monotonic on the same host. Count overlaps once."""
    left, right = groups
    def overlap(key):
        return math.fsum(_common(a[key], b[key]) for a in left for b in right if key in a and key in b)
    return dict(both_training_s=overlap('train'), both_evaluating_s=overlap('panel'))


def report(attempt, verified):
    jobs, _ = heads.plan(attempt.parent, study=PROTOCOL)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=PROTOCOL)
    header, *rows = map(json.loads, (attempt/'load.jsonl').read_bytes().splitlines())
    samples = trace(header, rows, json.loads((attempt/'deployed.json').read_bytes()), attempt)
    schedules = {}
    for job, repeat in zip(jobs, verified['repeats'], strict=True):
        name = job['name']
        seed, order = plan.CORP.pairs[name]
        require(name == repeat['name'] and repeat['archive'] == receipts[name] and seed == repeat['seed']
                and tuple(repeat['order']) == order, 'Wrong trial or archive')
        files, _ = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], extended=True)
        schedules[name] = schedule(files, repeat, order)
        del files
    require(list(schedules) == list(PROTOCOL.seeds), 'Wrong deployment order')
    runs = [r for group, _, _ in schedules.values() for r in group]
    offset = runs[0]['unix_start'] - runs[0]['start']
    require(all(abs(r['unix_'+k] - r[k] - offset) < .25 for r in runs for k in ('start', 'end')),
            'Inconsistent Unix and monotonic clocks')
    start = min(r['start'] for r in runs)
    elapsed = max(r['end'] for r in runs) - start
    devices = {}
    for (name, (group, updates, clock)), ticks in zip(schedules.items(), samples, strict=True):
        aligned = [(header['start_unix']-offset+t, u) for t, u in ticks]
        games = sum(u['games'] for u in updates)
        devices[name] = dict(games=games, phases=measure(group, aligned, clock, games),
                             own_panel=breakdown(updates, [r['panel'] for r in group]),
                             either_panel=breakdown(updates, [r['panel'] for r in runs]))
    games = sum(d['games'] for d in devices.values())
    overlap = concurrent([group for group, _, _ in schedules.values()])
    return dict(devices=devices, combined=dict(games=games, through_panels_s=elapsed,
                                              games_h=games*3600/elapsed, **overlap),
                note='GPU percentages average two-second samples. Overlap refers to process lifetimes. '
                     'Update rates use logged iteration times. Grouped comparisons are observational.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('verified', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, json.loads(args.verified.read_bytes())), indent=2, allow_nan=False))
