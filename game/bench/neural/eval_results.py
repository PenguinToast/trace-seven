"""Verify an E488 attempt on the operator without loading any models.

From game/ run python -IB bench/neural/eval_results.py ATTEMPT. The two
devices must run the same mode together. Measure wall time from first
launch to last exit, including evaluation startup on the slower device.
"""
import argparse
import json
from pathlib import Path
from statistics import mean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import eval_plan as plan
import gpu_load
import heads_replicates
import index_replicates
import paired_panels as panels
from paired_panels import require
import queue_eval as worker


def verify(files, slot, order):
    job = worker.JOBS[slot]
    proof = json.loads(files['report.json'])
    weights = dict(zip(panels.PATHS.values(), panels.WEIGHTS[job], strict=True))
    require(proof['version'] == 1 and proof['slot'] == slot and proof['job'] == job
            and proof['order'] == order and proof['token'] == plan.ORDERS[order][1]
            and proof['device'] == worker.DEVICES[slot] and proof['weights'] == weights
            and proof['worker'] == plan.SCRIPTS['queue_eval.py']
            and proof['adapter'] == plan.SCRIPTS['paired_panels.py'], 'Changed evaluation identity')
    results, clocks, consumed = {}, {}, {'report.json'}
    previous = 0
    for phase, mode in zip(proof['phases'], worker.ORDERS[order], strict=True):
        def read(key):
            path = mode+'/'+key
            consumed.add(path)
            return files[path]

        start, end = phase['start'], phase['end']
        elapsed = phase['unix_end'] - phase['unix_start']
        clock = json.loads(read('panel-clock.json'))
        require(phase['mode'] == mode
                and previous <= phase['arrived'] <= start <= clock['start'] < clock['end'] <= end
                and end-start <= worker.MODE_TIMEOUT and abs(elapsed-(end-start)) <= 1
                and abs((phase['unix_start']-start)-(proof['phases'][0]['unix_start']-proof['phases'][0]['start'])) <= 1,
                'Incomplete replay or invalid phase clock')
        previous = end
        results[mode] = panels.verify_rows(job, read)
        for name in panels.PATHS:
            require(clock['children'][name][1:3] == json.loads(read(name+'/clock.json')),
                    'Unmatched child clock')
        summary = panels.verify_clock(clock, mode)
        warm = [clock['children'][name] for name in panels.PATHS if name != 'direct']
        clocks[mode] = dict(phase, **summary, warm_start=min(t[0] for t in warm),
                            warm_end=max(t[3] for t in warm))
    require(results['serial'] == results['paired'] and consumed == files.keys(),
            'Changed control reference or additional outputs')
    wall = {key: {k: value[k] for k in ('overlap_s', 'seconds')} for key, value in clocks.items()}
    comparison = dict(job=job, **results['serial'], **wall, speedup=wall['serial']['seconds']/wall['paired']['seconds'])
    require(panels.digest(proof['comparison']) == panels.digest(comparison), 'Changed speedup report')
    return clocks


def paired(clocks, order, samples):
    require(len(clocks) == 2, 'Missing device')
    header, identities, *data = samples
    ids = worker.DEVICES
    require(header['devices'] == list(ids) and header['interval'] == 2
            and all(identities['identity'][d]['uuid'] == d for d in ids), 'Unmatched GPU samples')
    summary = {}
    prior = (0., 0.)
    for mode in worker.ORDERS[order]:
        a, b = [r[mode] for r in clocks]
        start, end = min(a['start'], b['start']), max(a['end'], b['end'])
        offsets = [p['unix_start']-p['start'] for p in (a, b)]
        # A faster worker can already be waiting while the other finishes.
        # Both must reach the barrier after their own exit and before
        # either launches the next phase.
        require(abs(offsets[0]-offsets[1]) <= 1
                and all(last <= p['arrived'] <= start and p['start']-p['arrived'] <= worker.BARRIER_TIMEOUT
                        for last, p in zip(prior, (a, b), strict=True))
                and max(a['start'], b['start']) < min(a['end'], b['end']),
                'Broken dual barrier or mismatched clocks')
        prior = (a['end'], b['end'])
        # Limit activity to the shared warm window. Include interpreter
        # startup, but omit the initial panel that must build the controls.
        left = max(p['warm_start'] for p in (a, b))
        right = min(p['warm_end'] for p in (a, b))
        offset = mean(offsets)-header['start_unix']
        rows = [s for s in data if 'gpu' in s and left+offset <= s['t'] <= right+offset]
        times = [left+offset, *(s['t'] for s in rows), right+offset]
        require(right > left and len(rows) >= 2 and all(s.get('busy') == [True, True] for s in rows)
                and all(r['t'] < s['t'] for r, s in zip(rows, rows[1:]))
                and all(0 <= t-u <= 3*header['interval'] for u, t in zip(times, times[1:])),
                'Incomplete dual-device telemetry')
        host = gpu_load._aggregate(rows, ids, header['interval'], True)['container']
        devices = []
        for uid, p in zip(ids, (a, b), strict=True):
            gpu = [s['gpu'][uid] for s in rows]
            require(all(0 <= v['util_pct'] <= 100 and 0 < v['memory_mib'] <= v['capacity_mib'] for v in gpu),
                    'Invalid utilization')
            devices.append(dict(seconds=p['end']-p['start'], warm_s=p['warm_end']-p['warm_start'],
                                overlap_s=p['overlap_s'], warm_activity_pct=mean(v['util_pct'] for v in gpu),
                                peak_warm_mib=max(v['memory_mib'] for v in gpu)))
        summary[mode] = dict(wall_s=end-start, warm_samples=len(rows), common_warm_s=right-left,
                             warm_cpu_cores=host['mean_cpu_cores'], warm_throttled_s=host['throttled_s'],
                             devices=devices)
    return dict(order=order, **summary, speedup=summary['serial']['wall_s']/summary['paired']['wall_s'])


def report(attempt):
    order, = [k for k, (folder, *_) in plan.ORDERS.items() if folder.resolve() == attempt.parent.resolve()]
    pins = plan.build(check=True, order=order)
    jobs, _ = plan.jobs(order)
    receipts = index_replicates.receipts(attempt/'campaign.log', attempt, pins['launch'], list(plan.JOBS))
    clocks = []
    for slot, job in enumerate(jobs):
        name = job['name']
        files, hashes = heads_replicates.read_archive(attempt/(name+'.tar.gz'), job, receipts[name])
        require(files.keys() == hashes.keys(), 'Unexpected checkpoint')
        clocks.append(verify(files, slot, order))
    samples = [json.loads(line) for line in (attempt/'load.jsonl').read_bytes().splitlines()]
    return dict(pins=pins, archives=receipts, **paired(clocks, order, samples))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
