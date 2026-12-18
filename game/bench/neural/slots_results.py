"""Check both E276 terminal receipts and compare frozen actor wall times.

Per-device peak memory is cumulative across independent captures of both
arms. Each slot repeats one set of deals. No sampling, training or audit
time is included in the timing or the ordered behavior digest.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import mean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_results import SHAPES
from dual_report import require
import index_replicates as index
import slots_plan


# CPU replay of both E268 native-c2 recordings with the same dispatch shapes.
VOLUMES = (
    dict(rows=176688, projected_rows=152804, live_actions=979686, live_sources=17848738,
         stock_readout=11165455, stock_kv=47883223, readout=2923663, kv=24454999,
         stock_graphs=604, dynamic=26),
    dict(rows=183615, projected_rows=153821, live_actions=1004668, live_sources=18706003,
         stock_readout=11420752, stock_kv=49240337, readout=3322192, kv=26081297,
         stock_graphs=411, dynamic=6),
)


def benchmark(records, slot, checkpoint):
    require(len(records) == 9, 'Expected three headers and three paired trials')
    header, capture, setup, *trials = records
    shape = SHAPES[slot]
    expected = VOLUMES[slot]
    require(header == dict(checkpoint=checkpoint, teacher_free=True, profile='manual-compact-6-pass',
                           device='cuda', cuda_graphs=True)
            and header['teacher_free'] is True and header['cuda_graphs'] is True,
            'Wrong checkpoint, teacher, profile or device')
    proof = capture['replay']
    require(proof == dict(workload=f'{index.SOURCE}/{slot:04d}.json', games=432, complete=432,
                          steps=shape['steps'], rows=shape['rows'], recovered=shape['recovered'],
                          unsupported=[], mismatched=[], regressions=[], seconds=proof['seconds'])
            and index.positive(proof['seconds'])
            and capture == dict(replay=proof, selected_games=432, frames=shape['frames'],
                                selected_rows=shape['rows'], seats=864, registrations=shape['registrations']),
            'Changed accepted replay')
    total, limit = setup['total_bytes'], setup['limit_bytes']
    require(setup['volume'] == expected and type(total) is int and type(limit) is int
            and 0 < limit == min(21 << 30, total * 9 // 10), 'Changed slot routing or allocation budget')
    digest = trials[0]['digest']
    require(index.sha256(digest), 'Expected behavior SHA-256')
    samples = {'stock': [], 'both': []}
    captured = shape['frames'] - expected['dynamic']
    normal = expected['stock_graphs']
    allocated = reserved = 0
    for i, row in enumerate(trials):
        it = i // 2
        mode = ('stock', 'both')[(i + it + slot) % 2]
        require(row['mode'] == mode and type(row['iteration']) is int and row['iteration'] == it
                and row['digest'] == digest, 'Changed order or behavior')
        calls = [captured] if mode == 'stock' else [normal, captured - normal]
        captures = [17] if mode == 'stock' else [16, 13-slot]
        require(row['calls'] == calls and row['captures'] == captures
                and row['fallback'] == shape['fallback'] and row['upload_bytes'] == shape['stock']
                and row['readback_bytes'] == shape['readback'], 'Changed graph coverage or traffic')
        a, r = row['peak_allocated'], row['peak_reserved']
        require(type(a) is int and type(r) is int and 0 < a <= r <= limit
                and allocated <= a and reserved <= r, 'Invalid cumulative peak memory')
        allocated, reserved = a, r
        require(all(index.positive(row[k]) for k in ('pack_s', 'wall_s', 'rows_s'))
                and row['pack_s'] <= row['wall_s']
                and math.isclose(row['rows_s'], shape['rows']/row['wall_s']), 'Inconsistent timing')
        samples[mode].append(row)
    timings = {}
    for mode, (cold, *warm) in samples.items():
        timings[mode] = dict(cold_s=cold['wall_s'], warm_s=[w['wall_s'] for w in warm],
                             mean_warm_s=mean(w['wall_s'] for w in warm),
                             mean_pack_s=mean(w['pack_s'] for w in warm),
                             calls=cold['calls'], captures=cold['captures'])
    saved = timings['stock']['mean_warm_s'] - timings['both']['mean_warm_s']
    return dict(slot=slot, checkpoint=checkpoint, digest=digest, **setup,
                peak_allocated=allocated, peak_reserved=reserved, timings=timings,
                warm_saved_s=saved, warm_reduction_pct=100*saved/timings['stock']['mean_warm_s'])


def report(attempt):
    slots_plan.verify(attempt.parent)
    plan, _, files = slots_plan.read_plan(attempt.parent)
    names = [j['name'] for j in plan['jobs']]
    hashes = index.receipts(attempt/'campaign.log', attempt, slots_plan.LAUNCH, names)
    results = []
    for slot, job in enumerate(plan['jobs']):
        name = job['name']
        checkpoint = files[job['args'][job['args'].index('--checkpoint')+1]]
        records = index.records(attempt, name, hashes[name])
        results.append(dict(job=name, archive_sha256=hashes[name], **benchmark(records, slot, checkpoint)))
    return dict(attempt=attempt.name, devices=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
