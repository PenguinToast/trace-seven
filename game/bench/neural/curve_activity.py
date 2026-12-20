"""Attribute measured GPU activity to verified Scratch training and evaluation clocks.

From game/ run python -B bench/neural/curve_activity.py ATTEMPT VERIFIED_JSON.
Supply the local curve_results, ordered_curve_results or window_results report. Recheck its
archive hashes and phase clocks. Never open checkpoints with torch.load.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import require
import group_clock
import heads_replicates as heads


def windows(study, *, grouped=False):
    """Partition at every gate boundary. Use coordinator seconds for durations."""
    require(type(grouped) is bool and (not grouped or study['resumed'] is False),
            'Invalid or restarted grouped clock')
    clock = study['clock']
    start, end = clock['start'], clock['end']
    boundary = {start, end}
    collecting, learning = [], []
    for run in clock['runs']:
        events = iter(run['events'])
        for r, c, p, s in zip(events, events, events, events, strict=True):
            a, b, x, y = (e['clock'] for e in (r, c, p, s))
            require(start <= a <= b <= x <= y <= end, 'Invalid phase bounds')
            collecting.append((a, b))
            learning.append((x, y))
            boundary.update((a, b, x, y))
    cuts = sorted(boundary)
    for left, right in zip(cuts, cuts[1:]):
        actor = any(a <= left < b for a, b in collecting)
        learner = any(x <= left < y for x, y in learning)
        phase = ('both' if actor else 'learner') if learner else ('collector' if actor else 'outside')
        yield left, right, phase
    panels = group_clock.intervals(study) if grouped else ((p['start'], p['end']) for p in study['panels'])
    for left, right in panels:
        yield end, left, 'gap'
        yield left, right, 'panel'
        end = right


def measure(study, samples, totals, *, grouped=False):
    spans = list(windows(study, grouped=grouped))
    train = ('collector', 'learner', 'both', 'outside')
    phases = (*train, 'panel', 'gap')
    lengths = {k: sum(b-a for a, b, label in spans if label == k) for k in phases}
    if grouped:
        require(math.isclose(lengths['panel'], totals['panel_union_s'], abs_tol=1e-5),
                'Changed grouped panel union')
    for actual, field in [(sum(lengths.values()), 'through_panels_s'),
                          (lengths['both'], 'overlap_s'), (lengths['outside'], 'outside_s'),
                          (lengths['collector'] + lengths['both'], 'rollout_s'),
                          (lengths['learner'] + lengths['both'], 'learning_s')]:
        require(math.isclose(actual, totals[field], abs_tol=1e-5), 'Changed phase totals')
    # One observation per sample. GPU counters have their own integration
    # window, so also summarize samples well away from gate transitions.
    groups = {k: [] for k in (*phases, 'training', 'through_panels')}
    for stamp, row in samples:
        for left, right, phase in spans:
            if left <= stamp < right:
                entry = row['util_pct'], row['power_w'], min(stamp-left, right-stamp)
                groups[phase].append(entry)
                groups['through_panels'].append(entry)
                if phase in train:
                    groups['training'].append(entry)
                break
    lengths.update(training=totals['seconds'], through_panels=totals['through_panels_s'])

    def describe(name, rows):
        active = [u for u, _, _ in rows]
        interior = [u for u, _, distance in rows if distance >= 1]
        power = [w for _, w, _ in rows if w is not None]
        return dict(seconds=lengths[name], samples=len(rows), active_pct=fmean(active) if rows else None,
                    interior_samples=len(interior), interior_pct=fmean(interior) if interior else None,
                    watts=fmean(power) if power else None)

    return {k: describe(k, rows) for k, rows in groups.items()}


def report(attempt, verified):
    spec = curve_results.study_for(attempt.parent)
    grouped = spec.root in group_clock.ROOTS
    jobs, _ = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    with (attempt/'load.jsonl').open() as stream:
        header = json.loads(next(stream))
        rows = [json.loads(line) for line in stream]
    ids = header['devices']
    deployment = json.loads((attempt/'deployed.json').read_bytes())
    require(deployment == dict(key=spec.launch, devices=ids, attempt=attempt.name)
            and len(ids) == len(set(ids)) == 2 and rows[-1].get('end') == 'stop'
            and header['interval'] == 2 and all('error' not in r for r in rows), 'Incomplete device trace')
    ticks = [r for r in rows if 'gpu' in r]
    require(ticks and all(set(r['gpu']) == set(ids) for r in ticks)
            and all(0 < b['t']-a['t'] < 4 for a, b in zip(ticks, ticks[1:])), 'Missing GPU samples')
    result = {}
    for slot, (job, device) in enumerate(zip(jobs, verified['devices'], strict=True)):
        name = job['name']
        require(device['job'] == name and device['slot'] == slot and device['archive'] == receipts[name]
                and not device['resumed'], 'Unexpected report or resumed clock')
        files, _ = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], extended=True, curve=True)
        study = json.loads(files['study.json'])
        runs = {lane: dict(stats, wall_s=study['performance'][lane]['wall_s'])
                for lane, stats in device['training'].items()}
        # Long-lived controllers import this reporter only after the panels.
        # A 40-update controller may still have the original timing API loaded.
        if grouped:
            require(spec.rounds == 40, 'Wrong grouped evaluation schedule')
            totals = curve_results.timing(study, files, runs, grouped=True, early=spec.root == group_clock.MECHANICS)
        elif spec.rounds == 240:
            totals = curve_results.timing(study, files, runs, ages=(120, 240))
        else:
            totals = curve_results.timing(study, files, runs)
        require(totals == device['totals'], 'Report clock mismatch')
        clock = study['clock']
        anchor = clock['start'] + (header['start_unix'] - clock['unix_start'])
        samples = [(anchor+r['t'], r['gpu'][ids[slot]]) for r in ticks]
        finish = max(p['exit'] for p in study['panels']) if grouped else study['panels'][-1]['end']
        require(samples[0][0] <= clock['start'] and samples[-1][0] + 4 >= finish
                and all(0 <= x['util_pct'] <= 100 for _, x in samples), 'Missing GPU coverage')
        result[name] = measure(study, samples, totals, grouped=grouped)
        del files
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('verified', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, json.loads(args.verified.read_bytes())), indent=2, allow_nan=False))
