"""Compare the last two PPO passes after collection drains with earlier updates.

From game/ run python -IB bench/neural/curve_contention.py ATTEMPT for E494
or E484. Reuse the original sealed experiment readers. Never load weights.
"""
import argparse
import json
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_phases
import curve_results
from dual_report import require
import heads_replicates as heads
import ordered_learner
import window_results


def monitor(attempt, launch):
    """Match the operator's two-second trace to the original deployment."""
    with (attempt/'load.jsonl').open() as stream:
        header = json.loads(next(stream))
        rows = [json.loads(line) for line in stream]
    ids = header['devices']
    deployed = json.loads((attempt/'deployed.json').read_bytes())
    ticks = [r for r in rows if 'gpu' in r]
    require(deployed == dict(key=launch, devices=ids, attempt=attempt.name)
            and len(ids) == len(set(ids)) == 2 and header['interval'] == 2
            and ticks and rows[-1].get('end') == 'stop' and all('error' not in r for r in rows)
            and all(set(r['gpu']) == set(ids) and all(0 <= g['util_pct'] <= 100 for g in r['gpu'].values())
                    for r in ticks)
            and all(0 < b['t']-a['t'] < 4 for a, b in zip(ticks, ticks[1:])), 'Invalid device trace')
    return [[(header['start_unix']+r['t'], r['gpu'][gpu]['util_pct']) for r in ticks] for gpu in ids]


def summarize(rows):
    ppo = sum(r['seconds'] for r in rows)
    slots = sum(r['slots'] for r in rows)
    busy = [u for r in rows for u in r['busy']]
    return dict(updates=len(rows), seconds=ppo, mean_s=ppo/len(rows), allocated_slots=slots,
                mean_slots=slots/len(rows), slots_s=slots/ppo,
                max_slots_s=max(r['slots']/r['seconds'] for r in rows),
                observations_s=sum(r['observations'] for r in rows)/ppo,
                minibatches=sum(r['batches'] for r in rows),
                updates_overlapping=sum(r['overlap'] > 0 for r in rows),
                minimum_overlap_s=sum(r['overlap'] for r in rows),
                interior_samples=len(busy), activity_pct=fmean(busy) if busy else None)


def updates(clock, files):
    """Use after duplex_clock.verify. Child files are lane-major, gates are interleaved."""
    phases = iter(curve_phases.measurements(clock, files))
    rows = {}
    for run in clock['runs']:
        events = iter(run['events'])
        for i, (r, c, l, s) in enumerate(zip(events, events, events, events, strict=True)):
            index = l['index']
            key = f"lane{run['slot']}/{i:04d}"
            require(index == 2*i+run['slot'] and index not in rows, 'Wrong duplex order')
            record = ordered_learner.verify(json.loads(files[key+'.ready.json'])['log'])
            p = next(phases)
            # No exact stamp for the beginning of PPO. Intersect all possible
            # windows so a late start or early end never inflates overlap.
            left = l['clock'] + p['after_gate_high']
            right = l['clock'] + p['after_gate_low'] + p['ppo']
            require(l['clock'] <= left < right <= s['clock'], 'No certain PPO window')
            rows[index] = dict(key=key, collector=(r['clock'], c['clock']), learning=l['clock'],
                               phases=p, passes=record['passes'],
                               window=(left, right), seconds=p['ppo'], observations=record['observations'],
                               slots=sum(b['board']+b['actions'] for b in record['passes']),
                               batches=sum(b['forward'] for b in record['passes']))
    require(len(rows) >= 2 and set(rows) == set(range(len(rows))), 'Incomplete clock')
    ordered = [rows[k] for k in range(len(rows))]
    final = ordered[-1]
    gap = final['learning'] - max(r['collector'][1] for r in ordered)
    require(gap >= 0, 'Collection still active at final learning gate')
    return ordered, gap


def compare(clock, files, samples):
    ordered, gap = updates(clock, files)
    final = ordered[-1]
    for i, row in enumerate(ordered):
        left, right = row['window']
        if row is not final:
            # Only iteration i+1 can collect alongside learner i.
            start, end = ordered[i+1]['collector']
            left, right = max(left, start), min(right, end)
        row['overlap'] = 0. if row is final else max(0., right-left)
        row['busy'] = [u for stamp, u in samples if left+1 <= stamp < right-1]
    earlier, drained = summarize(ordered[:-1]), summarize([final])
    return dict(final_update=final['key'], final_gate_after_collection_s=gap, earlier=earlier,
                drained=drained, slots_s_ratio=drained['slots_s']/earlier['slots_s'])


def report(attempt):
    import pairing_results
    import soft_results

    source = {'cloud-pairing-e494': pairing_results, 'cloud-soft-e484': soft_results}.get(attempt.parent.name)
    require(source is not None, 'Expected E494 or E484')
    spec, plan = source.protocol(), source.plan
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    traces = monitor(attempt, spec.launch)
    result = {}
    for slot, job in enumerate(jobs):
        name = job['name']
        recipe = spec if source is pairing_results else source.recipe(spec, name)

        def detail(files, panels):
            # device() has already checked the TS receipts, ordered passes
            # and the original duplex coordinator's complete event sequence.
            study = json.loads(files['study.json'])
            require(study['resumed'] is False, 'Cannot classify a resumed run')
            source.training(files, plan.TREATMENT[name] if source is pairing_results else slot, plan.ROUNDS)
            clock = study['clock']
            samples = [(clock['start'] + (t-clock['unix_start']), u) for t, u in traces[slot]]
            require(samples[0][0] <= clock['start'] and samples[-1][0]+4 >= clock['end'], 'Missing GPU coverage')
            return compare(clock, files, samples)

        device = curve_results.device(attempt, job, receipts[name], slot, pins, plan, recipe,
                                      scripts=plan.SCRIPTS, coverage=source.coverage,
                                      window_check=window_results.terminal, matched=True, detail=detail)
        result[name] = dict(archive=device['archive'], **device['detail'])
    return dict(devices=result, note='One final update per GPU. Timing includes both PPO passes only. '
                'Slots count allocated board and action rows on both passes, observations count once. '
                'Device activity uses polls at least one second inside certain PPO and collector overlap '
                'or inside final PPO. Collector gates include credit and verification. Different deals, '
                'work mix and scheduling prevent a causal or end-to-end speed estimate.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
