"""Verify E268's two terminal archived logs locally, with no model loading.

Run from game/ with python -B bench/neural/actor_results.py ATTEMPT.
Timing covers inference and synchronous behavior readback on accepted
transcripts. Setup, simulation, sampling, audit and PPO are outside it.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import mean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_plan
import index_replicates as index
from dual_report import require


# Independent full CPU layout replay of both native-c2 choice/audit pairs.
# Frames are simulator dispatches. Fallback counts frames, not individual rows.
SHAPES = (
    dict(rows=176688, steps=372805, recovered=0, frames=1396, registrations=36220,
         fallback=26, stock=2009810976, compact=717995384, readback=162352528),
    dict(rows=183615, steps=376951, recovered=3, frames=1192, registrations=36286,
         fallback=6, stock=2108639344, compact=763676560, readback=169291624),
)


def benchmark(records, slot, checkpoint):
    require(len(records) == 9, 'Expected three headers, one cold and two warm pairs')
    header, capture, setup, *trials = records
    expected = SHAPES[slot]
    require(header == dict(checkpoint=checkpoint, teacher_free=True, profile='manual-compact-6-pass',
                           device='cuda', cuda_graphs=True)
            and header['teacher_free'] is True and header['cuda_graphs'] is True,
            'Wrong checkpoint, teacher, profile or device')
    proof = capture['replay']
    require(proof == dict(workload=f'{index.SOURCE}/{slot:04d}.json', games=432, complete=432,
                          steps=expected['steps'], rows=expected['rows'], recovered=expected['recovered'],
                          unsupported=[], mismatched=[], regressions=[], seconds=proof['seconds'])
            and index.positive(proof['seconds'])
            and capture == dict(replay=proof, selected_games=432, frames=expected['frames'],
                                selected_rows=expected['rows'], seats=864, registrations=expected['registrations']),
            'Wrong or partial accepted replay')
    require(setup['setup_bytes'] == (expected['registrations']+1)*64
            and index.positive(setup['allocation_s']), 'Invalid allocation')
    digest = trials[0]['digest']
    require(index.sha256(digest), 'Missing behavior evidence')
    samples = {'stock': [], 'compact': []}
    for i, row in enumerate(trials):
        iteration = i // 2
        mode = ('stock', 'compact')[(i + iteration + slot) % 2]
        require(row['mode'] == mode and row['iteration'] == iteration and row['digest'] == digest,
                'Changed order or behavior')
        require(row['fallback'] == expected['fallback'] and row['upload_bytes'] == expected[mode]
                and row['readback_bytes'] == expected['readback'], 'Changed frame coverage or traffic')
        require(index.positive(row['wall_s']) and 0 < row['pack_s'] <= row['wall_s']
                and math.isclose(row['rows_s'], expected['rows']/row['wall_s']), 'Inconsistent timing')
        samples[mode].append(row)
    timings = {}
    for mode, (cold, *warm) in samples.items():
        timings[mode] = dict(cold_s=cold['wall_s'], warm_s=[w['wall_s'] for w in warm],
                             mean_warm_s=mean(w['wall_s'] for w in warm),
                             mean_pack_s=mean(w['pack_s'] for w in warm))
    saved = timings['stock']['mean_warm_s'] - timings['compact']['mean_warm_s']
    return dict(slot=slot, checkpoint=checkpoint, digest=digest, frames=expected, **setup, timings=timings,
                warm_saved_s=saved, warm_reduction_pct=100*saved/timings['stock']['mean_warm_s'])


def report(attempt):
    actor_plan.verify(attempt.parent)
    plan, _, files = actor_plan.read_plan(attempt.parent)
    names = [j['name'] for j in plan['jobs']]
    hashes = index.receipts(attempt/'campaign.log', attempt, actor_plan.LAUNCH, names)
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
