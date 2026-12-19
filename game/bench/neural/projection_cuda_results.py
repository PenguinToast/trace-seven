"""Verify both E464 single-log archives and all projection measurements.

From game/ run python -IB bench/neural/projection_cuda_results.py ATTEMPT.
Only exact BF16 results qualify for a speedup. FP32 is diagnostic. No
training or end-to-end inference speed is measured by this experiment.
"""
import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import projection_cuda as trial
from projection_cuda import require
import projection_cuda_plan as plan


WINDOWS = 'c19d353a11ad1be1d8ad14229e1d444e895bdce117ee2b80eb235ff35bcd558f'


def number(value):
    return type(value) in (int, float) and math.isfinite(value) and value >= 0


def check_row(row, expected, slot, epoch, precision, previous, cpu):
    actual = {k: row[k] for k in expected}
    require(actual == expected and row['epoch'] == epoch and row['precision'] == precision
            and row['first'] == (slot+epoch) % 2, 'Changed projection schedule')
    pairs = row['pairs_s']
    start, end, peak = row['unix_start'], row['unix_end'], row['peak_bytes']
    require(len(pairs) == trial.WARM+1
            and all(type(pair) is list and len(pair) == 2
                    and all(number(v) and v > 0 for v in pair) for pair in pairs)
            and number(start) and number(end) and 0 < start < end and previous <= start
            and end-start+.005 >= sum(map(sum, pairs))
            and type(peak) is int and (peak == 0 if cpu else 0 < peak <= 24 << 30),
            'Missing warm measurements or inconsistent timing')
    comparisons = row['comparisons']
    require(set(comparisons) == set(trial.FIELDS), 'Missing forward or gradient check')
    for item in comparisons.values():
        require(set(item) == {'exact', 'max_abs', 'relative_l2'}
                and type(item['exact']) is int and 0 <= item['exact'] <= expected['batches']
                and number(item['max_abs']) and number(item['relative_l2'])
                and (item['exact'] < expected['batches'] or item['max_abs'] == item['relative_l2'] == 0),
                'Invalid comparison evidence')
    return end


def summarize(rows, cpu):
    batches = sum(row['batches'] for row in rows)
    errors = trial.error_summary()
    for row in rows:
        for k, item in row['comparisons'].items():
            errors[k]['exact'] += item['exact']
            for metric in ('max_abs', 'relative_l2'):
                errors[k][metric] = max(errors[k][metric], item[metric])
    exact = all(v['exact'] == batches for v in errors.values())
    dense, sparse = (sum(sum(pair[i] for pair in r['pairs_s'][1:]) for r in rows)/trial.WARM for i in (0, 1))
    return dict(batches=batches, exact=exact, comparisons=errors,
                slots={k: sum(row[k] for row in rows) for k in ('board', 'send', 'receive')},
                warm_dense_s=dense, warm_sparse_s=sparse,
                peak_bytes=max(row['peak_bytes'] for row in rows),
                speedup=dense/sparse if exact and not cpu and rows[0]['precision'] == 'bf16' else None)


def verify(slot, records, *, cpu=False):
    kinds = ('fp32',) if cpu else ('bf16', 'fp32')
    require(len(records) == 2 + 2*(1+2*len(kinds)), 'Incomplete projection report')
    require(records[0] == dict(experiment='E464', device='cpu' if cpu else 'cuda',
                               simulator=WINDOWS if cpu else trial.SIM, slot=slot,
                               matmul='high', warm=trial.WARM, preflight=dict(ordered=8, fallback=4)),
            'Changed projection environment or slot')
    results, drift = {}, []
    end = 0
    stream = iter(records[1:])
    for label in (trial.TAPES[slot], trial.FALLBACK):
        header = next(stream)
        require(header['tape'] == label and number(header['replay_s']) and header['replay_s'] > 0,
                'Unexpected replay')
        capture = header['capture']
        trial.verify_capture(label, capture)
        groups = {key: [] for key in kinds}
        for epoch, pair in enumerate(capture['proof']):
            for precision in kinds:
                expected = pair[0 if precision == 'bf16' else 1]
                row = next(stream)
                require(row['tape'] == label, 'Unexpected measured tape')
                end = check_row(row, expected, slot, epoch, precision, end, cpu)
                groups[precision].append(row)
        summaries = {key: summarize(rows, cpu) for key, rows in groups.items()}
        if label == trial.FALLBACK:
            require(all(v['exact'] for v in summaries.values()), 'Dense fallback drift')
        if not cpu and not summaries['bf16']['exact']:
            drift.append(label)
        results[label] = dict(audit=capture['audit'], fallback=capture['coverage']['fallback'], **summaries)
    status = 'cpu-smoke' if cpu else ('rejected' if drift else 'passed')
    require(next(stream) == dict(status=status, bf16_drift=drift), 'Misclassified numerical result')
    return dict(slot=slot, status=status, tapes=results)


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Wrong projection campaign')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    devices = []
    for slot, name in enumerate(names):
        records = index.records(attempt, name, receipts[name])
        devices.append(dict(name=name, archive=receipts[name], **verify(slot, records)))
    return dict(pins=pins, devices=devices, exact_both=all(d['status'] == 'passed' for d in devices),
                note='Projection forward and backward only. Dense fallback repeats on both devices. '
                     'Synthetic states, weights and upstream gradients. Shared process allocation peak.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
